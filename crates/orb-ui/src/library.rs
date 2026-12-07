//! The pattern library (this fork's addition; ReBorn plan phase 2,
//! `docs/PLAN_reborn_mode_v1.0_2026-12-02.md` in the fork's project folder).
//!
//! A scan reads every song (`.rbs`, ReBirth 2 and 1.x) in the songs folder and every mod's demo
//! song (`Demo.rbs` inside an `.rbm`) in the mods folder, their sub-folders included, and keeps:
//!
//! - every pattern of every 303, 808 and 909 that has a step set, each distinct pattern once (the
//!   two 303s share one table), with the songs it came from;
//! - every sound (patch): the knob settings of each 303, 808 and 909 that plays at least one
//!   pattern in its song, each distinct one once.
//!
//! Nothing else of a file is kept: no samples, no pictures, no tracks. The library lives in the
//! settings folder's `library` folder as `library.json` (the files read, the sources, the
//! counts) and `library.bin` (the bytes of every table, fixed size per entry: a 303 pattern is
//! 98 bytes, a drum pattern 194, a 303 sound 12, an 808 sound 32, a 909 sound 33, the engine's
//! own forms, `docs/RBS42.txt`).
//!
//! The first start with a settings file opens Options > Pattern Library... once; when a songs
//! or mods folder is already set, the scan starts at once. A scan runs on its own thread; the
//! window shows its progress. The grids' right-click menu takes patterns and sounds from the
//! library ([`crate::row_menu`]).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};

use orb_engine::song::Device;
use serde::{Deserialize, Serialize};

use crate::app::App;

/// The library's devices: 0 the 303s, 1 the 808, 2 the 909.
pub const DEVICES: [&str; 3] = ["303", "808", "909"];
/// A pattern's size per device (the link's form, [`crate::link::Link::pattern`]).
pub const PATTERN_LEN: [usize; 3] = [98, 194, 194];
/// A sound's size per device: the device's parameter bytes (controllers 0 and 1, on and the
/// selected pattern, are kept as 0).
pub const PATCH_LEN: [usize; 3] = [12, 32, 33];
/// The sources kept per entry (the count of uses goes on past it).
pub const MAX_SOURCES: usize = 8;
/// The failures listed (the count goes on past it).
pub const MAX_FAILED: usize = 200;
pub const META: &str = "library.json";
pub const DATA: &str = "library.bin";
/// 2 (2026-12-03): the keys of the songs and the 303 patterns. A library of another format is
/// scanned again by the start-up check.
pub const FORMAT: u32 = 2;
/// No key (a drum pattern, a sound, a pattern of rests).
pub const NO_KEY: u8 = 255;

/// The library device of row `r` (0 and 1 the 303s, 2 the 808, 3 the 909).
pub fn device_of_row(r: usize) -> usize {
    [0, 0, 1, 2][r.min(3)]
}

/// The engine device of row `r`.
pub fn engine_device(r: usize) -> Device {
    [
        Device::Tb303_1,
        Device::Tb303_2,
        Device::Tr808,
        Device::Tr909,
    ][r.min(3)]
}

/// The library folder beside the settings file `settings_file`.
pub fn folder(settings_file: &Path) -> PathBuf {
    settings_file
        .parent()
        .map_or_else(|| PathBuf::from("library"), |d| d.join("library"))
}

/// A file the library read.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Source {
    pub path: String,
    /// A mod's demo song (the path is the mod's).
    pub demo: bool,
    /// The mod the song names ("Standard ReBirth" for the built-in sounds).
    pub mod_name: String,
    /// BPM * 1000.
    pub tempo: u32,
    /// The sound of each row's device in this song (an index into the device's sound table),
    /// when the device plays a pattern.
    pub patches: [Option<u32>; 4],
    /// The song's key as heard: both 303s' patterns, each moved by its Tune
    /// ([`crate::musickey`]); none without 303 notes.
    #[serde(default)]
    pub key: Option<crate::musickey::Key>,
}

/// One table: entries of `len` bytes each, each with the sources it came from (`source * 4 +
/// row`, at most [`MAX_SOURCES`]) and how often it was found.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table {
    pub len: usize,
    pub bytes: Vec<u8>,
    pub sources: Vec<Vec<u32>>,
    pub uses: Vec<u32>,
    /// Per entry: the written key of a 303 pattern ([`crate::musickey::Key::code`]), else
    /// [`NO_KEY`].
    pub keys: Vec<u8>,
}

impl Table {
    fn new(len: usize) -> Self {
        Self {
            len,
            ..Self::default()
        }
    }

    pub fn count(&self) -> usize {
        self.uses.len()
    }

    pub fn get(&self, i: usize) -> &[u8] {
        &self.bytes[i * self.len..][..self.len]
    }

    /// The first source of entry `i`: (source index, row).
    pub fn first_source(&self, i: usize) -> Option<(usize, usize)> {
        self.sources[i]
            .first()
            .map(|&s| ((s / 4) as usize, (s % 4) as usize))
    }
}

/// The library.
#[derive(Clone, Debug, PartialEq)]
pub struct Library {
    /// When the scan ended, `YYYY-MM-DD HH:MM UTC`.
    pub scanned: String,
    pub songs_dir: Option<String>,
    pub mods_dir: Option<String>,
    /// Song files read, mod demo songs read.
    pub songs: usize,
    pub demos: usize,
    /// Mods with no demo song (not failures).
    pub mods_without_demo: usize,
    /// Files that could not be read, with why (at most [`MAX_FAILED`]), and how many.
    pub failed: Vec<String>,
    pub failed_count: usize,
    pub sources: Vec<Source>,
    /// By device ([`DEVICES`]).
    pub patterns: [Table; 3],
    pub patches: [Table; 3],
}

impl Library {
    pub fn empty() -> Self {
        Self {
            scanned: String::new(),
            songs_dir: None,
            mods_dir: None,
            songs: 0,
            demos: 0,
            mods_without_demo: 0,
            failed: Vec::new(),
            failed_count: 0,
            sources: Vec::new(),
            patterns: std::array::from_fn(|d| Table::new(PATTERN_LEN[d])),
            patches: std::array::from_fn(|d| Table::new(PATCH_LEN[d])),
        }
    }

    /// The source's file name for entry `i` of pattern table `d`.
    pub fn pattern_source_name(&self, d: usize, i: usize) -> Option<String> {
        let (s, _) = self.patterns[d].first_source(i)?;
        let src = self.sources.get(s)?;
        let name = Path::new(&src.path)
            .file_name()
            .map_or_else(|| src.path.clone(), |n| n.to_string_lossy().into_owned());
        Some(if src.demo {
            format!("{name} (demo song)")
        } else {
            name
        })
    }

    /// The sound that played pattern `i` of table `d` in its first source.
    pub fn patch_of_pattern(&self, d: usize, i: usize) -> Option<usize> {
        let (s, row) = self.patterns[d].first_source(i)?;
        self.sources.get(s)?.patches[row].map(|p| p as usize)
    }

    /// The tempo (BPM * 1000) of the first song pattern `i` of table `d` came from.
    pub fn pattern_tempo(&self, d: usize, i: usize) -> Option<u32> {
        let (s, _) = self.patterns[d].first_source(i)?;
        self.sources.get(s).map(|src| src.tempo)
    }

    /// The written key of 303 pattern `i`.
    pub fn pattern_key(&self, i: usize) -> Option<crate::musickey::Key> {
        crate::musickey::Key::from_code(*self.patterns[0].keys.get(i)?)
    }

    /// The patterns of table `d` from songs within `tol` (a fraction) of `tempo` (BPM * 1000;
    /// any tempo when `None`) and, for the 303s, of written key `key` when one is given.
    pub fn candidates(
        &self,
        d: usize,
        tempo: Option<u32>,
        tol: f64,
        key: Option<crate::musickey::Key>,
    ) -> Vec<usize> {
        (0..self.patterns[d].count())
            .filter(|&i| {
                let t_ok = match (tempo, self.pattern_tempo(d, i)) {
                    (None, _) => true,
                    (Some(want), Some(t)) => {
                        (f64::from(t) - f64::from(want)).abs() <= f64::from(want) * tol
                    }
                    (Some(_), None) => false,
                };
                t_ok && (d != 0 || key.is_none() || self.pattern_key(i) == key)
            })
            .collect()
    }

    /// A random pattern of table `d` near `tempo` (within 3%, then 6, 10, 20%, then any tempo)
    /// and, for the 303s, of written key `key`; `None` when there is none.
    pub fn pick_matching(
        &self,
        d: usize,
        tempo: Option<u32>,
        key: Option<crate::musickey::Key>,
        rng: &mut crate::random303::Rng,
    ) -> Option<usize> {
        for tol in [0.03, 0.06, 0.10, 0.20] {
            let c = self.candidates(d, tempo, tol, key);
            if !c.is_empty() {
                return Some(c[rng.below(c.len())]);
            }
        }
        let c = self.candidates(d, None, 0.0, key);
        (!c.is_empty()).then(|| c[rng.below(c.len())])
    }

    /// This fork's matching pick (Doug 2026-12-07: "it brings in other patterns +/- 5bpm ...
    /// THEN, if the library one is in a different key, we automatically transpose"): a random
    /// pattern of table `d` from songs within 5 BPM of `tempo` (BPM * 1000), then 10, then 20,
    /// then any tempo, in any key (the caller moves a 303 line into its key), other than those
    /// in `avoid` while there are others.
    pub fn pick_near(
        &self,
        d: usize,
        tempo: Option<u32>,
        avoid: &[usize],
        rng: &mut crate::random303::Rng,
    ) -> Option<usize> {
        let mut windows: Vec<Option<u32>> = vec![Some(5_000), Some(10_000), Some(20_000)];
        windows.push(None);
        for w in windows {
            let c = match (tempo, w) {
                (Some(t), Some(w)) => {
                    self.candidates(d, Some(t), f64::from(w) / f64::from(t.max(1)), None)
                }
                _ => self.candidates(d, None, 0.0, None),
            };
            if c.is_empty() {
                continue;
            }
            let fresh: Vec<usize> = c.iter().copied().filter(|i| !avoid.contains(i)).collect();
            let from = if fresh.is_empty() { &c } else { &fresh };
            return Some(from[rng.below(from.len())]);
        }
        None
    }

    /// One line of what the library holds.
    pub fn summary(&self) -> String {
        format!(
            "{} patterns (303 {}, 808 {}, 909 {}) and {} sounds from {} songs and {} mod demo songs",
            group(self.patterns.iter().map(Table::count).sum()),
            group(self.patterns[0].count()),
            group(self.patterns[1].count()),
            group(self.patterns[2].count()),
            group(self.patches.iter().map(Table::count).sum()),
            group(self.songs),
            group(self.demos),
        )
    }
}

/// Library pattern `i` for row `r` as it is written: a 303 line moved into the written key `to`
/// ([`crate::musickey::shift_to`], through the 303 editor's transpose); the semitones it moved.
fn library_bytes(
    lib: &Library,
    r: usize,
    i: usize,
    to: Option<crate::musickey::Key>,
) -> (Vec<u8>, i32) {
    let mut bytes = lib.patterns[device_of_row(r)].get(i).to_vec();
    let shift = match (r < 2, to, lib.pattern_key(i)) {
        (true, Some(to), Some(from)) => crate::musickey::shift_to(from, to),
        _ => 0,
    };
    for _ in 0..shift.unsigned_abs() {
        bytes = crate::pattern_editor::transposed(&bytes, shift > 0);
    }
    (bytes, shift)
}

/// `n` with thousands separators.
pub fn group(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// Builds a library, keeping each distinct entry once.
pub struct Builder {
    pub lib: Library,
    seen: [HashMap<Vec<u8>, u32>; 6],
}

impl Default for Builder {
    fn default() -> Self {
        Self::new()
    }
}

impl Builder {
    pub fn new() -> Self {
        Self {
            lib: Library::empty(),
            seen: Default::default(),
        }
    }

    /// Adds `bytes` to table `t` (0..3 patterns, 3..6 sounds) from `tag` (`source * 4 + row`).
    fn add(&mut self, t: usize, bytes: Vec<u8>, tag: u32) -> u32 {
        let table = if t < 3 {
            &mut self.lib.patterns[t]
        } else {
            &mut self.lib.patches[t - 3]
        };
        if let Some(&i) = self.seen[t].get(&bytes) {
            let k = i as usize;
            table.uses[k] += 1;
            if table.sources[k].len() < MAX_SOURCES {
                table.sources[k].push(tag);
            }
            return i;
        }
        let i = table.uses.len() as u32;
        table.bytes.extend_from_slice(&bytes);
        table.sources.push(vec![tag]);
        table.uses.push(1);
        let key = if t == 0 {
            crate::musickey::pattern_key(&bytes).map_or(NO_KEY, |k| k.code())
        } else {
            NO_KEY
        };
        table.keys.push(key);
        self.seen[t].insert(bytes, i);
        i
    }

    /// Adds the patterns and sounds of `song`, read from `path`.
    pub fn ingest(&mut self, song: &orb_engine::song::Song, path: &str, demo: bool) {
        let src = self.lib.sources.len() as u32;
        let mut patches = [None; 4];
        let mut heard = [0.0f32; 12];
        for (row, patch_slot) in patches.iter_mut().enumerate() {
            let d = device_of_row(row);
            let payload = song.device_payload(engine_device(row));
            let (plen, len) = (PATCH_LEN[d], PATTERN_LEN[d]);
            if payload.len() < plen + 32 * len {
                continue;
            }
            let mut any = false;
            for p in 0..32 {
                let b = &payload[plen + p * len..][..len];
                if crate::link::is_empty_pattern(row, b) {
                    continue;
                }
                any = true;
                if row < 2 {
                    let h = crate::musickey::histogram(b);
                    let h = crate::musickey::rotated(&h, crate::musickey::tune_semis(payload[2]));
                    for (a, x) in heard.iter_mut().zip(h) {
                        *a += x;
                    }
                }
                self.add(d, b.to_vec(), src * 4 + row as u32);
            }
            if any {
                let mut patch = payload[..plen].to_vec();
                patch[0] = 0;
                patch[1] = 0;
                *patch_slot = Some(self.add(3 + d, patch, src * 4 + row as u32));
            }
        }
        if demo {
            self.lib.demos += 1;
        } else {
            self.lib.songs += 1;
        }
        self.lib.sources.push(Source {
            path: path.to_string(),
            demo,
            mod_name: song.mod_name.clone(),
            tempo: song.globals.tempo,
            patches,
            key: crate::musickey::detect(&heard),
        });
    }

    pub fn fail(&mut self, what: String) {
        self.lib.failed_count += 1;
        if self.lib.failed.len() < MAX_FAILED {
            self.lib.failed.push(what);
        }
    }
}

/// A scan's progress, shared with the window.
#[derive(Debug, Default)]
pub struct Progress {
    pub done: AtomicUsize,
    pub total: AtomicUsize,
    pub cancel: AtomicBool,
}

/// The `.rbs` and `.rbm` files under `roots`, sub-folders included, each once, sorted: (path,
/// is a mod). Hidden entries (a name starting with a dot) and links are skipped.
pub fn find_files(roots: &[&Path]) -> Vec<(PathBuf, bool)> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut stack: Vec<PathBuf> = roots.iter().map(|p| p.to_path_buf()).collect();
    while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        for e in rd.flatten() {
            let p = e.path();
            if e.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            let Ok(m) = std::fs::symlink_metadata(&p) else {
                continue;
            };
            if m.file_type().is_symlink() {
                continue;
            }
            if m.is_dir() {
                stack.push(p);
                continue;
            }
            let ext = p
                .extension()
                .map(|x| x.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default();
            let is_mod = match ext.as_str() {
                "rbs" => false,
                "rbm" => true,
                _ => continue,
            };
            if seen.insert(p.clone()) {
                out.push((p, is_mod));
            }
        }
    }
    out.sort();
    out
}

/// The demo song of the mod file `bytes`: `Ok(None)` when the mod has none.
fn mod_demo(bytes: Vec<u8>) -> Result<Option<Vec<u8>>, String> {
    let rbm = rbm::Rbm::parse(bytes).map_err(|e| format!("not a mod: {e}"))?;
    let Some(chunk) = rbm.find("Demo.rbs") else {
        return Ok(None);
    };
    let table = rbm::KeyTable::embedded(&rbm).ok_or("its demo song cannot be decoded (no key)")?;
    if !table.covers(chunk.size, rbm.chunk_key(chunk)) {
        return Err("its demo song cannot be decoded (needs orb mod recrypt)".into());
    }
    rbm.file(chunk, &table)
        .map(Some)
        .map_err(|e| format!("its demo song cannot be decoded: {e}"))
}

/// Reads every file under the songs and mods folders into a library (see the module's text).
/// Stops early, with what it has, when `progress.cancel` is set.
pub fn scan(songs: Option<&Path>, mods: Option<&Path>, progress: &Progress) -> Library {
    let roots: Vec<&Path> = [songs, mods].into_iter().flatten().collect();
    let files = find_files(&roots);
    progress.total.store(files.len(), Ordering::Relaxed);
    let mut b = Builder::new();
    b.lib.songs_dir = songs.map(|p| p.display().to_string());
    b.lib.mods_dir = mods.map(|p| p.display().to_string());
    for (i, (path, is_mod)) in files.iter().enumerate() {
        if progress.cancel.load(Ordering::Relaxed) {
            break;
        }
        let label = path.display().to_string();
        match std::fs::read(path) {
            Err(e) => b.fail(format!("{label}: cannot read: {e}")),
            Ok(bytes) => {
                let song = if *is_mod {
                    match mod_demo(bytes) {
                        Ok(Some(s)) => Some(s),
                        Ok(None) => {
                            b.lib.mods_without_demo += 1;
                            None
                        }
                        Err(e) => {
                            b.fail(format!("{label}: {e}"));
                            None
                        }
                    }
                } else {
                    Some(bytes)
                };
                if let Some(data) = song {
                    match crate::session::open_bytes(&data, &label) {
                        Ok(o) => b.ingest(&o.engine, &label, *is_mod),
                        Err(e) => b.fail(e),
                    }
                }
            }
        }
        progress.done.store(i + 1, Ordering::Relaxed);
    }
    b.lib.scanned = crate::groove::stamp_now().1;
    b.lib
}

#[derive(Serialize, Deserialize)]
struct TableMeta {
    len: usize,
    count: usize,
    sources: Vec<Vec<u32>>,
    uses: Vec<u32>,
    keys: Vec<u8>,
}

#[derive(Serialize, Deserialize)]
struct Meta {
    format: u32,
    scanned: String,
    songs_dir: Option<String>,
    mods_dir: Option<String>,
    songs: usize,
    demos: usize,
    mods_without_demo: usize,
    failed: Vec<String>,
    failed_count: usize,
    sources: Vec<Source>,
    /// 303, 808, 909 patterns, then 303, 808, 909 sounds: `library.bin` holds their bytes in
    /// this order.
    tables: Vec<TableMeta>,
}

fn tables(lib: &Library) -> [&Table; 6] {
    [
        &lib.patterns[0],
        &lib.patterns[1],
        &lib.patterns[2],
        &lib.patches[0],
        &lib.patches[1],
        &lib.patches[2],
    ]
}

/// Writes `lib` into the folder `dir` (each file written beside and then moved in place).
pub fn write(dir: &Path, lib: &Library) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let ts = tables(lib);
    let meta = Meta {
        format: FORMAT,
        scanned: lib.scanned.clone(),
        songs_dir: lib.songs_dir.clone(),
        mods_dir: lib.mods_dir.clone(),
        songs: lib.songs,
        demos: lib.demos,
        mods_without_demo: lib.mods_without_demo,
        failed: lib.failed.clone(),
        failed_count: lib.failed_count,
        sources: lib.sources.clone(),
        tables: ts
            .iter()
            .map(|t| TableMeta {
                len: t.len,
                count: t.count(),
                sources: t.sources.clone(),
                uses: t.uses.clone(),
                keys: t.keys.clone(),
            })
            .collect(),
    };
    let mut data = Vec::new();
    for t in ts {
        data.extend_from_slice(&t.bytes);
    }
    let text = serde_json::to_string(&meta).map_err(|e| e.to_string())?;
    let put = |name: &str, bytes: &[u8]| -> Result<(), String> {
        let tmp = dir.join(format!("{name}.part"));
        let path = dir.join(name);
        std::fs::write(&tmp, bytes).map_err(|e| format!("{}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, &path).map_err(|e| format!("{}: {e}", path.display()))
    };
    put(DATA, &data)?;
    put(META, text.as_bytes())
}

/// The format of the library in `dir` (`None`: none there, or not readable).
pub fn stored_format(dir: &Path) -> Option<u32> {
    let text = std::fs::read_to_string(dir.join(META)).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    v.get("format")?.as_u64().map(|f| f as u32)
}

/// Reads the library in the folder `dir`.
pub fn read(dir: &Path) -> Result<Library, String> {
    let mp = dir.join(META);
    let text = std::fs::read_to_string(&mp).map_err(|e| format!("{}: {e}", mp.display()))?;
    let meta: Meta = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", mp.display()))?;
    if meta.format != FORMAT || meta.tables.len() != 6 {
        return Err(format!(
            "{}: not a library this version reads",
            mp.display()
        ));
    }
    let dp = dir.join(DATA);
    let data = std::fs::read(&dp).map_err(|e| format!("{}: {e}", dp.display()))?;
    let want: usize = meta.tables.iter().map(|t| t.len * t.count).sum();
    let sizes = [98, 194, 194, 12, 32, 33];
    let shapes_ok = meta.tables.iter().zip(sizes).all(|(t, n)| {
        t.len == n
            && t.sources.len() == t.count
            && t.uses.len() == t.count
            && t.keys.len() == t.count
    });
    if data.len() != want || !shapes_ok {
        return Err(format!("{}: does not match {}", dp.display(), META));
    }
    let mut lib = Library::empty();
    let mut at = 0;
    for (k, t) in meta.tables.into_iter().enumerate() {
        let n = t.len * t.count;
        let table = Table {
            len: t.len,
            bytes: data[at..at + n].to_vec(),
            sources: t.sources,
            uses: t.uses,
            keys: t.keys,
        };
        at += n;
        if k < 3 {
            lib.patterns[k] = table;
        } else {
            lib.patches[k - 3] = table;
        }
    }
    lib.scanned = meta.scanned;
    lib.songs_dir = meta.songs_dir;
    lib.mods_dir = meta.mods_dir;
    lib.songs = meta.songs;
    lib.demos = meta.demos;
    lib.mods_without_demo = meta.mods_without_demo;
    lib.failed = meta.failed;
    lib.failed_count = meta.failed_count;
    lib.sources = meta.sources;
    Ok(lib)
}

/// What a background job sends back.
enum Done {
    Loaded(Result<Library, String>),
    Scanned(Result<Library, String>),
}

/// The app's library state.
#[derive(Default)]
pub struct State {
    /// The library, once read or scanned.
    pub lib: Option<Arc<Library>>,
    /// The start-up check ran.
    checked: bool,
    /// A job running: its progress (a scan's) and where its result comes.
    progress: Option<Arc<Progress>>,
    rx: Option<mpsc::Receiver<Done>>,
    /// Options > Pattern Library... is open, and its folder fields.
    pub window: bool,
    songs_text: String,
    mods_text: String,
    /// Where each row last took a library pattern (an index into its device's table).
    pub pos: [Option<usize>; 4],
    /// This fork's: each row's last matching picks, avoided while others are near the tempo.
    pub recent: [Vec<usize>; 4],
    /// The start-up check runs (read the library; on the first start open the window and scan
    /// the folders already set): set by the app and the plugin's editor, not by tests.
    pub auto: bool,
}

impl State {
    pub fn busy(&self) -> bool {
        self.rx.is_some()
    }

    pub fn scanning(&self) -> bool {
        self.progress.is_some()
    }
}

/// What the right-click menu does with the library.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LibCmd {
    RandomPattern,
    /// A random pattern from songs near the current tempo; a 303's in the key the other 303
    /// plays ([`App::library_matching`]).
    MatchingPattern,
    /// Back (false) or on (true) from the row's last library pattern.
    StepPattern(bool),
    RandomSound,
    /// The sound that played the row's last library pattern in its song.
    PatternSound,
    /// Options > Pattern Library...
    Open,
}

impl App {
    /// The library folder, `None` without a settings file (a test's app).
    pub fn library_folder(&self) -> Option<PathBuf> {
        self.settings.file.as_deref().map(folder)
    }

    /// Reads the library now (on this thread) when there is one and none is held; used before
    /// the start-up check has read it (a test's app, or a menu used in the first frames).
    pub fn library_load_now(&mut self) {
        if self.lib.lib.is_some() || self.lib.busy() {
            return;
        }
        if let Some(dir) = self.library_folder()
            && stored_format(&dir) == Some(FORMAT)
        {
            match read(&dir) {
                Ok(l) => self.lib.lib = Some(Arc::new(l)),
                Err(e) => self.fail(format!("Pattern library: {e}")),
            }
        }
    }

    /// Opens Options > Pattern Library... with the settings' folders in its fields.
    pub fn open_library_window(&mut self) {
        let st = &mut self.lib;
        st.window = true;
        st.songs_text = self
            .settings
            .songs_dir
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        st.mods_text = self
            .settings
            .mods_dir
            .as_ref()
            .filter(|p| !crate::collection::is_mods_folder(Some(p)))
            .map(|p| p.display().to_string())
            .unwrap_or_default();
    }

    /// Starts a scan of `songs` and `mods` on its own thread (none while a job runs).
    pub fn start_library_scan(&mut self, songs: Option<PathBuf>, mods: Option<PathBuf>) {
        if self.lib.busy() || cfg!(target_arch = "wasm32") {
            return;
        }
        let progress = Arc::new(Progress::default());
        let (tx, rx) = mpsc::channel();
        let dir = self.library_folder();
        let p = progress.clone();
        std::thread::spawn(move || {
            let lib = scan(songs.as_deref(), mods.as_deref(), &p);
            let r = match dir {
                Some(d) => write(&d, &lib).map(|_| lib),
                None => Ok(lib),
            };
            let _ = tx.send(Done::Scanned(r));
        });
        self.lib.progress = Some(progress);
        self.lib.rx = Some(rx);
        self.status = Some("Pattern library: scanning the song and mod folders...".into());
    }

    /// Each frame: the start-up check (read the library, or on the first start open the window
    /// and scan the folders already set), and a job's result.
    pub(crate) fn library_tick(&mut self, ctx: &egui::Context) {
        if cfg!(target_arch = "wasm32") {
            return;
        }
        if self.lib.auto && !self.lib.checked {
            self.lib.checked = true;
            if let Some(dir) = self.library_folder() {
                let old = stored_format(&dir).is_some_and(|f| f != FORMAT);
                if old {
                    // an older library: scanned again from its folders (or the settings')
                    let meta_dirs = std::fs::read_to_string(dir.join(META))
                        .ok()
                        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok());
                    let get = |k: &str| {
                        meta_dirs
                            .as_ref()
                            .and_then(|v| v.get(k)?.as_str().map(PathBuf::from))
                    };
                    let songs = get("songs_dir").or_else(|| self.settings.songs_dir.clone());
                    let mods = get("mods_dir").or_else(|| {
                        self.settings
                            .mods_dir
                            .clone()
                            .filter(|p| !crate::collection::is_mods_folder(Some(p)))
                    });
                    self.start_library_scan(songs, mods);
                    self.status = Some(
                        "Pattern library: scanning again to add the keys and tempos...".into(),
                    );
                } else if dir.join(META).exists() {
                    let (tx, rx) = mpsc::channel();
                    std::thread::spawn(move || {
                        let _ = tx.send(Done::Loaded(read(&dir)));
                    });
                    self.lib.rx = Some(rx);
                } else if !self.settings.library_asked {
                    self.settings.set_library_asked(true);
                    let _ = self.settings.save();
                    self.open_library_window();
                    let songs = self.settings.songs_dir.clone();
                    let mods = self
                        .settings
                        .mods_dir
                        .clone()
                        .filter(|p| !crate::collection::is_mods_folder(Some(p)));
                    if songs.is_some() || mods.is_some() {
                        self.start_library_scan(songs, mods);
                    }
                }
            }
        }
        let got = self.lib.rx.as_ref().and_then(|rx| rx.try_recv().ok());
        match got {
            Some(Done::Loaded(r)) => {
                self.lib.rx = None;
                match r {
                    Ok(l) => self.lib.lib = Some(Arc::new(l)),
                    Err(e) => self.fail(format!("Pattern library: {e}")),
                }
            }
            Some(Done::Scanned(r)) => {
                self.lib.rx = None;
                self.lib.progress = None;
                match r {
                    Ok(l) => {
                        self.status = Some(format!("Pattern library: {}", l.summary()));
                        self.lib.pos = [None; 4];
                        self.lib.lib = Some(Arc::new(l));
                    }
                    Err(e) => self.fail(format!("Pattern library: {e}")),
                }
            }
            None => {
                if self.lib.busy() {
                    ctx.request_repaint_after(std::time::Duration::from_millis(200));
                }
            }
        }
    }

    /// Options > Pattern Library...: the folders, Scan, the progress and what the library holds.
    pub(crate) fn library_window_ui(&mut self, ctx: &egui::Context) {
        if !self.lib.window {
            return;
        }
        let mut open = true;
        let mut scan_now = false;
        let mut cancel = false;
        let st = &mut self.lib;
        egui::Window::new("Pattern Library")
            .id(egui::Id::unique("orb library window"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(520.0)
            .show(ctx, |ui| {
                ui.label(
                    "Reads every song (.rbs) in the songs folder and every mod's demo song \
                     (.rbm) in the mods folder, sub-folders included, and keeps each distinct \
                     303, 808 and 909 pattern and sound (knob settings) once. No samples are \
                     copied. Right-click a pattern grid to use them.",
                );
                ui.separator();
                egui::Grid::new("orb library folders").show(ui, |ui| {
                    ui.label("Songs folder:");
                    ui.add(egui::TextEdit::singleline(&mut st.songs_text).desired_width(380.0));
                    ui.end_row();
                    ui.label("Mods folder:");
                    ui.add(egui::TextEdit::singleline(&mut st.mods_text).desired_width(380.0));
                    ui.end_row();
                });
                ui.separator();
                if let Some(p) = &st.progress {
                    let (done, total) = (
                        p.done.load(Ordering::Relaxed),
                        p.total.load(Ordering::Relaxed),
                    );
                    ui.label(format!(
                        "Scanning: {} of {} files...",
                        group(done),
                        group(total)
                    ));
                    if total > 0 {
                        ui.add(egui::ProgressBar::new(done as f32 / total as f32));
                    }
                    if ui.button("Stop").clicked() {
                        cancel = true;
                    }
                } else {
                    let label = if st.lib.is_some() {
                        "Scan Again"
                    } else {
                        "Scan"
                    };
                    if ui.button(label).clicked() {
                        scan_now = true;
                    }
                }
                ui.separator();
                match &st.lib {
                    Some(l) => {
                        ui.label(format!("Scanned {}.", l.scanned));
                        ui.label(l.summary());
                        let keyed = l.sources.iter().filter(|s| s.key.is_some()).count();
                        ui.label(format!(
                            "Keys found for {} of {} songs (the rest have no 303 notes).",
                            group(keyed),
                            group(l.sources.len())
                        ));
                        if l.mods_without_demo > 0 {
                            ui.label(format!(
                                "{} mods have no demo song.",
                                group(l.mods_without_demo)
                            ));
                        }
                        if l.failed_count > 0 {
                            egui::CollapsingHeader::new(format!(
                                "{} files could not be read",
                                group(l.failed_count)
                            ))
                            .show(ui, |ui| {
                                egui::ScrollArea::vertical()
                                    .max_height(160.0)
                                    .show(ui, |ui| {
                                        for f in &l.failed {
                                            ui.label(f);
                                        }
                                    });
                            });
                        }
                    }
                    None if st.busy() && st.progress.is_none() => {
                        ui.label("Reading the library...");
                    }
                    None => {
                        ui.label("Not scanned yet.");
                    }
                }
            });
        if cancel && let Some(p) = &self.lib.progress {
            p.cancel.store(true, Ordering::Relaxed);
        }
        if scan_now {
            let pick = |t: &str| -> Result<Option<PathBuf>, String> {
                let t = t.trim().trim_matches('"');
                if t.is_empty() {
                    return Ok(None);
                }
                let p = PathBuf::from(t);
                if p.is_dir() {
                    Ok(Some(p))
                } else {
                    Err(format!("Pattern library: {t} is not a folder."))
                }
            };
            match (pick(&self.lib.songs_text), pick(&self.lib.mods_text)) {
                (Ok(None), Ok(None)) => self.fail("Pattern library: give a songs or mods folder."),
                (Ok(songs), Ok(mods)) => {
                    if songs.is_some() {
                        self.settings.set_songs_dir(songs.clone());
                    }
                    if mods.is_some() {
                        self.settings.set_mods_dir(mods.clone());
                    }
                    let _ = self.settings.save();
                    self.start_library_scan(songs, mods);
                }
                (Err(e), _) | (_, Err(e)) => self.fail(e),
            }
        }
        if !open {
            self.lib.window = false;
        }
    }

    /// Sets the knobs of row `r`'s device from `patch` (a sound of the row's device).
    pub fn apply_patch(&mut self, r: usize, patch: &[u8]) {
        let dev = engine_device(r);
        let mut ids: Vec<(String, u8)> = crate::link::controls()
            .into_iter()
            .filter(|(_, (d, c))| *d == dev && *c >= 2 && (*c as usize) < patch.len())
            .map(|(id, (_, c))| (id, c))
            .collect();
        ids.sort();
        for (id, c) in ids {
            self.panel.set_value(&id, i32::from(patch[c as usize]));
        }
        if let Some(link) = &mut self.link {
            link.forward(&mut self.panel);
        }
        self.doc.modified = true;
    }

    /// The 303 of row `r`'s Tune knob, as the engine's value.
    pub fn tune_of(&self, r: usize) -> u8 {
        let id = format!("tb303_{}.tune", r.min(1) + 1);
        crate::behavior::knob_send(self.panel.knob(&id)).clamp(0, 127) as u8
    }

    /// The key 303 row `r` plays (its pattern's key moved by its Tune); `None` for a drum row or
    /// a pattern of rests.
    pub fn heard_key(&self, r: usize) -> Option<crate::musickey::Key> {
        if r >= 2 {
            return None;
        }
        let link = self.link.as_ref()?;
        let b = link.pattern(r, self.panel.rows[r].pattern);
        crate::musickey::pattern_key(b)
            .map(|k| k.moved(crate::musickey::tune_semis(self.tune_of(r))))
    }

    /// Writes library pattern `i` (of row `r`'s device) into pattern `p` of row `r` through the
    /// generator's history (Previous/Next Generated go back to what was there).
    /// Writes library pattern `i` (of row `r`'s device) into pattern `p` of row `r` through the
    /// generator's path, a 303 line moved into the written key `to` first (this fork's:
    /// [`crate::musickey::shift_to`], through the 303 editor's transpose, so notes carry across
    /// octaves); the semitones it moved. The pick is remembered as the row's recent one.
    fn library_write_in(
        &mut self,
        lib: &Library,
        r: usize,
        p: u8,
        i: usize,
        to: Option<crate::musickey::Key>,
        what: &'static str,
    ) -> i32 {
        let (bytes, shift) = library_bytes(lib, r, i, to);
        self.lib.pos[r] = Some(i);
        let recent = &mut self.lib.recent[r];
        recent.push(i);
        if recent.len() > 12 {
            recent.remove(0);
        }
        self.gen_write(r, p, bytes, what);
        shift
    }

    /// [`Library::pick_near`] for row `r`, a 303 line never the very pattern the other 303 plays
    /// (Doug 2026-12-07: either 303's lines, "as long as its not the same exact pattern in the
    /// other 303"): the other 303's current library pick is avoided, and a pick that, moved into
    /// `to`, equals the other 303's pattern is drawn again (up to 8 times).
    fn pick_for_row(
        &mut self,
        lib: &Library,
        r: usize,
        tempo: Option<u32>,
        to: Option<crate::musickey::Key>,
    ) -> Option<usize> {
        let d = device_of_row(r);
        let mut avoid = self.lib.recent[r].clone();
        let other = (r < 2).then(|| 1 - r);
        if let Some(o) = other
            && let Some(i) = self.lib.pos[o]
        {
            avoid.push(i);
        }
        let theirs = other.and_then(|o| {
            let link = self.link.as_ref()?;
            Some(link.pattern(o, self.panel.rows[o].pattern).to_vec())
        });
        let mut last = None;
        for _ in 0..8 {
            let i = lib.pick_near(d, tempo, &avoid, &mut self.rng)?;
            last = Some(i);
            let same = theirs
                .as_ref()
                .is_some_and(|t| library_bytes(lib, r, i, to).0[1..] == t[1..]);
            if !same {
                return Some(i);
            }
            avoid.push(i);
        }
        last
    }

    /// A pattern for row `r` from songs near the current tempo; a 303's in the key the other 303
    /// plays (any key when it plays none). False when the library has none.
    pub fn library_matching(&mut self, r: usize, p: u8) -> bool {
        self.library_load_now();
        let Some(lib) = self.lib.lib.clone() else {
            self.open_library_window();
            return false;
        };
        let d = device_of_row(r);
        let tempo = Some(self.panel.transport.tempo.max(1) as u32);
        let want = if r < 2 { self.heard_key(1 - r) } else { None };
        let written = want.map(|k| k.moved(-crate::musickey::tune_semis(self.tune_of(r))));
        let name = crate::menu::ROW_NAMES[r.min(3)];
        let Some(i) = self.pick_for_row(&lib, r, tempo, written) else {
            self.status = Some(format!("{name}: no library pattern"));
            return false;
        };
        let shift = self.library_write_in(&lib, r, p, i, written, "Library Pattern");
        let from = lib.pattern_source_name(d, i).unwrap_or_default();
        let bpm = lib.pattern_tempo(d, i).map_or(String::new(), |t| {
            format!(" at {:.0} BPM", f64::from(t) / 1000.0)
        });
        let moved = if shift != 0 {
            format!(", moved {shift:+} semitones")
        } else {
            String::new()
        };
        let key = self
            .heard_key(r)
            .map_or(String::new(), |k| format!(", {}", k.name()));
        self.status = Some(format!(
            "{name}: library pattern from {from}{bpm}{moved}{key}"
        ));
        true
    }

    /// Generate > Library: All Four Rows: every row's selected pattern from the library, from
    /// songs near the current tempo, both 303s in one key as heard (a key picked at random from
    /// what 303-1 can play at this tempo). Undo puts back the last row's pattern.
    pub fn library_rows(&mut self) {
        if self.pattern_target().is_none() {
            return;
        }
        self.library_load_now();
        let Some(lib) = self.lib.lib.clone() else {
            self.open_library_window();
            return;
        };
        let tempo = Some(self.panel.transport.tempo.max(1) as u32);
        let tunes = [
            crate::musickey::tune_semis(self.tune_of(0)),
            crate::musickey::tune_semis(self.tune_of(1)),
        ];
        // 303-1 first, in any key; its key as heard is the song's
        let mut heard = None;
        let mut picks: [Option<usize>; 4] = [None; 4];
        // 303-1 first (written, so 303-2's pick can be kept off its exact pattern), then the rest
        for r in 0..4 {
            let to = if r == 1 {
                // 303-2's line moved into the key 303-1 plays (this fork's)
                heard.map(|k: crate::musickey::Key| k.moved(-tunes[1]))
            } else {
                None
            };
            picks[r] = self.pick_for_row(&lib, r, tempo, to);
            if let Some(i) = picks[r] {
                if r == 0 {
                    heard = lib.pattern_key(i).map(|k| k.moved(tunes[0]));
                }
                let p = self.panel.rows[r].pattern;
                self.library_write_in(&lib, r, p, i, to, "Library: All Four Rows");
            }
        }
        let bpm = self.panel.transport.tempo as f64 / 1000.0;
        let key = heard.map_or("no key".to_string(), |k| k.name());
        self.status = Some(format!(
            "Library: all four rows from songs near {bpm:.0} BPM, in {key}"
        ));
    }

    /// The right-click menu's library command `c` on pattern `p` of row `r`.
    pub fn library_cmd(&mut self, r: usize, p: u8, c: LibCmd) {
        if c == LibCmd::Open {
            self.open_library_window();
            return;
        }
        self.library_load_now();
        let Some(lib) = self.lib.lib.clone() else {
            self.open_library_window();
            return;
        };
        let d = device_of_row(r);
        let name = crate::menu::ROW_NAMES[r.min(3)];
        match c {
            LibCmd::RandomPattern | LibCmd::StepPattern(_) => {
                let n = lib.patterns[d].count();
                if n == 0 {
                    self.status = Some(format!(
                        "{name}: the library has no {} patterns",
                        DEVICES[d]
                    ));
                    return;
                }
                let i = match (c, self.lib.pos[r]) {
                    (LibCmd::StepPattern(true), Some(i)) => (i + 1) % n,
                    (LibCmd::StepPattern(false), Some(i)) => (i + n - 1) % n,
                    (LibCmd::StepPattern(_), None) => 0,
                    _ => self.rng.below(n),
                };
                self.lib.pos[r] = Some(i);
                self.write_pattern(r, p, lib.patterns[d].get(i), "Library Pattern");
                let from = lib.pattern_source_name(d, i).unwrap_or_default();
                self.status = Some(format!(
                    "{name}: library pattern {} of {} (from {from})",
                    group(i + 1),
                    group(n)
                ));
            }
            LibCmd::MatchingPattern => {
                self.library_matching(r, p);
            }
            LibCmd::RandomSound | LibCmd::PatternSound => {
                let n = lib.patches[d].count();
                let i = if c == LibCmd::PatternSound {
                    self.lib.pos[r].and_then(|i| lib.patch_of_pattern(d, i))
                } else if n > 0 {
                    Some(self.rng.below(n))
                } else {
                    None
                };
                let Some(i) = i else {
                    self.status = Some(format!("{name}: no library sound to set"));
                    return;
                };
                self.apply_patch(r, lib.patches[d].get(i));
                self.status = Some(format!(
                    "{name}: library sound {} of {}",
                    group(i + 1),
                    group(n)
                ));
            }
            LibCmd::Open => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn group_puts_thousands_separators() {
        assert_eq!(group(0), "0");
        assert_eq!(group(999), "999");
        assert_eq!(group(1000), "1,000");
        assert_eq!(group(1234567), "1,234,567");
    }

    #[test]
    fn a_library_writes_and_reads_back() {
        let dir = tempfile::tempdir().unwrap();
        let mut b = Builder::new();
        b.add(0, vec![7; 98], 0);
        b.add(0, vec![7; 98], 5);
        b.add(1, vec![1; 194], 2);
        b.add(5, vec![3; 33], 3);
        b.fail("x.rbs: bad".into());
        b.lib.scanned = "2026-12-02 17:00 UTC".into();
        write(dir.path(), &b.lib).unwrap();
        let back = read(dir.path()).unwrap();
        assert_eq!(back, b.lib);
        assert_eq!(back.patterns[0].count(), 1);
        assert_eq!(back.patterns[0].uses[0], 2);
        assert_eq!(back.patterns[0].sources[0], vec![0, 5]);
        assert_eq!(back.patterns[0].first_source(0), Some((0, 0)));
        // a data file that does not match is refused
        std::fs::write(dir.path().join(DATA), [0u8; 3]).unwrap();
        assert!(read(dir.path()).is_err());
    }

    #[test]
    fn find_files_takes_songs_and_mods_in_sub_folders_once() {
        let dir = tempfile::tempdir().unwrap();
        let sub = dir.path().join("a").join("b");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(dir.path().join("one.RBS"), b"x").unwrap();
        std::fs::write(sub.join("two.rbs"), b"x").unwrap();
        std::fs::write(sub.join("kit.rbm"), b"x").unwrap();
        std::fs::write(sub.join("note.txt"), b"x").unwrap();
        std::fs::create_dir_all(dir.path().join(".hidden")).unwrap();
        std::fs::write(dir.path().join(".hidden").join("three.rbs"), b"x").unwrap();
        let files = find_files(&[dir.path(), &sub]);
        let names: Vec<(String, bool)> = files
            .iter()
            .map(|(p, m)| (p.file_name().unwrap().to_string_lossy().into_owned(), *m))
            .collect();
        assert_eq!(names.len(), 3);
        assert!(names.contains(&("one.RBS".into(), false)));
        assert!(names.contains(&("two.rbs".into(), false)));
        assert!(names.contains(&("kit.rbm".into(), true)));
    }

    /// A real scan: `ORB_LIB_SONGS`, `ORB_LIB_MODS` (folders), `ORB_LIB_OUT` (where to write).
    /// `cargo test -p orb-ui --release --lib library::tests::real_scan -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn real_scan() {
        let var = |k: &str| std::env::var_os(k).map(PathBuf::from);
        let t = std::time::Instant::now();
        let lib = scan(
            var("ORB_LIB_SONGS").as_deref(),
            var("ORB_LIB_MODS").as_deref(),
            &Progress::default(),
        );
        println!("scan {:.1} s: {}", t.elapsed().as_secs_f64(), lib.summary());
        println!(
            "sounds 303 {} 808 {} 909 {}; mods without demo {}; failed {}",
            lib.patches[0].count(),
            lib.patches[1].count(),
            lib.patches[2].count(),
            lib.mods_without_demo,
            lib.failed_count
        );
        for f in lib.failed.iter().take(10) {
            println!("  failed: {f}");
        }
        if let Some(out) = var("ORB_LIB_OUT") {
            let t = std::time::Instant::now();
            write(&out, &lib).unwrap();
            let w = t.elapsed().as_secs_f64();
            let t = std::time::Instant::now();
            let back = read(&out).unwrap();
            println!("write {w:.2} s, read {:.2} s", t.elapsed().as_secs_f64());
            assert_eq!(back, lib);
        }
    }

    #[test]
    fn a_bad_file_is_counted_and_listed() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("bad.rbs"), b"not a song").unwrap();
        std::fs::write(dir.path().join("bad.rbm"), b"not a mod").unwrap();
        let lib = scan(Some(dir.path()), None, &Progress::default());
        assert_eq!(lib.failed_count, 2);
        assert_eq!(lib.songs + lib.demos, 0);
    }
}
