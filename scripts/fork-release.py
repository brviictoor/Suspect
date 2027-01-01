# SPDX-License-Identifier: GPL-3.0-or-later
"""Releases of this fork: its signing key, and the signed list its launchers read. Uploads nothing.

    python -P scripts/fork-release.py key
    python -P scripts/fork-release.py make --version 3.3.0-0.0.1 --launcher <Suspect-Launcher.exe> [--native <exe>] [--previous <stable.json>]
                                            [--with <file> ...]

`key` makes the Ed25519 key once, in `%USERPROFILE%\\.suspect-fork\\updates.key`, readable by this Windows account alone, and
writes its public half to `launcher/src-tauri/fork-keys.txt`, which goes into every launcher. The private half is never
shown and never leaves that folder. Without it no installed launcher of this fork takes another update.

`make` leaves in `build/fork-release/v<version>` the files of the GitHub release `v<version>`: the programs under the names
the launcher asks for, `stable.json`, its signature, the files of `--with` (the licences) and the SHA-256 of each. Without `--native`, the one the previous list
names stays in it.
"""
import argparse, hashlib, json, os, re, shutil, subprocess, sys, time
from pathlib import Path

from cryptography.exceptions import InvalidSignature
from cryptography.hazmat.primitives import serialization
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey, Ed25519PublicKey

REPO = Path(__file__).resolve().parent.parent
PUBLIC = REPO / "launcher" / "src-tauri" / "fork-keys.txt"
KEY = Path.home() / ".suspect-fork" / "updates.key"
RELEASES = "https://github.com/brviictoor/Suspect/releases/download/"
LAUNCHER = "Suspect-Launcher.exe"
LIST = "stable.json"
# A launcher refuses a list past its day.
LASTS = 2 * 365 * 86400
VERSION = re.compile(r"\d+\.\d+\.\d+-\d+\.\d+\.\d+")
# The first launcher that starts Suspect Native (`native.rs`, `FIRST`).
NATIVE_NEEDS = "3.0.1"


class Wrong(Exception):
    pass


def need(ok, why):
    if not ok:
        raise Wrong(why)


def sha256(path):
    with open(path, "rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def order(version):
    """As `engine::version_key` orders the numbers of this fork: the original's first, then ours."""
    return tuple(int(n) for n in re.split(r"[.-]", version))


def trusted():
    lines = PUBLIC.read_text(encoding="utf8").splitlines() if PUBLIC.is_file() else []
    return [l.strip() for l in lines if l.strip() and not l.startswith("#")]


def public_of(key):
    return key.public_key().public_bytes(serialization.Encoding.Raw, serialization.PublicFormat.Raw).hex()


def make_key():
    need(not KEY.exists(), f"{KEY} is there already. A new one would leave every installed launcher without updates.")
    need(not trusted(), f"{PUBLIC.name} names a key already, and its private half is not in {KEY.parent}.")
    KEY.parent.mkdir(exist_ok=True)
    account = f"{os.environ['USERDOMAIN']}\\{os.environ['USERNAME']}"
    # (The folder first: the file is never there with the rights of the one above.)
    subprocess.run(["icacls", str(KEY.parent), "/inheritance:r", "/grant:r", f"{account}:(OI)(CI)F"], check=True, stdout=subprocess.DEVNULL)
    key = Ed25519PrivateKey.generate()
    raw = key.private_bytes(serialization.Encoding.Raw, serialization.PrivateFormat.Raw, serialization.NoEncryption())
    with open(KEY, "x", encoding="ascii", newline="\n") as f:
        f.write(raw.hex() + "\n")
    PUBLIC.write_text("# Update verification keys of this fork. No private material here.\n" + public_of(key) + "\n", encoding="utf8", newline="\n")
    print(f"Private key: {KEY}\nPublic key:  {public_of(key)} ({PUBLIC.relative_to(REPO)})")


def signer():
    need(KEY.is_file(), f"{KEY} is not there")
    key = Ed25519PrivateKey.from_private_bytes(bytes.fromhex(KEY.read_text(encoding="ascii").strip()))
    need(public_of(key) in trusted(), f"The key is not the pair of the one in {PUBLIC.name}: no launcher would take the list.")
    return key


def signed_by_us(path):
    data, signature = path.read_bytes(), bytes.fromhex(Path(f"{path}.sig").read_text(encoding="ascii").strip())
    for key in trusted():
        try:
            Ed25519PublicKey.from_public_bytes(bytes.fromhex(key)).verify(signature, data)
            return data
        except InvalidSignature:
            pass
    raise Wrong(f"{path} is not signed by this fork")


def entry(file, name, version, tag):
    need(file.read_bytes()[:2] == b"MZ", f"{file} is not a program")
    return {"version": version, "tag": tag, "url": f"{RELEASES}{tag}/{name}", "size": file.stat().st_size, "sha256": sha256(file)}


def make(a):
    version, tag = a.version, f"v{a.version}"
    need(VERSION.fullmatch(version), f"{version}: the number is the original's, a dash and ours (3.3.0-0.0.1)")
    key = signer()
    old = json.loads(signed_by_us(Path(a.previous))) if a.previous else {}
    for what in ("launcher", "native"):
        was = old.get(what)
        need(not was or order(was["version"]) < order(version) or what == "native" and not a.native, f"{version} is not later than the published {what}, {was and was['version']}")

    files = {LAUNCHER: Path(a.launcher)}
    # A launcher without our public key would refuse this list and all after it, and one of another number would be taken back.
    data = files[LAUNCHER].read_bytes()
    need(any(k.encode() in data for k in trusted()), f"{a.launcher} does not have the key of {PUBLIC.name}")
    need(version.encode() in data, f"{a.launcher} is not {version}")
    now = int(time.time())
    m = {"schema": 1, "project": "victory-suspect", "channel": "stable", "serial": max(now, old.get("serial", 0) + 1), "expires": now + LASTS,
         "launcher": entry(files[LAUNCHER], LAUNCHER, version, tag), "engines": []}
    if a.native:
        name = f"Suspect-Native-{version}.exe"
        files[name] = Path(a.native)
        need(version.encode("utf-16-le") in files[name].read_bytes(), f"{a.native} is not {version}")
        m["native"] = dict(entry(files[name], name, version, tag), min_launcher=NATIVE_NEEDS)
    elif old.get("native"):
        m["native"] = old["native"]

    for more in map(Path, a.more):
        need(more.name not in {*files, LIST, f"{LIST}.sig", "SHA256SUMS.txt"}, f"two files of the release would be {more.name}")
        files[more.name] = more

    out = Path(a.out).resolve() if a.out else REPO / "build" / "fork-release" / tag
    need(not out.exists(), f"{out} is there already")
    out.mkdir(parents=True)
    try:
        for name, file in files.items():
            shutil.copyfile(file, out / name)
        text = (json.dumps(m, indent=2) + "\n").encode()
        (out / LIST).write_bytes(text)
        (out / f"{LIST}.sig").write_text(key.sign(text).hex() + "\n", encoding="ascii", newline="\n")
        signed_by_us(out / LIST)
        sums = {f.name: sha256(f) for f in sorted(out.iterdir())}
        need(all(sums[n] == e["sha256"] for n, e in ((f["url"].rsplit("/", 1)[1], f) for f in (m["launcher"], m.get("native")) if f) if n in sums), "a file changed while it was copied")
        (out / "SHA256SUMS.txt").write_text("".join(f"{s}  {n}\n" for n, s in sums.items()), encoding="utf8", newline="\n")
    except BaseException:
        shutil.rmtree(out, ignore_errors=True)
        raise
    print(f"{out}\n" + "".join(f"  {f.name}\n" for f in sorted(out.iterdir())) + f"Release {tag} of GitHub, as the latest one and not as a pre-release. Nothing was uploaded.")


def main():
    p = argparse.ArgumentParser(description="The signing key and the signed list of this fork's releases. Uploads nothing.")
    do = p.add_subparsers(dest="do", required=True)
    do.add_parser("key", help="makes the key, once")
    m = do.add_parser("make", help="the files of one release")
    m.add_argument("--version", required=True, help="3.3.0-0.0.1: the original's version, a dash and ours")
    m.add_argument("--launcher", required=True)
    m.add_argument("--native")
    m.add_argument("--previous", help="the published stable.json, with its .sig beside it")
    m.add_argument("--with", dest="more", action="append", default=[], help="another file of the release, as it is (its licences)")
    m.add_argument("--out", help="another folder than build/fork-release/v<version>")
    a = p.parse_args()
    try:
        make_key() if a.do == "key" else make(a)
    except (Wrong, OSError, KeyError, ValueError, InvalidSignature, subprocess.CalledProcessError) as e:
        print(f"Nothing was made: {e if isinstance(e, Wrong) else f'{type(e).__name__}: {e}'}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
