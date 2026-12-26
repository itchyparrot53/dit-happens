//! What is kept about a finished run.

use crate::compare::align;
use crate::ladder::Unit;
use crate::run::Kind;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CallRecord {
    pub sent: String,
    pub typed: String,
    /// Errors by position, as used for points.
    pub errors: usize,
    /// In the run's own unit.
    pub speed: u32,
    pub pitch: f64,
    pub max_points: u32,
    pub points: u32,
    /// Time from the end of the Morse to Enter.
    pub ms: u32,
    pub replayed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunRecord {
    /// Start time in milliseconds since 1970, which also names the run.
    pub id: u64,
    #[serde(default)]
    pub callsign: String,
    pub kind: Kind,
    pub unit: Unit,
    /// Name of the user's callsign list, if one was used.
    #[serde(default)]
    pub list: Option<String>,
    /// The lesson, for a run that is part of the course.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lesson: Option<String>,
    /// Whether it had static, fading or other real radio sound.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub real: bool,
    /// False when stopped early.
    pub complete: bool,
    pub calls: Vec<CallRecord>,
}

/// One line in a list of runs.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Summary {
    pub id: u64,
    pub callsign: String,
    pub kind: Kind,
    pub list: Option<String>,
    pub lesson: Option<String>,
    pub real: bool,
    /// Share of characters copied, from 0 to 1.
    pub accuracy: f64,
    pub complete: bool,
    /// Whether it can be a best score.
    pub counts: bool,
    pub calls: usize,
    pub correct: usize,
    pub score: u32,
    /// Fastest call copied correctly without hearing it twice, in WPM.
    pub fastest_wpm: Option<f64>,
    /// The middle speed of the run, in WPM.
    pub settled_wpm: f64,
}

/// Share of the characters sent that were copied, from 0 to 1. Extra characters
/// count against it.
pub fn accuracy(calls: &[CallRecord]) -> f64 {
    let sent: usize = calls.iter().map(|c| c.sent.len()).sum();
    let wrong: usize = calls
        .iter()
        .map(|c| {
            let marks = align(&c.sent, &c.typed);
            let wrong = marks.iter().filter(|m| m.sent != m.typed).count();
            wrong.min(c.sent.len())
        })
        .sum();
    if sent == 0 {
        0.0
    } else {
        (sent - wrong) as f64 / sent as f64
    }
}

impl RunRecord {
    /// Whether it can be a best score. Conditions on a real band differ each
    /// time, so scores made in them can't be compared.
    pub fn counts(&self) -> bool {
        self.complete && self.kind.counts() && !self.real
    }

    pub fn summary(&self) -> Summary {
        let wpm = |c: &CallRecord| self.unit.to_wpm(c.speed);
        let mut speeds: Vec<f64> = self.calls.iter().map(wpm).collect();
        speeds.sort_by(f64::total_cmp);
        Summary {
            id: self.id,
            callsign: self.callsign.clone(),
            kind: self.kind,
            list: self.list.clone(),
            lesson: self.lesson.clone(),
            real: self.real,
            accuracy: accuracy(&self.calls),
            complete: self.complete,
            counts: self.counts(),
            calls: self.calls.len(),
            correct: self.calls.iter().filter(|c| c.errors == 0).count(),
            score: self.calls.iter().map(|c| c.points).sum(),
            fastest_wpm: self
                .calls
                .iter()
                .filter(|c| c.errors == 0 && !c.replayed)
                .map(wpm)
                .max_by(f64::total_cmp),
            settled_wpm: speeds.get(speeds.len() / 2).copied().unwrap_or(0.0),
        }
    }
}

/// Spreadsheet text with one row per call. Times are UTC, as in a logbook.
pub fn to_csv<'a>(runs: impl IntoIterator<Item = &'a RunRecord>) -> String {
    let mut out = String::from(
        "started_utc,operator,run_type,list,finished,call_number,sent,typed,errors,speed_wpm,pitch_hz,max_points,points,answer_ms,heard_twice,lesson,real_radio\r\n",
    );
    for run in runs {
        let kind = format!("{:?}", run.kind).to_lowercase();
        let list = run.list.as_deref().unwrap_or_default();
        for (i, c) in run.calls.iter().enumerate() {
            let fields = [
                utc(run.id),
                cell(&run.callsign),
                kind.clone(),
                cell(list),
                run.complete.to_string(),
                (i + 1).to_string(),
                cell(&c.sent),
                cell(&c.typed),
                c.errors.to_string(),
                run.unit.to_wpm(c.speed).to_string(),
                c.pitch.to_string(),
                c.max_points.to_string(),
                c.points.to_string(),
                c.ms.to_string(),
                c.replayed.to_string(),
                cell(run.lesson.as_deref().unwrap_or_default()),
                run.real.to_string(),
            ];
            out += &fields.join(",");
            out += "\r\n";
        }
    }
    out
}

/// Quotes text, and stops a spreadsheet running it as a formula.
fn cell(text: &str) -> String {
    let guard = if text.starts_with(['=', '+', '-', '@']) {
        "'"
    } else {
        ""
    };
    format!("\"{guard}{}\"", text.replace('"', "\"\""))
}

/// "2026-12-26 14:05:09" from milliseconds since 1970.
fn utc(ms: u64) -> String {
    let seconds = ms / 1000;
    let (days, rest) = (seconds / 86_400, seconds % 86_400);
    // Counts from 1 March, so that a leap day comes last in its year.
    let z = days + 719_468;
    let era = z / 146_097;
    let day_of_era = z % 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 {
        shifted + 3
    } else {
        shifted - 9
    };
    let year = year_of_era + era * 400 + u64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02}",
        rest / 3600,
        rest / 60 % 60,
        rest % 60
    )
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn call(sent: &str, typed: &str, speed: u32) -> CallRecord {
        CallRecord {
            sent: sent.into(),
            typed: typed.into(),
            errors: crate::scoring::position_errors(sent, typed),
            speed,
            pitch: 660.0,
            max_points: 100,
            points: 50,
            ms: 1000,
            replayed: false,
        }
    }

    pub fn record(id: u64, kind: Kind, calls: Vec<CallRecord>) -> RunRecord {
        RunRecord {
            id,
            callsign: String::new(),
            kind,
            unit: Unit::Wpm,
            list: None,
            lesson: None,
            real: false,
            complete: true,
            calls,
        }
    }

    #[test]
    fn summary_ignores_misses_and_replays_for_fastest() {
        let mut replayed = call("G4C", "G4C", 60);
        replayed.replayed = true;
        let calls = vec![call("G4A", "G4A", 30), call("G4B", "G4X", 70), replayed];
        let s = record(1, Kind::Standard, calls).summary();
        assert_eq!((s.correct, s.score, s.fastest_wpm), (2, 150, Some(30.0)));
        assert_eq!(s.settled_wpm, 60.0);
        assert!(s.counts);
        assert!(!record(1, Kind::Quick, vec![]).summary().counts);
        let mut real = record(1, Kind::Standard, vec![]);
        real.real = true;
        assert!(
            !real.summary().counts,
            "conditions differ, so it can't count"
        );
    }

    #[test]
    fn accuracy_is_by_character() {
        assert_eq!(accuracy(&[]), 0.0);
        let half = [call("KM", "KM", 20), call("KM", "", 20)];
        assert_eq!(accuracy(&half), 0.5);
        // One left out is one wrong, however many moved along.
        assert_eq!(accuracy(&[call("KMRSUAPTLO", "KRSUAPTLO", 20)]), 0.9);
        assert_eq!(accuracy(&[call("K", "MMMMMM", 20)]), 0.0);
    }

    #[test]
    fn runs_saved_by_the_first_version_still_read() {
        let old = r#"{"id":5,"kind":"standard","unit":"wpm","complete":true,"calls":[]}"#;
        let run: RunRecord = serde_json::from_str(old).unwrap();
        assert!(run.counts() && run.lesson.is_none());
        // And a plain run is still written the way the first version reads it.
        let text = serde_json::to_string(&run).unwrap();
        assert!(!text.contains("lesson") && !text.contains("real"), "{text}");
    }

    #[test]
    fn survives_being_written_and_read() {
        let r = record(5, Kind::Hst, vec![call("G4A", "G4B", 30)]);
        let text = serde_json::to_string(&r).unwrap();
        assert!(!text.contains('\n'));
        assert_eq!(serde_json::from_str::<RunRecord>(&text).unwrap(), r);
    }

    #[test]
    fn csv_is_dated_and_cannot_run_formulas() {
        assert_eq!(utc(0), "1970-01-01 00:00:00");
        assert_eq!(utc(1_709_210_096_000), "2024-02-29 12:34:56");
        assert_eq!(utc(1_798_243_254_023), "2026-12-26 00:00:54");
        let csv = to_csv([&record(0, Kind::Training, vec![call("=A,B", "\"", 30)])]);
        let row = csv.lines().nth(1).unwrap();
        assert!(row.contains("\"'=A,B\",\"\"\"\""), "{row}");
    }
}
