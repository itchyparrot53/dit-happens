//! One practice run: what is sent, when answers count, and how speed changes.
//!
//! Times are seconds from any fixed moment and are always passed in.

use crate::compare;
use crate::ladder::{Ladder, Unit};
use crate::record::CallRecord;
use crate::rng::Rng;
use crate::scoring;
use serde::{Deserialize, Serialize};

/// How far the pitch may move from the chosen one, in Hz.
const PITCH_SPREAD: usize = 200;
/// Distance between stations calling at once, in Hz.
const STATION_GAP: f64 = 110.0;
/// The lowest pitch a station may have.
const LOWEST: f64 = 250.0;
/// How much later than the first another station may start, in seconds.
const LATEST: f64 = 0.8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// 50 calls. Counts towards the best score.
    Standard,
    Quick,
    /// 50 calls, five with a slash, no pausing. Counts towards the best score.
    Hst,
    Training,
    /// Calls or characters missed before.
    Review,
    /// One lesson of the course.
    Lesson,
    /// Five minutes made from what the user finds hard.
    Daily,
}

impl Kind {
    pub fn counts(self) -> bool {
        matches!(self, Self::Standard | Self::Hst)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SpeedMode {
    /// Up after a correct call, down after a miss.
    #[default]
    Adaptive,
    Fixed,
    /// Up after a correct call, unchanged after a miss.
    Rising,
}

pub struct RunSetup {
    pub kind: Kind,
    pub unit: Unit,
    pub speed_mode: SpeedMode,
    pub start_step: usize,
    pub pitch: f64,
    pub vary_pitch: bool,
    /// Send letters at least this fast, with longer gaps between them.
    pub letter_wpm: Option<f64>,
    /// In seconds, not counting pauses.
    pub time_limit: Option<f64>,
    /// How many stations call at once. Usually one.
    pub callers: usize,
    pub items: Vec<String>,
}

/// One station sending.
#[derive(Debug, Clone, PartialEq)]
pub struct Station {
    pub text: String,
    pub pitch: f64,
    /// Loudness, from 0 to 1.
    pub level: f64,
    /// Seconds before it starts.
    pub delay: f64,
}

/// Something to play.
#[derive(Debug, Clone, PartialEq)]
pub struct Sound {
    pub stations: Vec<Station>,
    pub wpm: f64,
    pub letter_wpm: Option<f64>,
}

impl Sound {
    /// A single station.
    pub fn one(text: String, wpm: f64, letter_wpm: Option<f64>, pitch: f64) -> Self {
        let station = Station {
            text,
            pitch,
            level: 1.0,
            delay: 0.0,
        };
        Self {
            stations: vec![station],
            wpm,
            letter_wpm,
        }
    }
}

/// Gives each of `texts` its own pitch and loudness around `middle`.
pub fn pile_up(rng: &mut Rng, texts: &[String], middle: f64) -> Vec<Station> {
    let width = STATION_GAP * texts.len().saturating_sub(1) as f64;
    let lowest = (middle - width / 2.0).max(LOWEST);
    let mut places: Vec<f64> = (0..texts.len())
        .map(|i| lowest + STATION_GAP * i as f64 + rng.within(-25.0, 25.0))
        .collect();
    rng.shuffle(&mut places);
    let mut stations: Vec<Station> = texts
        .iter()
        .zip(places)
        .map(|(text, pitch)| Station {
            text: text.clone(),
            pitch: pitch.round(),
            level: rng.within(0.5, 1.0),
            delay: 0.0,
        })
        .collect();
    stagger(rng, &mut stations);
    stations
}

/// Nobody starts at quite the same moment.
fn stagger(rng: &mut Rng, stations: &mut [Station]) {
    for s in stations.iter_mut() {
        s.delay = rng.within(0.0, LATEST);
    }
    let first = stations.iter().map(|s| s.delay).fold(LATEST, f64::min);
    for s in stations {
        s.delay -= first;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    /// Waiting for [`Run::next`].
    Between,
    Sending,
    Answering,
    Paused,
    Finished,
}

#[derive(Clone, Copy)]
enum State {
    Between,
    Sending,
    Answering { since: f64 },
    Paused(OnResume),
    Finished,
}

#[derive(Clone, Copy)]
enum OnResume {
    Next,
    Resend {
        half_points: bool,
    },
    /// Heard as often as allowed, so only the clock restarts.
    Answer {
        used: f64,
    },
}

/// What to do after a pause.
#[derive(Debug, PartialEq)]
pub enum Resumed {
    Play(Sound),
    Answer,
    /// The pause came between calls.
    Next,
}

pub struct Run {
    setup: RunSetup,
    ladder: Ladder,
    rng: Rng,
    state: State,
    step: usize,
    /// Stations still calling. The first matches the current item.
    pile: Vec<Station>,
    replayed: bool,
    results: Vec<CallRecord>,
    /// Running time before the last pause, and when it last restarted.
    active: f64,
    running_since: Option<f64>,
}

impl Run {
    /// Returns nothing when there is nothing to send.
    pub fn new(setup: RunSetup, seed: u64) -> Option<Self> {
        if setup.items.is_empty() {
            return None;
        }
        let ladder = Ladder::new(setup.unit);
        Some(Self {
            step: setup.start_step.min(ladder.last_step()),
            pile: Vec::new(),
            ladder,
            rng: Rng::new(seed),
            state: State::Between,
            replayed: false,
            results: Vec::new(),
            active: 0.0,
            running_since: None,
            setup,
        })
    }

    pub fn phase(&self) -> Phase {
        match self.state {
            State::Between => Phase::Between,
            State::Sending => Phase::Sending,
            State::Answering { .. } => Phase::Answering,
            State::Paused(_) => Phase::Paused,
            State::Finished => Phase::Finished,
        }
    }

    pub fn kind(&self) -> Kind {
        self.setup.kind
    }
    pub fn unit(&self) -> Unit {
        self.setup.unit
    }
    pub fn planned(&self) -> usize {
        self.setup.items.len()
    }
    pub fn results(&self) -> &[CallRecord] {
        &self.results
    }
    pub fn into_results(self) -> Vec<CallRecord> {
        self.results
    }
    pub fn score(&self) -> u32 {
        self.results.iter().map(|c| c.points).sum()
    }
    pub fn step(&self) -> usize {
        self.step
    }
    pub fn speed(&self) -> u32 {
        self.ladder.speeds[self.step]
    }
    pub fn replayed(&self) -> bool {
        self.replayed
    }
    /// Share of characters copied so far, from 0 to 1.
    pub fn accuracy(&self) -> f64 {
        crate::record::accuracy(&self.results)
    }
    /// How many stations are calling.
    pub fn stations(&self) -> usize {
        self.pile.len()
    }

    /// The text being sent or answered. With several stations calling, the
    /// first of them.
    pub fn current(&self) -> Option<&str> {
        self.setup.items.get(self.results.len()).map(String::as_str)
    }

    /// Seconds left, when there is a limit.
    pub fn time_left(&self, now: f64) -> Option<f64> {
        let used = self.active + self.running_since.map_or(0.0, |s| now - s);
        self.setup.time_limit.map(|limit| (limit - used).max(0.0))
    }

    fn sound(&self) -> Sound {
        Sound {
            stations: self.pile.clone(),
            wpm: self.ladder.wpm(self.step),
            letter_wpm: self.setup.letter_wpm,
        }
    }

    /// Who calls next: those still waiting, or new stations.
    fn gather(&mut self) {
        if !self.pile.is_empty() {
            return stagger(&mut self.rng, &mut self.pile);
        }
        let from = self.results.len();
        let to = (from + self.setup.callers.max(1)).min(self.planned());
        let texts = &self.setup.items[from..to];
        if let [text] = texts {
            let mut pitch = self.setup.pitch;
            if self.setup.vary_pitch && from > 0 {
                let shift = self.rng.between(0, 2 * PITCH_SPREAD) as f64 - PITCH_SPREAD as f64;
                pitch += shift;
            }
            self.pile = Sound::one(text.clone(), 0.0, None, pitch).stations;
        } else {
            self.pile = pile_up(&mut self.rng, texts, self.setup.pitch);
        }
    }

    /// Moves the station whose call is closest to `typed` to the front, so
    /// that any of those calling can be answered.
    fn pick_out(&mut self, typed: &str) {
        let wrong = |s: &Station| {
            let marks = compare::align(&s.text, typed);
            marks.iter().filter(|m| m.sent != m.typed).count()
        };
        // Without an answer, the first counts as missed.
        if typed.is_empty() {
            return;
        }
        if let Some(i) = (0..self.pile.len()).min_by_key(|i| wrong(&self.pile[*i])) {
            self.pile.swap(0, i);
            let now = self.results.len();
            self.setup.items.swap(now, now + i);
        }
    }

    /// Starts the next call. Does nothing unless the run is between calls.
    pub fn next(&mut self, now: f64) -> Option<Sound> {
        if !matches!(self.state, State::Between) {
            return None;
        }
        self.running_since.get_or_insert(now);
        self.replayed = false;
        self.gather();
        self.state = State::Sending;
        Some(self.sound())
    }

    /// Call when the last of the Morse has been heard.
    pub fn sound_ended(&mut self, now: f64) {
        if matches!(self.state, State::Sending) {
            self.state = State::Answering { since: now };
        }
    }

    /// Scores an answer. Returns nothing, and changes nothing, unless the whole
    /// call has been heard and not yet answered.
    pub fn answer(&mut self, typed: &str, now: f64) -> Option<&CallRecord> {
        let State::Answering { since } = self.state else {
            return None;
        };
        let typed = tidy_answer(typed);
        self.pick_out(&typed);
        let Station {
            text: sent, pitch, ..
        } = self.pile.first()?.clone();
        self.pile.remove(0);
        let typed: String = typed
            .chars()
            .take(sent.len() + crate::calls::MAX_LEN)
            .collect();
        let seconds = (now - since).max(0.0);
        let wpm = self.ladder.wpm(self.step);
        let errors = scoring::position_errors(&sent, &typed);
        let max_points = scoring::max_points(wpm, sent.len());
        self.results.push(CallRecord {
            points: scoring::gained_points(max_points, sent.len(), errors, seconds, self.replayed),
            max_points,
            speed: self.speed(),
            pitch,
            ms: (seconds * 1000.0).round() as u32,
            replayed: self.replayed,
            errors,
            sent,
            typed,
        });
        self.step = match (errors == 0, self.setup.speed_mode) {
            (_, SpeedMode::Fixed) | (false, SpeedMode::Rising) => self.step,
            (true, _) => (self.step + 1).min(self.ladder.last_step()),
            (false, SpeedMode::Adaptive) => self.step.saturating_sub(1),
        };
        self.state = if self.results.len() == self.planned() || self.time_left(now) == Some(0.0) {
            State::Finished
        } else {
            State::Between
        };
        self.results.last()
    }

    /// Sends the call once more for half points. Allowed once per call, after
    /// it has finished sending.
    pub fn replay(&mut self) -> Option<Sound> {
        if self.replayed || !matches!(self.state, State::Answering { .. }) {
            return None;
        }
        self.replayed = true;
        self.state = State::Sending;
        Some(self.sound())
    }

    /// Pauses at the user's request. Returns false when that is not allowed.
    /// Hearing the call again afterwards costs the same as asking for a replay,
    /// so pausing is never a way to gain.
    pub fn pause(&mut self, now: f64) -> bool {
        if self.setup.kind == Kind::Hst {
            return false;
        }
        self.suspend(now, true)
    }

    /// Pauses because the sound failed. Costs the user nothing.
    pub fn interrupt(&mut self, now: f64) -> bool {
        self.suspend(now, false)
    }

    fn suspend(&mut self, now: f64, by_user: bool) -> bool {
        let then = match self.state {
            State::Between => OnResume::Next,
            State::Sending => OnResume::Resend {
                half_points: by_user,
            },
            State::Answering { .. } if by_user && !self.replayed => {
                OnResume::Resend { half_points: true }
            }
            State::Answering { since } => OnResume::Answer { used: now - since },
            State::Paused(_) | State::Finished => return false,
        };
        self.active += self.running_since.take().map_or(0.0, |s| now - s);
        self.state = State::Paused(then);
        true
    }

    pub fn resume(&mut self, now: f64) -> Option<Resumed> {
        let State::Paused(then) = self.state else {
            return None;
        };
        self.running_since = Some(now);
        Some(match then {
            OnResume::Next => {
                self.state = State::Between;
                Resumed::Next
            }
            OnResume::Resend { half_points } => {
                self.replayed |= half_points;
                self.state = State::Sending;
                Resumed::Play(self.sound())
            }
            OnResume::Answer { used } => {
                self.state = State::Answering { since: now - used };
                Resumed::Answer
            }
        })
    }

    /// Ends the run early. The call in progress is not counted.
    pub fn stop(&mut self) {
        self.state = State::Finished;
    }
}

/// Longer than any text the app sends.
const LONGEST_ANSWER: usize = 40;

/// Upper case without spaces. Some keyboards put "/" where others have "-", so
/// a dash counts as a slash. No text the app sends contains a dash.
fn tidy_answer(typed: &str) -> String {
    typed
        .chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_uppercase)
        .map(|c| if matches!(c, '-' | '\\') { '/' } else { c })
        .take(LONGEST_ANSWER)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup(kind: Kind, n: usize) -> RunSetup {
        RunSetup {
            kind,
            unit: Unit::Wpm,
            speed_mode: SpeedMode::Adaptive,
            start_step: Ladder::new(Unit::Wpm).nearest(45.0),
            pitch: 660.0,
            vary_pitch: true,
            letter_wpm: None,
            time_limit: None,
            callers: 1,
            items: (0..n)
                .map(|i| {
                    format!(
                        "G4A{}{}",
                        (b'A' + (i / 26) as u8) as char,
                        (b'A' + (i % 26) as u8) as char
                    )
                })
                .collect(),
        }
    }

    fn run(n: usize) -> Run {
        Run::new(setup(Kind::Standard, n), 1).unwrap()
    }

    /// Sends the next call, answers `seconds` after it ends.
    fn one(r: &mut Run, typed: &str, seconds: f64) -> CallRecord {
        r.next(0.0).expect("next call");
        r.sound_ended(10.0);
        r.answer(typed, 10.0 + seconds).expect("accepted").clone()
    }

    #[test]
    fn a_full_run_gives_the_expected_total() {
        let mut r = run(50);
        let mut expected = 0;
        let mut step = r.step();
        let ladder = Ladder::new(Unit::Wpm);
        for i in 0..50 {
            let sent = r.current().unwrap().to_string();
            let miss = i % 3 == 0;
            let typed = if miss {
                "G4".to_string() + &sent[3..]
            } else {
                sent.clone()
            };
            let got = one(&mut r, &typed, 1.0);
            let max = scoring::max_points(ladder.wpm(step), 5);
            expected +=
                scoring::gained_points(max, 5, if miss { got.errors } else { 0 }, 1.0, false);
            step = if miss { step - 1 } else { step + 1 };
        }
        assert_eq!(r.phase(), Phase::Finished);
        assert_eq!((r.score(), r.step()), (expected, step));
        assert!(r.next(0.0).is_none());
    }

    #[test]
    fn pressing_enter_again_cannot_answer_twice() {
        let mut r = run(5);
        let sent = r.current().unwrap().to_string();
        one(&mut r, &sent, 1.0);
        assert!(r.answer(&sent, 12.0).is_none());
        assert!(r.answer("", 12.1).is_none());
        assert_eq!(r.results().len(), 1);
    }

    #[test]
    fn an_answer_before_the_morse_ends_is_ignored() {
        let mut r = run(5);
        r.next(0.0);
        assert!(r.answer("G4AAA", 0.5).is_none());
        assert!(r.replay().is_none());
        r.sound_ended(1.0);
        assert_eq!(r.answer("G4AAA", 2.0).unwrap().ms, 1000);
    }

    #[test]
    fn an_empty_answer_is_a_miss() {
        let got = one(&mut run(2), "", 1.0);
        assert_eq!((got.errors, got.points), (5, 0));
    }

    #[test]
    fn replay_halves_points_once_and_restarts_the_clock() {
        let mut r = run(2);
        r.next(0.0);
        r.sound_ended(1.0);
        assert_eq!(r.replay().unwrap().stations[0].text, "G4AAA");
        r.sound_ended(20.0);
        assert!(r.replay().is_none(), "only one replay");
        let got = r.answer("G4AAA", 21.0).unwrap();
        assert_eq!(got.ms, 1000);
        assert_eq!(
            got.points,
            scoring::gained_points(got.max_points, 5, 0, 1.0, true)
        );
        r.next(22.0);
        assert!(!r.replayed(), "the penalty ends with the call");
    }

    #[test]
    fn pausing_resends_the_same_call_and_gains_nothing() {
        let mut r = run(5);
        one(&mut r, "G4AAA", 1.0);
        let first = r.next(20.0).unwrap();
        r.sound_ended(21.0);
        assert!(r.pause(22.0));
        assert!(!r.pause(22.0));
        assert_eq!(r.resume(100.0), Some(Resumed::Play(first)));
        assert!(r.replayed(), "a second hearing costs half");
        r.sound_ended(101.0);
        assert!(r.replay().is_none());
        // Heard twice already, so a second pause only stops the clock.
        assert!(r.pause(103.0));
        assert_eq!(r.resume(500.0), Some(Resumed::Answer));
        let got = r.answer("G4AAB", 501.0).unwrap();
        assert_eq!(
            (got.ms, got.replayed, got.sent.as_str()),
            (3000, true, "G4AAB")
        );
    }

    #[test]
    fn a_sound_failure_costs_nothing() {
        let mut r = run(2);
        let sound = r.next(0.0).unwrap();
        assert!(r.interrupt(0.5));
        assert_eq!(r.resume(9.0), Some(Resumed::Play(sound)));
        assert!(!r.replayed());
        r.sound_ended(10.0);
        assert!(r.interrupt(12.0));
        assert_eq!(r.resume(60.0), Some(Resumed::Answer));
        assert_eq!(r.answer("G4AAA", 61.0).unwrap().ms, 3000);
    }

    #[test]
    fn pausing_between_calls_moves_on() {
        let mut r = run(3);
        one(&mut r, "G4AAA", 1.0);
        assert!(r.pause(12.0));
        assert!(r.next(13.0).is_none());
        assert_eq!(r.resume(13.0), Some(Resumed::Next));
        assert_eq!(r.next(13.0).unwrap().stations[0].text, "G4AAB");
    }

    #[test]
    fn hst_runs_cannot_be_paused() {
        let mut r = Run::new(setup(Kind::Hst, 5), 1).unwrap();
        r.next(0.0);
        assert!(!r.pause(1.0));
        assert_eq!(r.phase(), Phase::Sending);
        assert!(r.interrupt(1.0));
    }

    #[test]
    fn pitch_starts_as_chosen_then_moves_up_to_200_hz() {
        let mut r = run(600);
        let mut pitches = Vec::new();
        for _ in 0..600 {
            r.next(0.0);
            r.sound_ended(1.0);
            pitches.push(r.answer("", 1.0).unwrap().pitch);
        }
        assert_eq!(pitches[0], 660.0);
        let low = pitches.iter().copied().fold(f64::MAX, f64::min);
        let high = pitches.iter().copied().fold(f64::MIN, f64::max);
        assert!((460.0..475.0).contains(&low) && high <= 860.0 && high > 845.0);
        let mut steady = setup(Kind::Standard, 3);
        steady.vary_pitch = false;
        let mut r = Run::new(steady, 1).unwrap();
        one(&mut r, "", 0.0);
        assert_eq!(one(&mut r, "", 0.0).pitch, 660.0);
    }

    #[test]
    fn speed_modes_and_the_ends_of_the_ladder() {
        let after = |mode, start: usize, right: bool| {
            let mut s = setup(Kind::Training, 3);
            s.speed_mode = mode;
            s.start_step = start;
            let mut r = Run::new(s, 1).unwrap();
            one(&mut r, if right { "G4AAA" } else { "" }, 1.0);
            r.step()
        };
        assert_eq!(after(SpeedMode::Adaptive, 10, true), 11);
        assert_eq!(after(SpeedMode::Adaptive, 10, false), 9);
        assert_eq!(after(SpeedMode::Fixed, 10, true), 10);
        assert_eq!(after(SpeedMode::Fixed, 10, false), 10);
        assert_eq!(after(SpeedMode::Rising, 10, true), 11);
        assert_eq!(after(SpeedMode::Rising, 10, false), 10);
        assert_eq!(after(SpeedMode::Adaptive, 0, false), 0);
        assert_eq!(after(SpeedMode::Adaptive, 999, true), 120);
    }

    #[test]
    fn the_timer_ignores_pauses() {
        let mut s = setup(Kind::Training, 50);
        s.time_limit = Some(60.0);
        let mut r = Run::new(s, 1).unwrap();
        r.next(0.0);
        r.sound_ended(1.0);
        r.pause(20.0);
        assert_eq!(r.time_left(500.0), Some(40.0));
        r.resume(500.0);
        r.sound_ended(501.0);
        assert_eq!(r.time_left(530.0), Some(10.0));
        r.answer("G4AAA", 545.0);
        assert_eq!(r.phase(), Phase::Finished);
        assert_eq!(r.results().len(), 1);
    }

    #[test]
    fn answers_are_tidied() {
        assert_eq!(tidy_answer(" g4abc-p "), "G4ABC/P");
        let long = "x".repeat(5000);
        assert_eq!(one(&mut run(1), &long, 1.0).typed.len(), 19);
        assert!(one(&mut run(1), "g4aaa", 1.0).errors == 0);
    }

    #[test]
    fn stopping_keeps_answered_calls_only() {
        let mut r = run(50);
        one(&mut r, "G4AAA", 1.0);
        r.next(20.0);
        r.stop();
        r.sound_ended(21.0);
        assert!(r.answer("G4AAB", 22.0).is_none());
        assert_eq!((r.phase(), r.results().len()), (Phase::Finished, 1));
        assert!(Run::new(setup(Kind::Quick, 0), 1).is_none());
    }

    fn pile(n: usize, callers: usize) -> Run {
        let mut s = setup(Kind::Standard, n);
        s.items = ["G4ABC", "DL5XYZ", "K1TT", "JA1QRM", "VK3FF"][..n]
            .iter()
            .map(|c| c.to_string())
            .collect();
        s.callers = callers;
        Run::new(s, 7).unwrap()
    }

    #[test]
    fn any_station_in_a_pile_up_can_be_answered() {
        let mut r = pile(5, 3);
        let texts = |s: &Sound| -> Vec<String> {
            let mut all: Vec<String> = s.stations.iter().map(|s| s.text.clone()).collect();
            all.sort();
            all
        };
        let first = r.next(0.0).unwrap();
        assert_eq!(texts(&first), ["DL5XYZ", "G4ABC", "K1TT"]);
        r.sound_ended(1.0);
        // The last of the three, with one letter wrong.
        let got = r.answer("k1tm", 2.0).unwrap();
        assert_eq!((got.sent.as_str(), got.errors), ("K1TT", 1));
        // The two still waiting call again, each at the pitch it had.
        let second = r.next(3.0).unwrap();
        assert_eq!(texts(&second), ["DL5XYZ", "G4ABC"]);
        for s in &second.stations {
            assert!(first
                .stations
                .iter()
                .any(|f| (f.pitch, &f.text) == (s.pitch, &s.text)));
        }
        r.sound_ended(4.0);
        assert_eq!(r.answer("DL5XYZ", 5.0).unwrap().errors, 0);
        assert_eq!(one(&mut r, "", 1.0).sent, "G4ABC");
        // Then the next ones arrive, as many as are left.
        assert_eq!(texts(&r.next(9.0).unwrap()), ["JA1QRM", "VK3FF"]);
        r.sound_ended(10.0);
        r.answer("VK3FF", 11.0).unwrap();
        assert_eq!(one(&mut r, "JA1QRM", 1.0).errors, 0);
        assert_eq!(r.phase(), Phase::Finished);
        let mut sent: Vec<_> = r.results().iter().map(|c| c.sent.clone()).collect();
        sent.sort();
        assert_eq!(sent, ["DL5XYZ", "G4ABC", "JA1QRM", "K1TT", "VK3FF"]);
    }

    #[test]
    fn a_pile_up_sounds_the_same_when_heard_again() {
        let mut r = pile(5, 5);
        let first = r.next(0.0).unwrap();
        r.sound_ended(1.0);
        assert_eq!(r.replay(), Some(first.clone()));
        r.interrupt(2.0);
        assert_eq!(r.resume(3.0), Some(Resumed::Play(first.clone())));
        let mut pitches: Vec<f64> = first.stations.iter().map(|s| s.pitch).collect();
        pitches.sort_by(f64::total_cmp);
        assert!(
            pitches.windows(2).all(|w| w[1] - w[0] >= 55.0),
            "{pitches:?}"
        );
        assert!(first.stations.iter().any(|s| s.delay == 0.0));
        assert!(first.stations.iter().all(|s| s.delay <= LATEST));
    }

    #[test]
    fn cpm_runs_score_at_the_same_speed_as_wpm() {
        let mut s = setup(Kind::Standard, 1);
        s.unit = Unit::Cpm;
        s.start_step = Ladder::new(Unit::Cpm).nearest(200.0);
        let got = one(&mut Run::new(s, 1).unwrap(), "G4AAA", 0.0);
        assert_eq!(got.speed, 1000);
        assert_eq!(got.max_points, scoring::max_points(200.0, 5));
    }
}
