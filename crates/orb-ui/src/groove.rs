//! Grooves (this fork's addition): one keystroke keeps what is playing, the selected pattern
//! of all four rows and the whole sound (every knob, fader and switch of the devices, the mixer
//! and the effects, the PCF's and the compressor's place, the tempo), as a small file in the
//! settings folder's `grooves` folder. The Grooves menu lists them, newest first; choosing one
//! writes its four patterns into the rows' selected patterns and sets the sound.
//!
//! Save Groove is Ctrl/Cmd+Shift+S (the app; a plugin's editor takes no keys) and the Grooves
//! menu's first item. A groove's file is JSON: the name, the time, the tempo, the four patterns'
//! bytes (`docs/RBS42.txt`) and the controls by layout id with their engine values.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::app::App;

/// The file name's suffix.
pub const EXT: &str = "orbgroove.json";
/// The grooves the Grooves menu lists.
pub const LISTED: usize = 30;

/// A groove.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Groove {
    pub name: String,
    /// The tempo, BPM * 1000.
    pub tempo: i32,
    /// The four rows' patterns: 98 bytes for a 303, 194 for a drum machine.
    pub patterns: [Vec<u8>; 4],
    /// The controls (layout id, engine value).
    pub controls: Vec<(String, i32)>,
}

/// The grooves folder beside the settings file `settings_file`.
pub fn folder(settings_file: &Path) -> PathBuf {
    settings_file
        .parent()
        .map_or_else(|| PathBuf::from("grooves"), |d| d.join("grooves"))
}

/// The grooves in `dir`, newest first (by file name, which starts with the time), at most
/// [`LISTED`]; files that do not read are left out.
pub fn list(dir: &Path) -> Vec<(PathBuf, String)> {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = rd
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.to_string_lossy().ends_with(EXT))
        .collect();
    files.sort();
    files.reverse();
    files
        .into_iter()
        .filter_map(|p| read(&p).ok().map(|g| (p, g.name)))
        .take(LISTED)
        .collect()
}

pub fn read(path: &Path) -> Result<Groove, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let g: Groove = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    let sizes = [98, 98, 194, 194];
    if g.patterns.iter().zip(sizes).any(|(p, n)| p.len() != n) {
        return Err(format!("{}: not a groove of four patterns", path.display()));
    }
    Ok(g)
}

pub fn write(dir: &Path, stamp: &str, g: &Groove) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let path = dir.join(format!("{stamp}.{EXT}"));
    let text = serde_json::to_string_pretty(g).map_err(|e| e.to_string())?;
    std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path)
}

/// Deletes the groove file `path`, and only a groove file (its name ends with [`EXT`]).
pub fn delete(path: &Path) -> Result<(), String> {
    if !path.to_string_lossy().ends_with(EXT) || !path.is_file() {
        return Err(format!("{}: not a groove file", path.display()));
    }
    std::fs::remove_file(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// Opens `dir` in the system's file manager (Explorer, Finder, xdg-open), making it first.
#[cfg(not(target_arch = "wasm32"))]
pub fn show_folder(dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let program = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    std::process::Command::new(program)
        .arg(dir)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("{program}: {e}"))
}

/// The time now, UTC, as `YYYY-MM-DD_HHMMSS` (the file name) and `YYYY-MM-DD HH:MM UTC`.
pub(crate) fn stamp_now() -> (String, String) {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs()) as i64;
    let (days, secs) = (now.div_euclid(86_400), now.rem_euclid(86_400));
    // the civil date of `days` since 1970-01-01 (Howard Hinnant's algorithm)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    let (h, mi, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    (
        format!("{y:04}-{m:02}-{d:02}_{h:02}{mi:02}{s:02}"),
        format!("{y:04}-{m:02}-{d:02} {h:02}:{mi:02} UTC"),
    )
}

impl App {
    /// The grooves folder, `None` without a settings file (a test's app).
    pub fn groove_folder(&self) -> Option<PathBuf> {
        self.settings.file.as_deref().map(folder)
    }

    /// What is playing now as a groove named `name`.
    pub fn groove_now(&mut self, name: String) -> Option<Groove> {
        self.pattern_target()?;
        let link = self.link.as_ref()?;
        let patterns =
            std::array::from_fn(|r| link.pattern(r, self.panel.rows[r].pattern).to_vec());
        Some(Groove {
            name,
            tempo: self.panel.transport.tempo,
            patterns,
            controls: self.panel.control_values(),
        })
    }

    /// Grooves > Save Groove (Ctrl/Cmd+Shift+S): the four rows' selected patterns and the sound
    /// to a new file in the grooves folder.
    pub fn save_groove(&mut self) {
        let Some(dir) = self.groove_folder() else {
            self.fail("Save Groove: there is no settings folder to keep grooves in.");
            return;
        };
        let (stamp, when) = stamp_now();
        let bpm = self.panel.transport.tempo as f64 / 1000.0;
        let name = format!("{when}  {bpm:.0} BPM");
        let Some(g) = self.groove_now(name.clone()) else {
            return;
        };
        match write(&dir, &stamp, &g) {
            Ok(_) => self.status = Some(format!("Groove saved: {name}")),
            Err(e) => self.fail(format!("Save Groove: {e}")),
        }
    }

    /// A groove into the song: its four patterns into the rows' selected patterns (Undo puts
    /// back the last row's), its sound and tempo set.
    pub fn apply_groove(&mut self, g: &Groove) {
        if self.pattern_target().is_none() {
            return;
        }
        for r in 0..4 {
            let p = self.panel.rows[r].pattern;
            self.write_pattern(r, p, &g.patterns[r], "Load Groove");
        }
        for (id, v) in &g.controls {
            self.panel.set_value(id, *v);
        }
        self.panel.set_tempo(g.tempo);
        if let Some(link) = &mut self.link {
            link.forward(&mut self.panel);
        }
        self.doc.modified = true;
        self.status = Some(format!("Groove loaded: {}", g.name));
    }

    /// Grooves > Delete > a groove, after its question: that one file away.
    pub fn delete_groove(&mut self, path: &Path, name: &str) {
        match delete(path) {
            Ok(()) => self.status = Some(format!("Groove deleted: {name}")),
            Err(e) => self.fail(format!("Delete Groove: {e}")),
        }
    }

    /// Grooves > Show Grooves Folder.
    pub fn show_groove_folder(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let Some(dir) = self.groove_folder() else {
                self.fail("Show Grooves Folder: there is no settings folder.");
                return;
            };
            if let Err(e) = show_folder(&dir) {
                self.fail(format!("Show Grooves Folder: {e}"));
            }
        }
    }

    /// Grooves > a groove's file.
    pub fn load_groove(&mut self, path: &Path) {
        match read(path) {
            Ok(g) => self.apply_groove(&g),
            Err(e) => self.fail(format!("Load Groove: {e}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_groove_writes_reads_and_lists_newest_first() {
        let dir = tempfile::tempdir().unwrap();
        let g = |name: &str| Groove {
            name: name.into(),
            tempo: 128_000,
            patterns: [vec![0; 98], vec![1; 98], vec![2; 194], vec![3; 194]],
            controls: vec![("tb303_1.cutoff".into(), 90)],
        };
        write(dir.path(), "2026-12-02_100000", &g("first")).unwrap();
        let p = write(dir.path(), "2026-12-02_110000", &g("second")).unwrap();
        assert_eq!(read(&p).unwrap(), g("second"));
        let names: Vec<String> = list(dir.path()).into_iter().map(|(_, n)| n).collect();
        assert_eq!(names, ["second", "first"]);
        // a wrong file is left out
        std::fs::write(dir.path().join(format!("x.{EXT}")), "nope").unwrap();
        assert_eq!(list(dir.path()).len(), 2);
    }

    #[test]
    fn delete_takes_only_a_groove_file() {
        let dir = tempfile::tempdir().unwrap();
        let g = Groove {
            name: "one".into(),
            tempo: 120_000,
            patterns: [vec![0; 98], vec![0; 98], vec![0; 194], vec![0; 194]],
            controls: vec![],
        };
        let p = write(dir.path(), "2026-12-07_100000", &g).unwrap();
        let other = dir.path().join("keep.txt");
        std::fs::write(&other, "x").unwrap();
        assert!(delete(&other).is_err());
        assert!(other.exists());
        assert!(delete(dir.path()).is_err(), "never a folder");
        delete(&p).unwrap();
        assert!(!p.exists());
        assert!(list(dir.path()).is_empty());
        assert!(delete(&p).is_err(), "gone already");
    }

    #[test]
    fn the_stamp_is_a_date_and_time() {
        let (stamp, when) = stamp_now();
        assert_eq!(stamp.len(), 17);
        assert_eq!(&stamp[4..5], "-");
        assert!(when.ends_with(" UTC"));
    }
}
