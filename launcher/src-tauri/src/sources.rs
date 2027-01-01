// SPDX-License-Identifier: GPL-3.0-or-later
//! Where Suspect Native comes from: the project's own releases (`official`), or this fork (`own`: its releases, or a
//! program the player compiled and gave by hand). One of them is in Native's place and plays; the other waits whole in
//! `native\kept\<source>\`, so that going back to it downloads nothing. The saved games, the settings and the cache
//! (`native\home\`) are one for both: nothing here touches them.
//!
//! The two lists of releases are signed by different keys and lead to different repositories (`update.rs`): neither can
//! name a program as the other's.

use crate::engine;
use crate::home::{self, Home};
use crate::native::{self, Note};
use crate::update::{self, Release};
use serde::Serialize;
use std::path::{Path, PathBuf};

pub const OFFICIAL: &str = "official";
pub const OWN: &str = "own";
const KEPT: &str = "kept";

/// The source the window names; `None`: neither.
pub fn named(source: &str) -> Option<&'static str> {
    [OFFICIAL, OWN].into_iter().find(|s| *s == source)
}

/// Whose program an install is. A note from before there were two does not say: one of a number with something behind
/// its dash was put there by hand.
pub fn of(note: &Note) -> &'static str {
    named(&note.source).unwrap_or(if note.version.contains('-') { OWN } else { OFFICIAL })
}

/// Whose program a file is that was given by hand: the official one is known by its SHA-256.
pub fn of_file(file: &Path) -> Result<&'static str, String> {
    let sha = update::sha256_file(file)?;
    Ok(if update::own_native().is_some_and(|r| r.sha256.eq_ignore_ascii_case(&sha)) { OFFICIAL } else { OWN })
}

/// The source that plays; the official one while Native is not installed.
pub fn active(home: &Home) -> &'static str {
    native::installed(home).map_or(OFFICIAL, |n| of(&n))
}

fn kept(home: &Home, source: &str) -> PathBuf {
    native::dir(home).join(KEPT).join(source)
}

/// The program of `source` that waits beside the one in use.
fn waiting(home: &Home, source: &str) -> Option<Note> {
    let at = kept(home, source);
    let note: Note = serde_json::from_slice(&std::fs::read(at.join(native::NOTE)).ok()?).ok()?;
    (at.join(native::STARTER).is_file() && !native::too_old(&note.version)).then_some(note)
}

/// The program of `source` on this PC, in use or not.
pub fn have(home: &Home, source: &str) -> Option<Note> {
    native::installed(home).filter(|n| of(n) == source).or_else(|| waiting(home, source))
}

/// Puts a copy of the program in use aside, before one of the other source takes its place. One too old to start is
/// not kept.
pub(crate) fn keep(home: &Home) -> Result<(), String> {
    use sha2::Digest;
    let Some(note) = native::installed(home).filter(|n| !n.old) else { return Ok(()) };
    let source = of(&note);
    let bytes = std::fs::read(native::starter(home)).map_err(|e| e.to_string())?;
    let note = Note { exe_sha256: hex::encode(sha2::Sha256::digest(&bytes)), source: source.into(), ..note };
    let at = kept(home, source);
    home::write_atomic(&at.join(native::STARTER), &bytes)?;
    home::write_atomic(&at.join(native::NOTE), serde_json::to_string(&note).map_err(|e| e.to_string())?.as_bytes())
}

/// The copy of `source` is not needed any more: that program is in use, or the copy is damaged.
pub(crate) fn forget(home: &Home, source: &str) {
    let _ = std::fs::remove_dir_all(kept(home, source));
}

/// Puts the program of `source` that waits here in use, and the one in use in its place. `false`: none waits here, or
/// it is not whole any more, and it has to be fetched.
pub fn swap(home: &Home, source: &str) -> Result<bool, String> {
    if native::installed(home).is_some_and(|n| of(&n) == source && !n.old) {
        return Ok(true);
    }
    let Some(note) = waiting(home, source) else { return Ok(false) };
    let file = kept(home, source).join(native::STARTER);
    if !update::sha256_file(&file)?.eq_ignore_ascii_case(&note.exe_sha256) {
        forget(home, source);
        return Ok(false);
    }
    native::install_of(home, &file, &note.version, source)?;
    Ok(true)
}

/// What the window says of one source.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct One {
    /// The one on this PC; empty: none.
    pub version: String,
    /// What is fetched when there is none here; empty: nothing can be.
    pub tag: String,
    pub size: u64,
}

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct View {
    pub active: &'static str,
    pub official: One,
    pub own: One,
}

/// `offered`: the release of a source that would be fetched over what is here.
pub fn view(home: &Home, offered: impl Fn(&str) -> Option<Release>) -> View {
    let one = |source: &str| match have(home, source) {
        Some(note) => One { version: note.version, ..One::default() },
        None => offered(source).map(|r| One { tag: r.tag, size: r.size, ..One::default() }).unwrap_or_default(),
    };
    View { active: active(home), official: one(OFFICIAL), own: one(OWN) }
}

/// The version a compiled Suspect Native says it is, as a tag (`v3.3.0-0.0.1`). `None`: the file is another program, or
/// one from before the launcher could start it.
pub fn version_in(exe: &Path) -> Option<String> {
    let said = |name: &str| resource_text(exe, name);
    if !said("OriginalFilename")?.eq_ignore_ascii_case(native::STARTER) {
        return None;
    }
    let tag = format!("v{}", said("ProductVersion")?.trim_start_matches('v'));
    (engine::tag_ok(&tag) && !native::too_old(&tag)).then_some(tag)
}

/// One text of a program's version resource, in the first language it has.
fn resource_text(exe: &Path, name: &str) -> Option<String> {
    use windows::core::{w, HSTRING};
    use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
    let file = HSTRING::from(exe.as_os_str());
    // SAFETY: the buffer is as long as Windows asked for and lives until the end; what it points into is read while it is
    // there, and no further than the length that came with it (bytes for the languages, UTF-16 units for a text).
    unsafe {
        let size = GetFileVersionInfoSizeW(&file, None);
        let mut data = vec![0u8; size as usize];
        if size == 0 || GetFileVersionInfoW(&file, None, size, data.as_mut_ptr().cast()).is_err() {
            return None;
        }
        let (mut at, mut len) = (std::ptr::null_mut(), 0u32);
        if !VerQueryValueW(data.as_ptr().cast(), w!("\\VarFileInfo\\Translation"), &mut at, &mut len).as_bool() || at.is_null() || len < 4 {
            return None;
        }
        let [lang, page] = std::ptr::read_unaligned(at as *const [u16; 2]);
        let key = HSTRING::from(format!("\\StringFileInfo\\{lang:04x}{page:04x}\\{name}"));
        let (mut at, mut len) = (std::ptr::null_mut(), 0u32);
        if !VerQueryValueW(data.as_ptr().cast(), &key, &mut at, &mut len).as_bool() || at.is_null() || len == 0 {
            return None;
        }
        let text = String::from_utf16_lossy(std::slice::from_raw_parts(at as *const u16, len as usize));
        Some(text.trim_end_matches('\0').trim().to_string()).filter(|t| !t.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::scratch::Scratch;

    fn put(home: &Home, bytes: &[u8], version: &str, source: &str) -> Note {
        let from = home.root.join("from.exe");
        std::fs::write(&from, bytes).unwrap();
        native::install_of(home, &from, version, source).unwrap()
    }

    fn in_use(home: &Home) -> Vec<u8> {
        std::fs::read(native::starter(home)).unwrap()
    }

    /// Either way the other program is there to go back to, and what the player has is not touched.
    #[test]
    fn going_from_one_to_the_other_and_back_fetches_nothing() {
        let s = Scratch::new("native-sources");
        let home = &s.0;
        assert_eq!((active(home), have(home, OFFICIAL), have(home, OWN)), (OFFICIAL, None, None));
        let save = native::native_home(home).join("data").join("save");
        std::fs::create_dir_all(save.parent().unwrap()).unwrap();
        std::fs::write(&save, b"the player's").unwrap();

        put(home, b"MZ official", "v3.3.0", OFFICIAL);
        assert!(!swap(home, OWN).unwrap(), "none here yet: it has to be fetched");
        assert_eq!((active(home), in_use(home)), (OFFICIAL, b"MZ official".to_vec()), "and nothing changed");

        put(home, b"MZ own", "v3.3.0-0.0.1", OWN);
        assert_eq!((active(home), in_use(home)), (OWN, b"MZ own".to_vec()));
        assert_eq!(have(home, OFFICIAL).unwrap().version, "v3.3.0");
        for (to, bytes, version) in [(OFFICIAL, &b"MZ official"[..], "v3.3.0"), (OWN, b"MZ own", "v3.3.0-0.0.1"), (OFFICIAL, b"MZ official", "v3.3.0")] {
            assert!(swap(home, to).unwrap());
            let now = native::installed(home).unwrap();
            assert_eq!((active(home), in_use(home), now.version.as_str()), (to, bytes.to_vec(), version));
            assert!(!kept(home, to).exists(), "the one in use is there once");
            assert!(swap(home, to).unwrap(), "asked for again, it stays");
        }
        assert_eq!(std::fs::read(&save).unwrap(), b"the player's");
    }

    /// An update is of the source in use, and leaves the other as it is.
    #[test]
    fn an_update_of_one_leaves_the_other() {
        let s = Scratch::new("native-sources-update");
        let home = &s.0;
        put(home, b"MZ official", "v3.3.0", OFFICIAL);
        put(home, b"MZ own", "v3.3.0-0.0.1", OWN);
        put(home, b"MZ own two", "v3.3.0-0.0.2", OWN);
        assert_eq!((have(home, OWN).unwrap().version.as_str(), have(home, OFFICIAL).unwrap().version.as_str()), ("v3.3.0-0.0.2", "v3.3.0"));
        // The official release that came after is fetched over the one that waits, and takes its place.
        put(home, b"MZ official two", "v3.3.1", OFFICIAL);
        assert_eq!((active(home), have(home, OWN).unwrap().version.as_str()), (OFFICIAL, "v3.3.0-0.0.2"));
        assert!(swap(home, OWN).unwrap() && in_use(home) == b"MZ own two");
        assert_eq!(have(home, OFFICIAL).unwrap().version, "v3.3.1");
    }

    /// The version before an update is one of the same source, and going to the other source and back leaves none.
    #[test]
    fn going_back_a_version_stays_with_its_source() {
        let s = Scratch::new("native-sources-before");
        let home = &s.0;
        let before = || native::installed(home).unwrap().before.map(|b| b.version);
        put(home, b"MZ official", "v3.3.0", OFFICIAL);
        put(home, b"MZ own", "v3.3.0-0.0.1", OWN);
        assert_eq!(before(), None, "the official one is there as a source, not as the version before");
        put(home, b"MZ own two", "v3.3.1-0.0.2", OWN);
        assert_eq!(before().as_deref(), Some("v3.3.0-0.0.1"));
        native::back(home).unwrap();
        assert_eq!((active(home), in_use(home), before().as_deref()), (OWN, b"MZ own".to_vec(), Some("v3.3.1-0.0.2")));
        assert_eq!(have(home, OFFICIAL).unwrap().version, "v3.3.0");
        for to in [OFFICIAL, OWN] {
            assert!(swap(home, to).unwrap());
            assert_eq!((active(home), before()), (to, None));
            assert_eq!(native::back(home).unwrap_err(), "native:no_before");
        }
        assert_eq!(in_use(home), b"MZ own");
    }

    /// A copy something changed is not put in use: it is thrown away and the release is fetched.
    #[test]
    fn a_copy_that_is_not_whole_is_not_used() {
        let s = Scratch::new("native-sources-damaged");
        let home = &s.0;
        put(home, b"MZ official", "v3.3.0", OFFICIAL);
        put(home, b"MZ own", "v3.3.0-0.0.1", OWN);
        std::fs::write(kept(home, OFFICIAL).join(native::STARTER), b"MZ offici").unwrap();
        assert!(!swap(home, OFFICIAL).unwrap());
        assert_eq!((active(home), in_use(home), have(home, OFFICIAL)), (OWN, b"MZ own".to_vec(), None));
    }

    #[test]
    fn an_install_from_before_there_were_two_is_told_by_its_number() {
        let note = |version: &str, source: &str| Note { version: version.into(), source: source.into(), ..Note::default() };
        for (version, source, is) in [("v3.3.0", "", OFFICIAL), ("", "", OFFICIAL), ("v3.3.0-meu-pc", "", OWN), ("v3.3.0-0.0.1", "", OWN), ("v3.4.0-beta", OFFICIAL, OFFICIAL), ("v3.3.0", OWN, OWN), ("v3.3.0", "another", OFFICIAL)] {
            assert_eq!(of(&note(version, source)), is, "{version} {source}");
        }
        assert_eq!((named(OWN), named("fork"), named("")), (Some(OWN), None, None));
        // Written down with its source, and read by a launcher that knows none.
        let text = serde_json::to_string(&note("v3.3.0", OWN)).unwrap();
        assert!(text.contains(r#""source":"own""#), "{text}");
    }

    #[test]
    fn what_could_be_fetched_is_said_of_a_source_that_is_not_here() {
        let s = Scratch::new("native-sources-view");
        let home = &s.0;
        let release = |source: &str| (source == OWN).then(|| Release { tag: "v3.3.0-0.0.1".into(), size: 7, ..Release::default() });
        put(home, b"MZ official", "v3.3.0", OFFICIAL);
        let v = view(home, release);
        assert_eq!((v.active, v.official), (OFFICIAL, One { version: "v3.3.0".into(), ..One::default() }));
        assert_eq!(v.own, One { version: String::new(), tag: "v3.3.0-0.0.1".into(), size: 7 });
        put(home, b"MZ own", "v3.3.0-0.0.1", OWN);
        assert_eq!(view(home, release).own, One { version: "v3.3.0-0.0.1".into(), ..One::default() });
    }

    /// The window's one list: engines of the official one, launcher of the fork alone, and either counts without the other.
    #[test]
    fn the_launcher_comes_from_the_fork_alone() {
        let release = |tag: &str| Release { tag: tag.into(), ..Release::default() };
        let list = |launcher: &str, engine: &str| update::Manifest { channel: "stable".into(), launcher: Some(release(launcher)), engines: vec![release(engine)], ..update::Manifest::default() };
        let (official, fork) = (list("v3.3.1", "v3.2.1"), update::Manifest { engines: Vec::new(), ..list("v3.3.0-0.0.1", "") });
        let tags = |m: &update::Manifest| (m.launcher.as_ref().map(|l| l.tag.clone()), m.engines.len());

        let (both, trouble) = crate::both_lists(Ok(official.clone()), Ok(fork.clone()), "stable").unwrap();
        assert_eq!((tags(&both), trouble.as_str()), ((Some("v3.3.0-0.0.1".into()), 1), ""));
        // No release of the fork yet: nothing is wrong, and the official launcher is not offered instead.
        let (one, trouble) = crate::both_lists(Ok(official.clone()), Err("channel_unpublished".into()), "stable").unwrap();
        assert_eq!((tags(&one), trouble.as_str()), ((None, 1), ""));
        let (one, trouble) = crate::both_lists(Ok(official), Err("manifest_signature".into()), "stable").unwrap();
        assert_eq!((tags(&one), trouble.as_str()), ((None, 1), "manifest_signature"));
        let (one, trouble) = crate::both_lists(Err("channel_unpublished".into()), Ok(fork), "experimental").unwrap();
        assert_eq!((tags(&one), trouble.as_str(), one.channel.as_str()), ((Some("v3.3.0-0.0.1".into()), 0), "channel_unpublished", "experimental"));
        assert_eq!(crate::both_lists(Err("offline".into()), Err("offline".into()), "stable").unwrap_err(), "offline");
    }

    /// Only a Suspect Native is taken by hand.
    #[test]
    fn another_program_is_not_taken_for_native() {
        let s = Scratch::new("native-sources-file");
        let text = s.0.root.join("a.exe");
        std::fs::write(&text, b"MZ nothing").unwrap();
        assert_eq!(version_in(&text), None);
        let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32").join("notepad.exe");
        assert_eq!(version_in(&system), None);
        assert_eq!(of_file(&text).unwrap(), OWN);
    }

    /// A compiled program says its whole number. `SUSPECT_NATIVE_EXE`: the file, `SUSPECT_NATIVE_TAG`: what it is.
    #[test]
    #[ignore = "needs a compiled Suspect Native"]
    fn a_compiled_native_says_its_version() {
        let file = PathBuf::from(std::env::var_os("SUSPECT_NATIVE_EXE").expect("SUSPECT_NATIVE_EXE"));
        assert_eq!(version_in(&file), std::env::var("SUSPECT_NATIVE_TAG").ok());
    }
}
