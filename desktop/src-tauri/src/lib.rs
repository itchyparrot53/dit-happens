//! The desktop app: joins the training engine to the window, files and sound.

pub mod audio;
mod store;

use audio::{Event, Output, Player};
use dithappens_core::calls;
use dithappens_core::compare::{align, Mark};
use dithappens_core::insights::{self, MixUp};
use dithappens_core::keyer::{self, Speed};
use dithappens_core::ladder::{Ladder, Unit};
use dithappens_core::record::{self, CallRecord, RunRecord, Summary};
use dithappens_core::rng::Rng;
use dithappens_core::run::{Kind, Phase, Resumed, Run, RunSetup, Sound, SpeedMode};
use dithappens_core::training::{self, Source, TrainingSpec};
use serde::{Deserialize, Serialize};
use std::hash::{BuildHasher, RandomState};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use store::{Settings, Store};
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindowBuilder};

/// Set to "auto" for a silent run without a user, or "manual" to let a test
/// script see each call. For measuring and testing only.
const TEST: &str = "DITHAPPENS_TEST";
/// Folder to use instead of the usual one.
const DATA: &str = "DITHAPPENS_DATA";
/// File that receives timing marks.
const MARKS: &str = "DITHAPPENS_MARKS";
/// If this folder sits beside the program, everything is kept in it, so the app
/// can live on a USB stick.
const PORTABLE: &str = "DitHappensData";

const FULL_RUN: usize = 50;
const QUICK_RUN: usize = 10;
const DRILL: usize = 20;
/// Practice of missed calls starts this many steps slower.
const EASIER: usize = 3;

type Reply<T> = Result<T, String>;

struct Active {
    run: Run,
    id: u64,
    callsign: String,
    list: Option<String>,
}

struct Session {
    settings: Settings,
    active: Option<Active>,
    /// The sound that belongs to the run. Others, such as tests, are ignored.
    run_sound: u32,
    last_sound: u32,
    /// A finished run that could not be saved yet.
    unsaved: Option<RunRecord>,
}

struct App {
    session: Mutex<Session>,
    store: Store,
    player: Player,
    began: Instant,
    exports: PathBuf,
    test: Option<String>,
}

impl App {
    fn session(&self) -> MutexGuard<'_, Session> {
        self.session.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn now(&self) -> f64 {
        self.began.elapsed().as_secs_f64()
    }

    /// Plays a sound and returns its length in seconds and its id.
    fn play(&self, session: &mut Session, sound: &Sound) -> Reply<(f64, u32)> {
        let rate = self.connect(&session.settings)?;
        let speed = match sound.letter_wpm {
            Some(letters) => Speed::spaced(sound.wpm, letters),
            None => sound.wpm.into(),
        };
        let samples =
            keyer::render(&sound.text, speed, sound.pitch, rate).map_err(|e| e.to_string())?;
        let seconds = samples.len() as f64 / f64::from(rate);
        session.last_sound += 1;
        self.player.play(session.last_sound, samples)?;
        Ok((seconds, session.last_sound))
    }

    fn connect(&self, settings: &Settings) -> Reply<u32> {
        match (&settings.output, &self.test) {
            (Some(output), _) => self.player.connect(&output.id),
            (None, Some(_)) => self.player.connect(audio::SILENT),
            (None, None) => Err("Choose a sound output in Settings first.".into()),
        }
    }

    /// Plays a call that belongs to the run. If the sound fails, the run is
    /// paused at no cost to the user.
    fn play_for_run(&self, session: &mut Session, sound: &Sound) -> Reply<f64> {
        match self.play(session, sound) {
            Ok((seconds, id)) => {
                session.run_sound = id;
                Ok(seconds)
            }
            Err(e) => {
                if let Some(active) = &mut session.active {
                    active.run.interrupt(self.now());
                }
                Err(e)
            }
        }
    }

    fn set_volume(&self, settings: &Settings) {
        let muted = self.test.is_some();
        self.player
            .set_volume(if muted { 0 } else { settings.volume });
    }

    /// Closes the run and saves it, if anything was answered.
    fn finish(&self, session: &mut Session) -> Reply<Option<Finished>> {
        self.player.stop();
        let Some(active) = session.active.take() else {
            return Ok(None);
        };
        if active.run.results().is_empty() {
            return Ok(None);
        }
        let record = RunRecord {
            id: active.id,
            callsign: active.callsign,
            kind: active.run.kind(),
            unit: active.run.unit(),
            list: active.list,
            // A run ended by its timer went as far as was asked.
            complete: active.run.results().len() == active.run.planned()
                || active.run.time_left(self.now()) == Some(0.0),
            calls: active.run.into_results(),
        };
        // A history that cannot be read has no best score to compare with.
        let before = self.store.history().unwrap_or_default().runs;
        let previous_best = best(&before, &session.settings, record.list.as_deref());
        let save_error = self.store.add_run(&record).err();
        let detail = Detail::new(&record);
        session.unsaved = save_error.is_some().then_some(record);
        Ok(Some(Finished {
            run: detail,
            previous_best,
            save_error,
        }))
    }
}

/// Runs made under this callsign, or before one was set.
fn mine<'a>(runs: &'a [RunRecord], settings: &'a Settings) -> impl Iterator<Item = &'a RunRecord> {
    runs.iter()
        .filter(|r| r.callsign == settings.callsign || r.callsign.is_empty())
}

fn best(runs: &[RunRecord], settings: &Settings, list: Option<&str>) -> Option<u32> {
    let summaries: Vec<Summary> = mine(runs, settings).map(RunRecord::summary).collect();
    insights::best_score(&summaries, list)
}

fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

fn random_seed() -> u64 {
    RandomState::new().hash_one(unix_ms())
}

#[derive(Serialize)]
struct RunView {
    phase: Phase,
    kind: Kind,
    /// The call being sent or answered, counting from 1.
    number: usize,
    of: usize,
    speed: u32,
    step: usize,
    unit: Unit,
    score: u32,
    replayed: bool,
    can_pause: bool,
    time_left: Option<f64>,
    /// Length of the sound just started.
    sound_seconds: Option<f64>,
}

impl RunView {
    fn new(run: &Run, now: f64, sound_seconds: Option<f64>) -> Self {
        Self {
            phase: run.phase(),
            kind: run.kind(),
            number: (run.results().len() + 1).min(run.planned()),
            of: run.planned(),
            speed: run.speed(),
            step: run.step(),
            unit: run.unit(),
            score: run.score(),
            replayed: run.replayed(),
            can_pause: run.kind() != Kind::Hst,
            time_left: run.time_left(now),
            sound_seconds,
        }
    }
}

#[derive(Serialize)]
struct CallView {
    #[serde(flatten)]
    call: CallRecord,
    marks: Vec<Mark>,
}

impl From<&CallRecord> for CallView {
    fn from(call: &CallRecord) -> Self {
        Self {
            marks: align(&call.sent, &call.typed),
            call: call.clone(),
        }
    }
}

#[derive(Serialize)]
struct Detail {
    summary: Summary,
    unit: Unit,
    calls: Vec<CallView>,
}

impl Detail {
    fn new(run: &RunRecord) -> Self {
        Self {
            summary: run.summary(),
            unit: run.unit,
            calls: run.calls.iter().map(CallView::from).collect(),
        }
    }
}

#[derive(Serialize)]
struct Finished {
    run: Detail,
    previous_best: Option<u32>,
    save_error: Option<String>,
}

#[derive(Serialize)]
struct Answered {
    call: CallView,
    run: RunView,
    finished: Option<Finished>,
}

#[derive(Serialize)]
struct Boot {
    settings: Settings,
    wpm_steps: Vec<u32>,
    cpm_steps: Vec<u32>,
    characters: &'static str,
    version: &'static str,
    test: Option<String>,
}

#[derive(Serialize)]
struct Overview {
    /// Newest first, from every operator.
    runs: Vec<Summary>,
    best: Option<u32>,
    fastest_wpm: Option<f64>,
    /// The last run of callsigns by this operator.
    last: Option<Summary>,
    mix_ups: Vec<MixUp>,
    still_missed: usize,
    damaged: usize,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Request {
    Standard,
    Quick,
    Hst,
    Training,
    /// Calls missed in one run.
    Missed {
        run: u64,
    },
    /// Calls missed in any run and not copied since.
    StillMissed,
    /// Calls containing characters the user confuses.
    MixUp {
        sent: char,
        typed: char,
    },
}

/// What a request turns into.
struct Plan {
    kind: Kind,
    items: Vec<String>,
    start_wpm: f64,
    /// Steps below `start_wpm`.
    easier: usize,
    speed_mode: SpeedMode,
    letter_wpm: Option<f64>,
    minutes: u32,
    list: Option<String>,
}

impl App {
    fn plan(&self, request: &Request, settings: &Settings, rng: &mut Rng) -> Reply<Plan> {
        let list_name = settings.list_name.clone().filter(|_| settings.use_list);
        let mut plan = Plan {
            kind: Kind::Standard,
            items: Vec::new(),
            start_wpm: settings.start_wpm,
            easier: 0,
            speed_mode: SpeedMode::Adaptive,
            letter_wpm: None,
            minutes: 0,
            list: None,
        };
        match request {
            Request::Standard | Request::Quick | Request::Hst => {
                let (kind, count) = match request {
                    Request::Standard => (Kind::Standard, FULL_RUN),
                    Request::Quick => (Kind::Quick, QUICK_RUN),
                    _ => (Kind::Hst, FULL_RUN),
                };
                let hst = kind == Kind::Hst;
                plan.items = if list_name.is_some() {
                    calls::choose(rng, &self.list()?, count, hst.then_some(10))
                } else {
                    let slashed = if hst {
                        count / 10
                    } else {
                        calls::usual_slashed(rng, count)
                    };
                    calls::generate(rng, count, slashed)
                };
                plan.kind = kind;
                plan.list = list_name;
            }
            Request::Training => {
                let spec = &settings.training;
                plan.kind = Kind::Training;
                plan.items = self.training_items(spec, rng)?;
                plan.start_wpm = spec.start_wpm;
                plan.speed_mode = spec.speed_mode;
                plan.letter_wpm = letter_speed(spec);
                plan.minutes = spec.minutes;
                if spec.source == Source::List {
                    plan.list = settings.list_name.clone();
                }
            }
            Request::Missed { run } => {
                let runs = self.store.history()?.runs;
                let run = runs.iter().find(|r| r.id == *run);
                let run = run.ok_or("That run is no longer in your history.")?;
                let missed: Vec<&CallRecord> = run.calls.iter().filter(|c| c.errors > 0).collect();
                let mut speeds: Vec<u32> = missed.iter().map(|c| c.speed).collect();
                speeds.sort_unstable();
                if let Some(middle) = speeds.get(speeds.len() / 2) {
                    plan.start_wpm = run.unit.to_wpm(*middle);
                }
                plan.items = missed.into_iter().map(|c| c.sent.clone()).collect();
                plan.kind = Kind::Review;
                plan.easier = EASIER;
                if run.kind == Kind::Training {
                    plan.letter_wpm = letter_speed(&settings.training);
                }
            }
            Request::StillMissed => {
                let runs: Vec<RunRecord> = self.my_runs(settings)?;
                let missed = insights::still_missed(&runs, DRILL);
                let mut speeds: Vec<f64> = missed.iter().map(|m| m.wpm).collect();
                speeds.sort_by(f64::total_cmp);
                if let Some(middle) = speeds.get(speeds.len() / 2) {
                    plan.start_wpm = *middle;
                }
                plan.items = missed.into_iter().map(|m| m.text).collect();
                plan.kind = Kind::Review;
                plan.easier = EASIER;
            }
            Request::MixUp { sent, typed } => {
                let pair = [*sent, *typed];
                plan.items = calls::containing(rng, &pair, DRILL);
                if plan.items.len() < DRILL {
                    // Symbols such as "?" never appear in callsigns.
                    let spec = TrainingSpec {
                        characters: format!("{sent}{typed}ETN"),
                        ..Default::default()
                    };
                    plan.items = training::groups(rng, &spec.tidy(), DRILL);
                }
                plan.kind = Kind::Review;
                plan.easier = EASIER;
            }
        }
        if plan.items.is_empty() {
            return Err("There is nothing to practise here.".into());
        }
        Ok(plan)
    }

    fn training_items(&self, spec: &TrainingSpec, rng: &mut Rng) -> Reply<Vec<String>> {
        // With a time limit, prepare more than anyone can answer.
        let count = if spec.minutes > 0 {
            training::MAX_ITEMS
        } else {
            spec.count
        };
        let slashed = (count * spec.slashed_percent + 50) / 100;
        let items = match spec.source {
            Source::Callsigns => calls::generate(rng, count, slashed),
            Source::List => calls::choose(rng, &self.list()?, count, Some(spec.slashed_percent)),
            Source::Groups => training::groups(rng, spec, count),
            Source::Abbreviations => training::abbreviations(rng, count),
        };
        if items.is_empty() {
            return Err("Choose at least two characters to practise.".into());
        }
        Ok(items)
    }

    fn list(&self) -> Reply<Vec<String>> {
        let list = self.store.list();
        if list.is_empty() {
            return Err("Your callsign list is missing. Load it again in Settings.".into());
        }
        Ok(list)
    }

    fn my_runs(&self, settings: &Settings) -> Reply<Vec<RunRecord>> {
        let runs = self.store.history()?.runs;
        Ok(mine(&runs, settings).cloned().collect())
    }
}

fn letter_speed(spec: &TrainingSpec) -> Option<f64> {
    (spec.letter_wpm > 0.0).then_some(spec.letter_wpm)
}

// Commands the window can use. All run off the main thread, so that a slow disk
// or sound driver never freezes the window.

#[tauri::command(async)]
fn boot(app: State<'_, App>) -> Boot {
    Boot {
        settings: app.session().settings.clone(),
        wpm_steps: Ladder::new(Unit::Wpm).speeds,
        cpm_steps: Ladder::new(Unit::Cpm).speeds,
        characters: training::CHARACTERS,
        version: env!("CARGO_PKG_VERSION"),
        test: app.test.clone(),
    }
}

#[tauri::command(async)]
fn overview(app: State<'_, App>) -> Reply<Overview> {
    let settings = app.session().settings.clone();
    let history = app.store.history()?;
    let own: Vec<RunRecord> = mine(&history.runs, &settings).cloned().collect();
    let list = settings.list_name.as_deref().filter(|_| settings.use_list);
    let of_calls = |k: Kind| k.counts() || k == Kind::Quick;
    let summaries: Vec<Summary> = own
        .iter()
        .filter(|r| of_calls(r.kind))
        .map(RunRecord::summary)
        .collect();
    Ok(Overview {
        best: insights::best_score(&summaries, list),
        fastest_wpm: summaries
            .iter()
            .filter_map(|s| s.fastest_wpm)
            .max_by(f64::total_cmp),
        last: summaries.last().cloned(),
        mix_ups: insights::mix_ups(&own),
        still_missed: insights::still_missed(&own, DRILL).len(),
        runs: history.runs.iter().rev().map(RunRecord::summary).collect(),
        damaged: history.damaged,
    })
}

#[tauri::command(async)]
fn outputs(app: State<'_, App>) -> Reply<Vec<Output>> {
    if app.test.is_none() {
        return audio::outputs();
    }
    // Computers that run tests may have no sound system at all.
    let mut found = audio::outputs().unwrap_or_default();
    found.push(audio::silent_output(found.is_empty()));
    Ok(found)
}

#[tauri::command(async)]
fn save_settings(app: State<'_, App>, settings: Settings) -> Reply<Settings> {
    let settings = settings.tidy();
    let mut session = app.session();
    session.settings = settings.clone();
    app.set_volume(&settings);
    app.store.save_settings(&settings)?;
    Ok(settings)
}

/// Plays something outside a run, such as a test or a missed call.
#[tauri::command(async)]
fn play_sample(app: State<'_, App>, text: String, wpm: f64, pitch: Option<f64>) -> Reply<f64> {
    let mut session = app.session();
    if session.active.is_some() {
        return Err("A run is in progress.".into());
    }
    let sound = Sound {
        text,
        wpm,
        letter_wpm: None,
        pitch: pitch.unwrap_or(session.settings.pitch),
    };
    app.play(&mut session, &sound).map(|(seconds, _)| seconds)
}

#[tauri::command(async)]
fn start_run(app: State<'_, App>, request: Request) -> Reply<RunView> {
    let mut session = app.session();
    app.connect(&session.settings)?;
    let mut rng = Rng::new(random_seed());
    let plan = app.plan(&request, &session.settings, &mut rng)?;
    let ladder = Ladder::new(session.settings.unit);
    let setup = RunSetup {
        kind: plan.kind,
        unit: session.settings.unit,
        speed_mode: plan.speed_mode,
        start_step: ladder.nearest(plan.start_wpm).saturating_sub(plan.easier),
        pitch: session.settings.pitch,
        vary_pitch: session.settings.vary_pitch,
        letter_wpm: plan.letter_wpm,
        time_limit: (plan.minutes > 0).then(|| f64::from(plan.minutes) * 60.0),
        items: plan.items,
    };
    let run = Run::new(setup, random_seed()).ok_or("There is nothing to practise here.")?;
    let view = RunView::new(&run, app.now(), None);
    session.active = Some(Active {
        run,
        id: unix_ms(),
        callsign: session.settings.callsign.clone(),
        list: plan.list,
    });
    Ok(view)
}

#[tauri::command(async)]
fn next_call(app: State<'_, App>) -> Reply<Option<RunView>> {
    let mut session = app.session();
    let Some(active) = session.active.as_mut() else {
        return Ok(None);
    };
    let Some(sound) = active.run.next(app.now()) else {
        return Ok(None);
    };
    let seconds = app.play_for_run(&mut session, &sound)?;
    Ok(view(&app, &session, Some(seconds)))
}

fn view(app: &App, session: &Session, seconds: Option<f64>) -> Option<RunView> {
    let active = session.active.as_ref()?;
    Some(RunView::new(&active.run, app.now(), seconds))
}

/// Scores an answer. Returns nothing if the call has not finished sending, or
/// was already answered.
#[tauri::command(async)]
fn answer(app: State<'_, App>, typed: String) -> Reply<Option<Answered>> {
    let now = app.now();
    let mut session = app.session();
    let Some(active) = session.active.as_mut() else {
        return Ok(None);
    };
    let Some(call) = active.run.answer(&typed, now).map(CallView::from) else {
        return Ok(None);
    };
    let run = RunView::new(&active.run, now, None);
    let finished = if run.phase == Phase::Finished {
        app.finish(&mut session)?
    } else {
        None
    };
    Ok(Some(Answered {
        call,
        run,
        finished,
    }))
}

#[tauri::command(async)]
fn replay(app: State<'_, App>) -> Reply<Option<RunView>> {
    let mut session = app.session();
    let Some(sound) = session.active.as_mut().and_then(|a| a.run.replay()) else {
        return Ok(None);
    };
    let seconds = app.play_for_run(&mut session, &sound)?;
    Ok(view(&app, &session, Some(seconds)))
}

/// Pauses for the user, or because the sound never finished.
#[tauri::command(async)]
fn pause(app: State<'_, App>, sound_failed: bool) -> Option<RunView> {
    let now = app.now();
    let mut session = app.session();
    let run = &mut session.active.as_mut()?.run;
    let paused = if sound_failed {
        run.interrupt(now)
    } else {
        run.pause(now)
    };
    if !paused {
        return None;
    }
    app.player.stop();
    view(&app, &session, None)
}

/// Continues after a pause. If the pause came between calls, the window then
/// asks for the next one.
#[tauri::command(async)]
fn resume(app: State<'_, App>) -> Reply<Option<RunView>> {
    let mut session = app.session();
    let Some(active) = session.active.as_mut() else {
        return Ok(None);
    };
    let seconds = match active.run.resume(app.now()) {
        None => return Ok(None),
        Some(Resumed::Play(sound)) => Some(app.play_for_run(&mut session, &sound)?),
        Some(Resumed::Answer | Resumed::Next) => None,
    };
    Ok(view(&app, &session, seconds))
}

#[tauri::command(async)]
fn stop_run(app: State<'_, App>, save: bool) -> Reply<Option<Finished>> {
    let mut session = app.session();
    if !save {
        session.active = None;
        app.player.stop();
        return Ok(None);
    }
    if let Some(active) = session.active.as_mut() {
        active.run.stop();
    }
    app.finish(&mut session)
}

/// Tries again to save a run that could not be saved.
#[tauri::command(async)]
fn save_again(app: State<'_, App>) -> Reply<()> {
    let mut session = app.session();
    if let Some(run) = &session.unsaved {
        app.store.add_run(run)?;
        session.unsaved = None;
    }
    Ok(())
}

#[tauri::command(async)]
fn run_detail(app: State<'_, App>, id: u64) -> Reply<Detail> {
    let runs = app.store.history()?.runs;
    let run = runs.iter().find(|r| r.id == id);
    run.map(Detail::new)
        .ok_or_else(|| "That run is no longer in your history.".into())
}

#[tauri::command(async)]
fn delete_run(app: State<'_, App>, id: u64) -> Reply<()> {
    app.store.delete_run(id)
}

#[tauri::command(async)]
fn export_csv(app: State<'_, App>) -> Reply<String> {
    let runs = app.store.history()?.runs;
    if runs.is_empty() {
        return Err("There are no runs to export yet.".into());
    }
    let path = store::export(&app.exports, &record::to_csv(&runs))?;
    Ok(path.display().to_string())
}

#[derive(Serialize)]
struct Loaded {
    settings: Settings,
    calls: usize,
    skipped: usize,
    /// The first few skipped entries, with line numbers.
    examples: Vec<(usize, String)>,
}

#[tauri::command(async)]
fn load_list(app: State<'_, App>, name: String, text: String) -> Reply<Loaded> {
    let mut list = app.store.save_list(&text)?;
    let mut session = app.session();
    session.settings.list_name = Some(name.chars().take(80).collect());
    session.settings.use_list = true;
    app.store.save_settings(&session.settings)?;
    let skipped = list.skipped.len();
    list.skipped.truncate(5);
    Ok(Loaded {
        settings: session.settings.clone(),
        calls: list.calls.len(),
        skipped,
        examples: list.skipped,
    })
}

/// The call being sent, for test scripts only.
#[tauri::command(async)]
fn test_call(app: State<'_, App>) -> Option<String> {
    app.test.as_ref()?;
    let session = app.session();
    session.active.as_ref()?.run.current().map(str::to_string)
}

#[tauri::command(async)]
fn log_mark(name: String) -> Reply<()> {
    use std::io::Write;
    let Some(path) = std::env::var_os(MARKS) else {
        return Ok(());
    };
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    writeln!(file, "{} {name}", unix_ms()).map_err(|e| e.to_string())
}

/// Handles news from the sound thread.
fn on_sound(handle: &AppHandle, event: Event) {
    let Some(app) = handle.try_state::<App>() else {
        return;
    };
    // Sending to the window fails only while it is closing.
    match event {
        Event::Ended { id, at } => {
            let mut session = app.session();
            if session.run_sound != id {
                return;
            }
            let heard = at.saturating_duration_since(app.began).as_secs_f64();
            if let Some(active) = &mut session.active {
                active.run.sound_ended(heard);
                let ready = active.run.phase() == Phase::Answering;
                drop(session);
                if ready {
                    let _ = handle.emit("sent", ());
                }
            }
        }
        Event::Failed(why) => {
            let now = app.now();
            if let Some(active) = &mut app.session().active {
                active.run.interrupt(now);
            }
            let _ = handle.emit("sound-failed", why);
        }
    }
}

/// A folder chosen for this start: by a test, or beside the program.
fn own_folder() -> Option<PathBuf> {
    if let Some(folder) = std::env::var_os(DATA) {
        return Some(folder.into());
    }
    // An AppImage runs from a temporary place, and says where its file is.
    let program = match std::env::var_os("APPIMAGE") {
        Some(file) => file.into(),
        None => std::env::current_exe().ok()?,
    };
    let portable = program.with_file_name(PORTABLE);
    portable.is_dir().then_some(portable)
}

pub fn run() {
    tauri::Builder::default()
        .setup(|tauri_app| {
            let own = own_folder();
            let test = std::env::var(TEST).ok();
            let folder = match &own {
                Some(folder) => folder.clone(),
                None => tauri_app.path().app_data_dir()?,
            };
            let exports = match (&own, &test) {
                (Some(folder), Some(_)) => folder.clone(),
                // Linux may have no Downloads folder.
                _ => tauri_app
                    .path()
                    .download_dir()
                    .or_else(|_| tauri_app.path().home_dir())?,
            };
            let handle = tauri_app.handle().clone();
            let store = Store::open(folder)?;
            let app = App {
                session: Mutex::new(Session {
                    settings: store.settings(),
                    active: None,
                    run_sound: 0,
                    last_sound: 0,
                    unsaved: None,
                }),
                store,
                player: Player::new(move |event| on_sound(&handle, event)),
                began: Instant::now(),
                exports,
                test,
            };
            app.set_volume(&app.session().settings);
            tauri_app.manage(app);

            let config = tauri_app.config().app.windows[0].clone();
            let mut window = WebviewWindowBuilder::from_config(tauri_app.handle(), &config)?;
            if let Some(folder) = own {
                window = window.data_directory(folder.join("window"));
            }
            window.build()?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            boot,
            overview,
            outputs,
            save_settings,
            play_sample,
            start_run,
            next_call,
            answer,
            replay,
            pause,
            resume,
            stop_run,
            save_again,
            run_detail,
            delete_run,
            export_csv,
            load_list,
            test_call,
            log_mark
        ])
        .run(tauri::generate_context!())
        .expect("the window could not be opened");
}
