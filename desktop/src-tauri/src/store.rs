//! Settings, history and the user's callsign list, kept as plain files.

use dithappens_core::band::Band;
use dithappens_core::calls::{self, CallList};
use dithappens_core::course::LETTER_WPM;
use dithappens_core::ladder::Unit;
use dithappens_core::record::RunRecord;
use dithappens_core::training::TrainingSpec;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{ErrorKind, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

/// The sound output the user chose. The name is kept so that we can say what
/// is missing when it is not connected.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OutputChoice {
    pub id: String,
    pub name: String,
}

/// A speed to reach by a certain day.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Goal {
    pub wpm: f64,
    /// When it was set and when it is due, in milliseconds since 1970.
    pub set: u64,
    pub due: u64,
    /// Fastest clean copy when it was set, if there was one.
    #[serde(default)]
    pub from_wpm: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Whether the first-run questions have been answered.
    pub welcomed: bool,
    pub callsign: String,
    pub unit: Unit,
    pub start_wpm: f64,
    pub pitch: f64,
    pub vary_pitch: bool,
    /// From 0 to 100.
    pub volume: u8,
    pub output: Option<OutputChoice>,
    /// "", "light" or "dark".
    pub theme: String,
    /// "" or "large".
    pub text_size: String,
    /// "off", "reader" for a screen reader, or "voice" for the computer's voice.
    pub speech: String,
    pub hide_progress: bool,
    /// Send AR when a run finishes.
    pub end_signal: bool,
    /// Use the loaded list for normal runs.
    pub use_list: bool,
    pub list_name: Option<String>,
    pub training: TrainingSpec,
    /// Real radio sound.
    pub band: Band,
    /// Show the best run on the dial, to race against.
    pub race: bool,
    /// How fast the course sends letters.
    pub course_wpm: f64,
    pub goal: Option<Goal>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            welcomed: false,
            callsign: String::new(),
            unit: Unit::Wpm,
            start_wpm: 20.0,
            pitch: 660.0,
            vary_pitch: true,
            volume: 40,
            output: None,
            theme: String::new(),
            text_size: String::new(),
            speech: "off".into(),
            hide_progress: false,
            end_signal: true,
            use_list: false,
            list_name: None,
            training: TrainingSpec::default(),
            band: Band::default(),
            race: true,
            course_wpm: LETTER_WPM,
            goal: None,
        }
    }
}

impl Settings {
    /// Brings every value into range, so a hand-edited file cannot break a run.
    pub fn tidy(mut self) -> Self {
        self.callsign = self
            .callsign
            .trim()
            .to_uppercase()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '/')
            .take(12)
            .collect();
        if !self.start_wpm.is_finite() {
            self.start_wpm = 20.0;
        }
        self.start_wpm = self.start_wpm.clamp(8.0, 517.0);
        if !self.pitch.is_finite() {
            self.pitch = 660.0;
        }
        self.pitch = self.pitch.clamp(400.0, 1200.0);
        self.volume = self.volume.min(100);
        self.use_list &= self.list_name.is_some();
        self.training = self.training.tidy();
        self.band = self.band.tidy();
        if !self.course_wpm.is_finite() {
            self.course_wpm = LETTER_WPM;
        }
        self.course_wpm = self.course_wpm.clamp(12.0, 30.0);
        self.goal = self
            .goal
            .filter(|g| g.wpm.is_finite() && (8.0..=517.0).contains(&g.wpm) && g.due > g.set);
        self
    }
}

#[derive(Default)]
pub struct History {
    pub runs: Vec<RunRecord>,
    /// Lines that could not be read. They stay in the file.
    pub damaged: usize,
}

pub struct Store {
    folder: PathBuf,
}

impl Store {
    pub fn open(folder: PathBuf) -> Result<Self, String> {
        fs::create_dir_all(&folder).map_err(|e| describe("open", &folder, &e))?;
        Ok(Self { folder })
    }

    fn path(&self, name: &str) -> PathBuf {
        self.folder.join(name)
    }

    /// Saved settings, or the defaults. An unreadable file is kept aside.
    pub fn settings(&self) -> Settings {
        let path = self.path("settings.json");
        let Ok(text) = fs::read_to_string(&path) else {
            return Settings::default();
        };
        match serde_json::from_str::<Settings>(&text) {
            Ok(settings) => settings.tidy(),
            Err(_) => {
                // If this fails too, the defaults still let the app start.
                let _ = fs::copy(&path, self.path("settings.damaged.json"));
                Settings::default()
            }
        }
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<(), String> {
        let text = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
        replace(&self.path("settings.json"), &text)
    }

    /// Lines of the history file, each with its run if it can be read.
    fn history_lines(&self) -> Result<Vec<(String, Option<RunRecord>)>, String> {
        let path = self.path("history.jsonl");
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(describe("read", &path, &e)),
        };
        Ok(String::from_utf8_lossy(&bytes)
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| (line.to_string(), serde_json::from_str(line).ok()))
            .collect())
    }

    /// Every readable run, oldest first.
    pub fn history(&self) -> Result<History, String> {
        let mut history = History::default();
        for (_, run) in self.history_lines()? {
            match run {
                Some(run) => history.runs.push(run),
                None => history.damaged += 1,
            }
        }
        history.runs.sort_by_key(|r| r.id);
        Ok(history)
    }

    /// Adds one run to the end, leaving earlier ones untouched.
    pub fn add_run(&self, run: &RunRecord) -> Result<(), String> {
        let path = self.path("history.jsonl");
        let line = serde_json::to_string(run).map_err(|e| e.to_string())?;
        let write = || -> std::io::Result<()> {
            let mut file = fs::OpenOptions::new()
                .create(true)
                .read(true)
                .append(true)
                .open(&path)?;
            // If the last write was cut short, do not join this run to it.
            let mut start = "";
            if file.metadata()?.len() > 0 {
                let mut last = [0];
                file.seek(SeekFrom::End(-1))?;
                file.read_exact(&mut last)?;
                if last != *b"\n" {
                    start = "\n";
                }
            }
            file.write_all(format!("{start}{line}\n").as_bytes())?;
            file.sync_all()
        };
        write().map_err(|e| describe("save to", &path, &e))
    }

    /// Removes one run. The file as it was is kept as `history.bak`.
    pub fn delete_run(&self, id: u64) -> Result<(), String> {
        let path = self.path("history.jsonl");
        let lines = self.history_lines()?;
        let kept: String = lines
            .iter()
            .filter(|(_, run)| run.as_ref().map(|r| r.id) != Some(id))
            .map(|(line, _)| format!("{line}\n"))
            .collect();
        fs::copy(&path, self.path("history.bak")).map_err(|e| describe("back up", &path, &e))?;
        replace(&path, &kept)
    }

    pub fn list(&self) -> Vec<String> {
        // A list that cannot be read counts as empty, which the user is told.
        let text = fs::read_to_string(self.path("calls.txt")).unwrap_or_default();
        calls::parse_list(&text).calls
    }

    /// Keeps the callsigns in `text`, unless there are none.
    pub fn save_list(&self, text: &str) -> Result<CallList, String> {
        let list = calls::parse_list(text);
        if list.calls.is_empty() {
            return Err("No callsigns found in that file. It needs one callsign per line.".into());
        }
        replace(&self.path("calls.txt"), &(list.calls.join("\n") + "\n"))?;
        Ok(list)
    }
}

/// Writes a new copy, then swaps it in, so a crash cannot leave half a file.
fn replace(path: &Path, text: &str) -> Result<(), String> {
    let new = path.with_extension("new");
    let write = || -> std::io::Result<()> {
        let mut file = fs::File::create(&new)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        fs::rename(&new, path)
    };
    write().map_err(|e| describe("save to", path, &e))
}

/// Saves `text` in `folder` without overwriting anything. Returns the path.
pub fn export(folder: &Path, text: &str) -> Result<PathBuf, String> {
    for n in 1..1000 {
        let suffix = if n == 1 {
            String::new()
        } else {
            format!(" ({n})")
        };
        let path = folder.join(format!("Dit Happens history{suffix}.csv"));
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(mut file) => {
                file.write_all(text.as_bytes())
                    .map_err(|e| describe("save to", &path, &e))?;
                return Ok(path);
            }
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            Err(e) => return Err(describe("save to", &path, &e)),
        }
    }
    Err("There are already too many exports in that folder.".into())
}

fn describe(action: &str, path: &Path, error: &std::io::Error) -> String {
    format!("Couldn't {action} {}: {error}", path.display())
}

#[cfg(test)]
mod tests {
    use super::*;
    use dithappens_core::run::Kind;

    /// A folder that is removed when the test ends.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> (Self, Store) {
            let path =
                std::env::temp_dir().join(format!("dithappens-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            (Self(path.clone()), Store::open(path).unwrap())
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn run(id: u64) -> RunRecord {
        RunRecord {
            id,
            callsign: "G4ABC".into(),
            kind: Kind::Standard,
            unit: Unit::Wpm,
            list: None,
            lesson: None,
            real: false,
            complete: true,
            calls: Vec::new(),
        }
    }

    fn ids(store: &Store) -> Vec<u64> {
        store.history().unwrap().runs.iter().map(|r| r.id).collect()
    }

    #[test]
    fn runs_are_kept_and_can_be_deleted() {
        let (folder, store) = Scratch::new("runs");
        assert_eq!(ids(&store), [0; 0]);
        for id in [1, 2, 3] {
            store.add_run(&run(id)).unwrap();
        }
        store.delete_run(2).unwrap();
        assert_eq!(ids(&store), [1, 3]);
        let backup = fs::read_to_string(folder.0.join("history.bak")).unwrap();
        assert_eq!(backup.lines().count(), 3);
    }

    #[test]
    fn a_half_written_line_loses_nothing_else() {
        let (folder, store) = Scratch::new("cut");
        let file = folder.0.join("history.jsonl");
        store.add_run(&run(1)).unwrap();
        let cut = fs::read_to_string(&file).unwrap() + "{\"id\":2,\"kind\":\"sta";
        fs::write(&file, cut).unwrap();
        store.add_run(&run(3)).unwrap();
        assert_eq!(ids(&store), [1, 3]);
        assert_eq!(store.history().unwrap().damaged, 1);
        store.delete_run(1).unwrap();
        assert_eq!(store.history().unwrap().damaged, 1, "kept, not thrown away");
        assert_eq!(ids(&store), [3]);
    }

    #[test]
    fn settings_survive_and_bad_ones_are_set_aside() {
        let (folder, store) = Scratch::new("settings");
        assert_eq!(store.settings(), Settings::default());
        let mine = Settings {
            callsign: "G4ABC".into(),
            volume: 70,
            ..Default::default()
        };
        store.save_settings(&mine).unwrap();
        assert_eq!(store.settings(), mine);

        let file = folder.0.join("settings.json");
        fs::write(&file, "{\"volume\":9").unwrap();
        assert_eq!(store.settings(), Settings::default());
        assert!(folder.0.join("settings.damaged.json").exists());

        fs::write(&file, "{\"volume\":200,\"pitch\":5,\"added_later\":1}").unwrap();
        let read = store.settings();
        assert_eq!((read.volume, read.pitch), (100, 400.0));
        assert!(!read.band.on, "real radio sound starts switched off");

        let silly = "{\"course_wpm\":900,\"goal\":{\"wpm\":30,\"set\":9,\"due\":1}}";
        fs::write(&file, silly).unwrap();
        let read = store.settings();
        assert_eq!((read.course_wpm, read.goal), (30.0, None));
    }

    #[test]
    fn a_useless_list_does_not_replace_a_good_one() {
        let (_folder, store) = Scratch::new("list");
        assert_eq!(store.save_list("G4ABC\nhello\n").unwrap().skipped.len(), 1);
        assert!(store.save_list("nothing here").is_err());
        assert_eq!(store.list(), ["G4ABC"]);
    }

    #[test]
    fn exports_never_overwrite() {
        let (folder, _store) = Scratch::new("export");
        let first = export(&folder.0, "a").unwrap();
        let second = export(&folder.0, "b").unwrap();
        assert_ne!(first, second);
        assert_eq!(fs::read_to_string(first).unwrap(), "a");
    }
}
