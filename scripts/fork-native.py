# SPDX-License-Identifier: GPL-3.0-or-later
"""Builds this fork's Suspect Native from the source the original published, with native/fork.patch on it.

    python -P scripts/fork-native.py --version 3.3.0-0.0.1 --source Suspect-Native-3.3.0-source.zip --agility microsoft.direct3d.d3d12.nupkg

Leaves in `build/fork-native/v<version>` the program, its complete source (GPL-3.0, section 6) and its licences. The steps
are those of build-native.ps1, for any x86-64 processor as there. Everything it makes stays in `build/`, which has a drive
letter of its own while this runs, so that the program does not hold the names of this PC's folders. The crates come from
`build/cargo-home`, and are fetched into it where they are missing.
"""
import argparse, hashlib, importlib.util, os, re, shutil, subprocess, sys, zipfile
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
BUILD = REPO / "build"
WORK = BUILD / "fork-native"
PATCH = REPO / "native" / "fork.patch"
TOOLCHAIN = "+1.98.1"
# The papers of what is compiled into the program, as build-native.ps1 takes them.
PAPERS = ("LICENSE", "NOTICE.md", "CREDITS.md", "THIRD-PARTY-NOTICES.md", "native/LICENSE", "native/truekeys/LICENSE", "native/truekeys/THIRD-PARTY.md",
          "crates/suspect-coop/LICENSE-MIT", "crates/suspect-gpu/d3d12ma/LICENSE.txt", "crates/suspect-gpu/d3d12ma/NOTICES.txt",
          "native/crates/suspect-pc/shaders/nis/LICENSE.txt", "native/third-party/libdeflate-1.27/COPYING", "native/third-party/opus-1.5.2/COPYING",
          "assets/fonts/Inter-LICENSE.txt")


def need(ok, why):
    if not ok:
        sys.exit(f"Nothing was made: {why}")


def unpacked(source, version):
    """The published source in a folder of its own, with our changes."""
    folder = WORK / "source"
    shutil.rmtree(folder, ignore_errors=True)
    with zipfile.ZipFile(source) as z:
        tops = {n.split("/", 1)[0] for n in z.namelist()}
        need(len(tops) == 1, f"{source} has not one folder inside")
        z.extractall(folder)
    tree = (folder / tops.pop()).rename(folder / f"Suspect-Native-{version}-source")
    # (Without the repository around it, or git would take the patch's paths from there and leave them all out.)
    alone = dict(os.environ, GIT_CEILING_DIRECTORIES=str(folder))
    subprocess.run(["git", "apply", "--whitespace=nowarn", str(PATCH)], cwd=tree, env=alone, check=True)
    return tree


def build(tree, runtime, version):
    letter = next((c for c in "QOJKLRUVWTIGHMNPSXYZ" if not os.path.exists(f"{c}:\\")), None)
    need(letter, "no free drive letter to build from")
    root = f"{letter}:"
    here = lambda path: f"{root}/{path.relative_to(BUILD).as_posix()}"
    rust = subprocess.run(["rustup", "show", "home"], capture_output=True, text=True, check=True).stdout.strip()
    env = {k: v for k, v in os.environ.items() if k not in ("RUSTFLAGS", "CARGO_TARGET_DIR") and not k.startswith("SUSPECT_NATIVE_")}
    flags = ["-C", "link-arg=/PDBALTPATH:%_PDB%"]
    for of in (str(tree), here(tree), here(tree).replace("/", "\\")):
        flags.append(f"--remap-path-prefix={of}=/source/suspect-native")
    for of in (str(BUILD / "cargo-home"), here(BUILD / "cargo-home"), here(BUILD / "cargo-home").replace("/", "\\")):
        flags.append(f"--remap-path-prefix={of}=/cargo")
    flags.append(f"--remap-path-prefix={rust}=/rustup")
    env |= {"CARGO_HOME": here(BUILD / "cargo-home"), "CARGO_ENCODED_RUSTFLAGS": "\x1f".join(flags),
            "SUSPECT_NATIVE_BUILD_ID": version, "SUSPECT_NATIVE_COMMIT": f"v{version}"}
    subprocess.run(["subst", root, str(BUILD)], check=True)
    try:
        game, program = WORK / "target-game", WORK / "target"
        subprocess.run(["cargo", TOOLCHAIN, "build", "--release", "--locked", "-p", "suspect-native-maker"], cwd=here(tree / "native"),
                       env=env | {"CARGO_TARGET_DIR": here(game)}, check=True)
        subprocess.run(["cargo", TOOLCHAIN, "build", "--release", "--locked", "-p", "suspect-native"], cwd=here(tree), check=True,
                       env=env | {"CARGO_TARGET_DIR": here(program), "SUSPECT_NATIVE_NATIVE_DIR": here(game / "release"),
                                  "SUSPECT_NATIVE_D3D12_DIR": here(runtime), "SUSPECT_NATIVE_BUILD": version})
    finally:
        subprocess.run(["subst", root, "/d"])
    return program / "release" / "suspect-native.exe"


def licences(tree, runtime, out):
    out.mkdir(parents=True)
    for paper in PAPERS:
        shutil.copyfile(tree / paper, out / paper.replace("/", "-"))
    shutil.copyfile(runtime / "LICENSE.txt", out / "microsoft-d3d12-license.txt")
    spec = importlib.util.spec_from_file_location("crate_licenses", REPO / "scripts" / "crate-licenses.py")
    crates = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(crates)
    crates.PROGRAMS = [("Suspect Native, the program", str(tree / "Cargo.toml"), "suspect-native", [], "crates-native.txt"),
                       ("Suspect Native, the game's Windows program inside it", str(tree / "native" / "Cargo.toml"), "suspect-native-maker", [], "crates-native-game.txt")]
    os.environ["CARGO_HOME"] = str(BUILD / "cargo-home")
    sys.argv = ["crate-licenses.py", str(REPO), str(out)]
    need(not crates.main(), "a crate is without its licence")
    for _, _, _, _, name in crates.PROGRAMS:
        file = out / name
        file.write_bytes(file.read_bytes().replace(b"are GPL-3.0-or-later: see LICENSE and NOTICE.md.", b"are Darner's: their licences are in files of their own, in this folder."))


def main():
    p = argparse.ArgumentParser(description="Builds this fork's Suspect Native. Uploads nothing.")
    p.add_argument("--version", required=True, help="3.3.0-0.0.1: the original's version, a dash and ours")
    p.add_argument("--source", required=True, type=Path, help="the source ZIP of the original's release")
    p.add_argument("--agility", required=True, type=Path, help="Microsoft's Agility SDK, as its NuGet package")
    a = p.parse_args()
    need(re.fullmatch(r"\d+\.\d+\.\d+-\d+\.\d+\.\d+", a.version), f"{a.version} is no version of this fork")
    out = WORK / f"v{a.version}"
    need(not out.exists(), f"{out} is there already")
    WORK.mkdir(parents=True, exist_ok=True)

    runtime = WORK / "agility"
    runtime.mkdir(exist_ok=True)
    with zipfile.ZipFile(a.agility) as z:
        for name in ("LICENSE.txt", "build/native/bin/x64/D3D12Core.dll"):
            (runtime / name.rsplit("/", 1)[-1]).write_bytes(z.read(name))
    tree = unpacked(a.source, a.version)
    # (Packed before the build, which may leave files of its own there.)
    source = WORK / f"Suspect-Native-{a.version}-source.zip"
    with zipfile.ZipFile(source, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        for file in sorted(f for f in tree.rglob("*") if f.is_file()):
            z.write(file, f"{tree.name}/{file.relative_to(tree).as_posix()}")
        z.write(Path(__file__), f"{tree.name}/fork-native.py")
    exe = build(tree, runtime, a.version)
    data = exe.read_bytes()
    need(a.version.encode("utf-16-le") in data, f"the program does not say {a.version}")
    account = os.environ["USERNAME"]
    need(account.encode() not in data and account.encode("utf-16-le") not in data, "the program holds the name of this Windows account")

    out.mkdir()
    shutil.copyfile(exe, out / f"Suspect-Native-{a.version}.exe")
    source.replace(out / source.name)
    licences(tree, runtime, out / "licenses")
    for f in sorted(out.glob("Suspect-*")):
        print(f"{hashlib.sha256(f.read_bytes()).hexdigest()}  {f.name}")
    print(out)


if __name__ == "__main__":
    main()
