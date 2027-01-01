// SPDX-License-Identifier: GPL-3.0-or-later
//! The heat of an NVIDIA card while a game runs, as its driver tells it (NVML, which comes with the driver and needs no
//! administrator): the highest temperature, and for how long the card held its clock down because of heat. The last
//! reading is on the disk while the game runs, so it is still there after a PC that stopped. The card is only read.

use crate::gpu::{Card, NVIDIA};
use crate::home::Home;
use serde::{Deserialize, Serialize};
use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;

const EVERY: Duration = Duration::from_secs(1);
/// The driver takes some milliseconds over its counters, and far less over the rest: they are asked once in so many readings.
const COUNTERS_EVERY: u32 = 30;
/// The driver of a card that is gone may never answer: the end of a session waits this long for it.
const LAST_WORD: Duration = Duration::from_secs(2);

/// What a session keeps.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Heat {
    pub max_c: u32,
    pub max_w: u32,
    /// For how long the clock was held down because of heat: by the driver or by the card itself, whichever was
    /// longer, as both can be at it at once.
    pub slowed_ms: u64,
}

/// Shorter than this is no reason to say anything.
const WORTH_MS: u64 = 1000;

impl Heat {
    /// Whether the player is told that the card was slowed down.
    pub fn slowed(&self) -> bool {
        self.slowed_ms >= WORTH_MS
    }
}

/// The card at one moment.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq)]
pub struct Note {
    /// Seconds since 1970.
    pub at: u64,
    pub temp_c: u32,
    pub watts: u32,
    /// Its clock was held down because of heat.
    pub slowing: bool,
}

#[derive(Clone, Copy, Debug, Default)]
struct Reading {
    temp_c: u32,
    watts: u32,
    slowing: bool,
    /// The driver's own counters of it, in nanoseconds since the PC started: the driver's and the card's. `None`: not
    /// asked this time, or an earlier driver, which has none.
    slowed_ns: Option<[u64; 2]>,
}

#[derive(Default)]
struct Tally {
    heat: Heat,
    last: Option<[u64; 2]>,
    slowed_ns: [u64; 2],
}

impl Tally {
    fn take(&mut self, now: &Reading, every: Duration) {
        self.heat.max_c = self.heat.max_c.max(now.temp_c);
        self.heat.max_w = self.heat.max_w.max(now.watts);
        match (now.slowed_ns, self.last) {
            (Some(ns), Some(last)) => {
                for i in 0..2 {
                    // (A driver that started again counts from 0.)
                    self.slowed_ns[i] += ns[i].checked_sub(last[i]).unwrap_or(ns[i]);
                }
            }
            (None, None) if now.slowing => self.slowed_ns[0] += every.as_nanos() as u64,
            _ => {}
        }
        self.last = now.slowed_ns.or(self.last);
        self.heat.slowed_ms = self.slowed_ns[0].max(self.slowed_ns[1]) / 1_000_000;
    }
}

/// Reads until `stop` says so or is gone, and once more then. `read` is told whether to ask for the counters too.
fn watch(mut read: impl FnMut(bool) -> Option<Reading>, mut keep: impl FnMut(&Note, Heat), stop: &Receiver<()>, every: Duration) {
    let (mut tally, mut turn, mut over) = (Tally::default(), 0u32, false);
    loop {
        if let Some(now) = read(over || tally.last.is_none() || turn.is_multiple_of(COUNTERS_EVERY)) {
            tally.take(&now, every);
            keep(&Note { at: crate::home::now(), temp_c: now.temp_c, watts: now.watts, slowing: now.slowing }, tally.heat);
        }
        if over {
            return;
        }
        over = !matches!(stop.recv_timeout(every), Err(RecvTimeoutError::Timeout));
        turn = turn.wrapping_add(1);
    }
}

/// The card is read from here to [`Watch::end`], on a thread of its own. Dropped, it ends too.
pub struct Watch {
    stop: Sender<()>,
    over: Receiver<()>,
    /// As of the last reading: a card that was lost in the game has its figures up to then.
    heat: Arc<Mutex<Option<Heat>>>,
}

impl Watch {
    pub fn start(home: &Home, card: &Card) -> Option<Watch> {
        settle(home);
        if card.vendor != NVIDIA {
            return None;
        }
        let ((stop, stopped), (ends, over)) = (channel(), channel());
        let (path, id) = (live(home), (card.device << 16) | card.vendor);
        let heat = Arc::new(Mutex::new(None));
        let told = heat.clone();
        std::thread::Builder::new()
            .name("card-heat".into())
            .spawn(move || {
                let Some(card) = nvml::Card::of(id) else { return };
                let mut kept = Kept::make(&path);
                let keep = |note: &Note, heat| {
                    kept.iter_mut().for_each(|k| k.put(note));
                    *told.lock().unwrap_or_else(|e| e.into_inner()) = Some(heat);
                };
                watch(|counters| card.read(counters), keep, &stopped, EVERY);
                // Before the word of the end: whoever has that word finds no note of a session that is over.
                drop(kept);
                drop(ends);
            })
            .ok()?;
        Some(Watch { stop, over, heat })
    }

    /// `None`: the card never answered.
    pub fn end(self) -> Option<Heat> {
        drop(self.stop);
        let _ = self.over.recv_timeout(LAST_WORD);
        *self.heat.lock().unwrap_or_else(|e| e.into_inner())
    }
}

// ---- the last reading, for after a PC that stopped ----

/// The session that is on.
fn live(home: &Home) -> PathBuf {
    home.launcher().join("card-now.json")
}

/// The one the PC stopped in, until the player has read it.
fn left(home: &Home) -> PathBuf {
    home.launcher().join("card-stop.json")
}

const SLOT: usize = 128;

/// Two places in one file, written in turns and straight to the disk: a PC that stops in the middle of one leaves the other.
struct Kept {
    file: std::fs::File,
    path: PathBuf,
    turn: u64,
}

impl Kept {
    fn make(path: &Path) -> Option<Kept> {
        use std::os::windows::fs::OpenOptionsExt;
        use windows::Win32::Storage::FileSystem::FILE_FLAG_WRITE_THROUGH;
        std::fs::create_dir_all(path.parent()?).ok()?;
        let file = std::fs::OpenOptions::new().create(true).write(true).truncate(true).custom_flags(FILE_FLAG_WRITE_THROUGH.0).open(path).ok()?;
        Some(Kept { file, path: path.into(), turn: 0 })
    }

    fn put(&mut self, note: &Note) {
        let Ok(text) = serde_json::to_string(note) else { return };
        let place = self.turn % 2 * SLOT as u64;
        self.turn += 1;
        let _ = self.file.seek(SeekFrom::Start(place)).and_then(|_| self.file.write_all(format!("{text:<0$}\n", SLOT - 1).as_bytes()));
    }
}

impl Drop for Kept {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

fn newest(bytes: &[u8]) -> Option<Note> {
    bytes.chunks(SLOT).filter_map(|slot| serde_json::from_slice::<Note>(slot).ok()).max_by_key(|note| note.at)
}

/// Whether the PC stopped with the session of a note open: it started again after the note, and Windows had not been
/// shut down in between. A launcher that was closed before its game leaves a note too, and there Windows was.
fn cut_off(at: u64, started: u64, shut_down: Option<u64>) -> bool {
    at < started && shut_down.is_some_and(|shut| shut < at)
}

/// Seconds since 1970 of the last time Windows was shut down in order.
fn shut_down() -> Option<u64> {
    let filetime = crate::gpu::reg_u64(HKEY_LOCAL_MACHINE, r"SYSTEM\CurrentControlSet\Control\Windows", "ShutdownTime")?;
    (filetime / 10_000_000).checked_sub(11_644_473_600)
}

/// Puts the note of a session the PC stopped in where the next session does not write.
fn settle(home: &Home) {
    settle_as(home, crate::boost::pc_started(), shut_down());
}

fn settle_as(home: &Home, started: u64, shut_down: Option<u64>) {
    let from = live(home);
    let Some(note) = std::fs::read(&from).ok().as_deref().and_then(newest) else { return };
    if cut_off(note.at, started, shut_down) {
        let _ = std::fs::rename(&from, left(home));
    }
}

/// The card's last reading before the PC stopped with the game open, until [`forget`].
pub fn stop(home: &Home) -> Option<Note> {
    settle(home);
    newest(&std::fs::read(left(home)).ok()?)
}

pub fn forget(home: &Home) {
    let _ = std::fs::remove_file(left(home));
}

mod nvml {
    //! The few functions of NVIDIA's management library that are asked, from the library in Windows' own folder. It is
    //! never let go: a driver in trouble may not come back from that call.

    use super::Reading;
    use std::ffi::c_void;
    use windows::core::{s, w, PCSTR};
    use windows::Win32::Foundation::HMODULE;
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};

    type Device = *mut c_void;
    type Get<T> = unsafe extern "C" fn(Device, *mut T) -> u32;
    type Temperature = unsafe extern "C" fn(Device, u32, *mut u32) -> u32;
    type Fields = unsafe extern "C" fn(Device, i32, *mut Field) -> u32;

    /// `NVML_CLOCKS_EVENT_REASON` bits: held down because of heat by the driver, and by the card.
    const HEAT: u64 = 0x20 | 0x40;
    /// `NVML_FI_DEV_CLOCKS_EVENT_REASON_SW_THERM_SLOWDOWN` and `.._HW_THERM_SLOWDOWN`, in nanoseconds.
    const SLOWED: [u32; 2] = [269, 270];
    const UNSIGNED_LONG_LONG: u32 = 3;

    /// `nvmlFieldValue_t`.
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Field {
        id: u32,
        scope: u32,
        timestamp: i64,
        latency_us: i64,
        kind: u32,
        result: u32,
        value: u64,
    }

    /// `nvmlPciInfo_t`.
    #[repr(C)]
    #[derive(Default)]
    struct Pci {
        bus_id_legacy: [u8; 16],
        domain: u32,
        bus: u32,
        device: u32,
        /// The device's number over its maker's.
        id: u32,
        subsystem: u32,
        bus_id: [u8; 32],
    }

    pub struct Card {
        device: Device,
        temperature: Temperature,
        power: Option<Get<u32>>,
        reasons: Option<Get<u64>>,
        fields: Option<Fields>,
    }

    /// # Safety
    /// `T` is the type of the function of that name.
    unsafe fn named<T: Copy>(library: HMODULE, name: PCSTR) -> Option<T> {
        const { assert!(size_of::<T>() == size_of::<usize>()) };
        unsafe { GetProcAddress(library, name).map(|f| std::mem::transmute_copy(&f)) }
    }

    impl Card {
        /// The card with this number. `None` without the library, without the card, and with two of the same number: which
        /// of them the game is on is not known here.
        pub fn of(id: u32) -> Option<Card> {
            // SAFETY: the types are those of nvml.h, and what each call writes to is ours and lives through it.
            unsafe {
                let library = LoadLibraryExW(w!("nvml.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
                let init: unsafe extern "C" fn() -> u32 = named(library, s!("nvmlInit_v2"))?;
                let count: unsafe extern "C" fn(*mut u32) -> u32 = named(library, s!("nvmlDeviceGetCount_v2"))?;
                let by_index: unsafe extern "C" fn(u32, *mut Device) -> u32 = named(library, s!("nvmlDeviceGetHandleByIndex_v2"))?;
                let pci: Get<Pci> = named(library, s!("nvmlDeviceGetPciInfo_v3"))?;
                let temperature = named(library, s!("nvmlDeviceGetTemperature"))?;
                let mut cards = 0;
                if init() != 0 || count(&mut cards) != 0 {
                    return None;
                }
                let mut same = (0..cards).filter_map(|i| {
                    let (mut device, mut info) = (std::ptr::null_mut(), Pci::default());
                    (by_index(i, &mut device) == 0 && pci(device, &mut info) == 0 && info.id == id).then_some(device)
                });
                let device = same.next()?;
                if same.next().is_some() {
                    return None;
                }
                Some(Card {
                    device,
                    temperature,
                    power: named(library, s!("nvmlDeviceGetPowerUsage")),
                    reasons: named(library, s!("nvmlDeviceGetCurrentClocksThrottleReasons")),
                    fields: named(library, s!("nvmlDeviceGetFieldValues")),
                })
            }
        }

        /// `None`: the card gives no temperature now, or is gone.
        pub fn read(&self, counters: bool) -> Option<Reading> {
            let (mut temp_c, mut milliwatts, mut reasons) = (0, 0, 0);
            let mut slowed = SLOWED.map(|id| Field { id, ..Field::default() });
            // SAFETY: as in `of`; the device is of a library that stays loaded.
            unsafe {
                if (self.temperature)(self.device, 0, &mut temp_c) != 0 {
                    return None;
                }
                // What a card does not say stays 0.
                self.power.map(|get| get(self.device, &mut milliwatts));
                self.reasons.map(|get| get(self.device, &mut reasons));
                let told = counters && self.fields.is_some_and(|get| get(self.device, slowed.len() as i32, slowed.as_mut_ptr()) == 0);
                Some(Reading {
                    temp_c,
                    watts: (milliwatts + 500) / 1000,
                    slowing: reasons & HEAT != 0,
                    slowed_ns: (told && slowed.iter().all(|f| f.result == 0 && f.kind == UNSIGNED_LONG_LONG)).then(|| slowed.map(|f| f.value)),
                })
            }
        }
    }

    #[test]
    fn the_structures_are_as_large_as_in_nvml_h() {
        assert_eq!((size_of::<Field>(), size_of::<Pci>()), (40, 68));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::scratch::Scratch;

    fn at(temp_c: u32, watts: u32, slowed_ms: Option<[u64; 2]>) -> Reading {
        Reading { temp_c, watts, slowing: false, slowed_ns: slowed_ms.map(|both| both.map(|ms| ms * 1_000_000)) }
    }

    #[test]
    fn a_session_counts_only_what_was_slowed_in_it() {
        let mut t = Tally::default();
        for r in [at(70, 100, Some([4000, 500])), at(79, 123, Some([5500, 700])), at(76, 110, Some([6400, 700]))] {
            t.take(&r, EVERY);
        }
        assert_eq!(t.heat, Heat { max_c: 79, max_w: 123, slowed_ms: 2400 });
        // The driver started again, and its counters with it.
        t.take(&at(60, 40, Some([300, 0])), EVERY);
        assert_eq!(t.heat.slowed_ms, 2700);
    }

    #[test]
    fn a_driver_without_counters_is_counted_by_its_readings() {
        let mut t = Tally::default();
        for slowing in [false, true, true, false] {
            t.take(&Reading { slowing, ..at(80, 100, None) }, EVERY);
        }
        assert_eq!(t.heat.slowed_ms, 2000);
    }

    #[test]
    fn it_reads_until_it_is_told_and_keeps_the_figures_of_a_card_that_is_gone() {
        let (stop, stopped) = channel();
        let (mut left, mut kept, mut stop) = (vec![at(78, 118, None), at(71, 100, None)], Vec::new(), Some(stop));
        let read = |_| {
            let now = left.pop();
            if now.is_none() {
                stop.take();
            }
            now
        };
        watch(read, |note, heat| kept.push((note.temp_c, heat.max_c)), &stopped, Duration::from_millis(1));
        assert_eq!(kept, [(71, 71), (78, 78)]);
    }

    #[test]
    fn the_counters_are_asked_first_last_and_seldom_between() {
        let (stop, stopped) = channel();
        let (mut asked, mut stop, mut last) = (Vec::new(), Some(stop), Heat::default());
        let read = |counters: bool| {
            asked.push(counters);
            if asked.len() == 4 {
                stop.take();
            }
            // Slowed at every look, and 10 ms more on the counters each time.
            Some(Reading { slowing: true, ..at(70, 100, counters.then_some([asked.len() as u64 * 10, 0])) })
        };
        watch(read, |_, heat| last = heat, &stopped, Duration::from_millis(1));
        assert_eq!(asked, [true, false, false, false, true]);
        assert_eq!(last.slowed_ms, 40, "by the counters alone, where there are any");
    }

    #[test]
    fn a_note_cut_in_half_leaves_the_one_before() {
        let s = Scratch::new("heat-slots");
        let path = live(&s.0);
        let mut kept = Kept::make(&path).unwrap();
        for i in 1..=3 {
            kept.put(&Note { at: i, temp_c: 70 + i as u32, watts: 100, slowing: i == 3 });
        }
        let mut bytes = std::fs::read(&path).unwrap();
        assert_eq!(newest(&bytes), Some(Note { at: 3, temp_c: 73, watts: 100, slowing: true }));
        // The third went over the first.
        bytes[10..SLOT].fill(0);
        assert_eq!(newest(&bytes).map(|n| n.at), Some(2));
        assert_eq!(newest(&[0; 2 * SLOT]), None);
        drop(kept);
        assert!(!path.exists(), "a session that ended leaves no note");
        let longest = Note { at: u64::MAX, temp_c: u32::MAX, watts: u32::MAX, slowing: false };
        assert!(serde_json::to_string(&longest).unwrap().len() < SLOT);
    }

    #[test]
    fn only_a_pc_that_stopped_with_the_game_open_leaves_word_of_it() {
        // Noted at 100: (the PC's start, the last shutdown in order, whether the PC stopped).
        for (started, shut, word) in [(160, Some(40), true), (50, Some(40), false), (160, Some(130), false), (160, Some(100), false), (160, None, false)] {
            let s = Scratch::new("heat-stop");
            let mut kept = Kept::make(&live(&s.0)).unwrap();
            let note = Note { at: 100, temp_c: 91, watts: 120, slowing: true };
            kept.put(&note);
            std::mem::forget(kept);
            settle_as(&s.0, started, shut);
            assert_eq!(std::fs::read(left(&s.0)).ok().as_deref().and_then(newest), word.then_some(note), "{started} {shut:?}");
            // The next session's own note does not touch it.
            drop(Kept::make(&live(&s.0)));
            assert_eq!(left(&s.0).exists(), word);
            forget(&s.0);
            assert!(!left(&s.0).exists());
        }
    }

    /// `cargo test --release this_pcs_card -- --ignored --nocapture`: beside `nvidia-smi -q -d PERFORMANCE,TEMPERATURE,POWER`.
    #[test]
    #[ignore = "reads this PC's card"]
    fn this_pcs_card() {
        let pc = crate::gpu::read();
        let card = pc.card.expect("an NVIDIA card");
        println!("{:?}", nvml::Card::of((card.device << 16) | card.vendor).expect("NVML").read(true).expect("a reading"));
        println!("shut down {:?}, started {}", shut_down(), crate::boost::pc_started());
        let s = Scratch::new("heat-card");
        let w = Watch::start(&s.0, &card).unwrap();
        std::thread::sleep(Duration::from_millis(2500));
        let kept = newest(&std::fs::read(live(&s.0)).unwrap()).unwrap();
        assert!(kept.temp_c > 0 && crate::home::now() - kept.at < 3, "{kept:?}");
        let heat = w.end().unwrap();
        println!("{heat:?}");
        assert!(heat.max_c >= kept.temp_c && !live(&s.0).exists());
    }
}
