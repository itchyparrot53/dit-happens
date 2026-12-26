//! What past runs say about where to practise next.

use crate::calls::looks_like_a_call;
use crate::compare::align;
use crate::record::{RunRecord, Summary};
use crate::run::Kind;
use serde::Serialize;
use std::collections::HashMap;

/// Older runs are left out of the mix-ups, so solved problems fade away.
const RECENT_RUNS: usize = 40;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MixUp {
    pub sent: char,
    pub typed: char,
    pub count: usize,
}

/// Pairs heard wrongly at least twice lately, worst first.
pub fn mix_ups(runs: &[RunRecord]) -> Vec<MixUp> {
    let mut counts: HashMap<(char, char), usize> = HashMap::new();
    for call in runs.iter().rev().take(RECENT_RUNS).flat_map(|r| &r.calls) {
        // An empty or unrecognisable answer says nothing about single letters.
        let marks = align(&call.sent, &call.typed);
        let right = marks.iter().filter(|m| m.sent == m.typed).count();
        if 2 * right < call.sent.len() {
            continue;
        }
        for m in marks {
            if let (Some(s), Some(t)) = (m.sent, m.typed) {
                if s != t {
                    *counts.entry((s, t)).or_default() += 1;
                }
            }
        }
    }
    let mut out: Vec<MixUp> = counts
        .into_iter()
        .filter(|(_, n)| *n >= 2)
        .map(|((sent, typed), count)| MixUp { sent, typed, count })
        .collect();
    out.sort_by_key(|m| (std::cmp::Reverse(m.count), m.sent, m.typed));
    out.truncate(8);
    out
}

/// Characters missed most often lately, worst first, five at most.
pub fn weak_characters(runs: &[RunRecord]) -> Vec<char> {
    // Times sent, and times not copied.
    let mut counts: HashMap<char, (usize, usize)> = HashMap::new();
    for call in runs.iter().rev().take(RECENT_RUNS).flat_map(|r| &r.calls) {
        let marks = align(&call.sent, &call.typed);
        let right = marks.iter().filter(|m| m.sent == m.typed).count();
        // A single character is either right or wrong. For longer texts, an
        // unrecognisable answer says nothing about any one character.
        if call.sent.len() > 1 && 2 * right < call.sent.len() {
            continue;
        }
        for m in marks {
            if let Some(c) = m.sent {
                let (sent, missed) = counts.entry(c).or_default();
                *sent += 1;
                *missed += usize::from(m.typed != m.sent);
            }
        }
    }
    let share = |(sent, missed): (usize, usize)| missed as f64 / (sent + 3) as f64;
    let mut out: Vec<(char, f64)> = counts
        .into_iter()
        .filter(|(_, n)| n.1 >= 2)
        .map(|(c, n)| (c, share(n)))
        .filter(|(_, share)| *share >= 0.08)
        .collect();
    out.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    out.into_iter().take(5).map(|(c, _)| c).collect()
}

/// The best run so far, to race against: its speed at each call, in WPM, and
/// its score after each.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Race {
    pub wpm: Vec<f64>,
    pub score: Vec<u32>,
}

pub fn race(runs: &[RunRecord], list: Option<&str>) -> Option<Race> {
    let score = |r: &RunRecord| r.calls.iter().map(|c| c.points).sum::<u32>();
    let best = runs
        .iter()
        .filter(|r| r.counts() && r.list.as_deref() == list)
        .max_by_key(|r| score(r))?;
    let mut total = 0;
    Some(Race {
        wpm: best
            .calls
            .iter()
            .map(|c| best.unit.to_wpm(c.speed))
            .collect(),
        score: best
            .calls
            .iter()
            .map(|c| {
                total += c.points;
                total
            })
            .collect(),
    })
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Unfinished {
    pub text: String,
    pub wpm: f64,
}

/// Texts whose latest attempt was a miss, newest first. Letters and words from
/// the course are left out, because the course repeats them itself.
pub fn still_missed(runs: &[RunRecord], limit: usize) -> Vec<Unfinished> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for run in runs.iter().rev() {
        if run.kind == Kind::Lesson {
            continue;
        }
        for c in run.calls.iter().rev() {
            if run.kind == Kind::Daily && !looks_like_a_call(&c.sent) {
                continue;
            }
            if out.len() == limit {
                return out;
            }
            if seen.insert(&c.sent) && c.errors > 0 {
                out.push(Unfinished {
                    text: c.sent.clone(),
                    wpm: run.unit.to_wpm(c.speed),
                });
            }
        }
    }
    out
}

/// The highest score among runs that count and used the same callsigns.
pub fn best_score(runs: &[Summary], list: Option<&str>) -> Option<u32> {
    let same = runs
        .iter()
        .filter(|r| r.counts && r.list.as_deref() == list);
    same.map(|r| r.score).max()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::tests::{call, record};

    #[test]
    fn mix_ups_need_repeating_and_ignore_shifted_letters() {
        let runs = [record(
            1,
            Kind::Standard,
            vec![
                call("G4HBC", "G4SBC", 30),
                call("K1HAA", "K1SAA", 30),
                // One letter left out: nothing was confused.
                call("DL4MM", "D4MM", 30),
                call("DL4MM", "D4MM", 30),
                call("F5BCD", "F56CD", 30),
                call("F5XYZ", "", 30),
            ],
        )];
        let expected = MixUp {
            sent: 'H',
            typed: 'S',
            count: 2,
        };
        assert_eq!(mix_ups(&runs), [expected]);
    }

    #[test]
    fn a_missed_call_returns_until_it_is_copied() {
        let first = record(
            1,
            Kind::Standard,
            vec![call("G4A", "X", 30), call("G4B", "X", 32)],
        );
        let names = |runs: &[RunRecord]| -> Vec<String> {
            still_missed(runs, 10).into_iter().map(|u| u.text).collect()
        };
        assert_eq!(names(std::slice::from_ref(&first)), ["G4B", "G4A"]);
        let second = record(2, Kind::Review, vec![call("G4B", "G4B", 28)]);
        assert_eq!(names(&[first, second]), ["G4A"]);
    }

    #[test]
    fn the_course_does_not_fill_the_list_of_missed_calls() {
        let lesson = record(1, Kind::Lesson, vec![call("KM", "KK", 18)]);
        let daily = record(
            2,
            Kind::Daily,
            vec![call("KMR", "K", 18), call("G4A", "X", 18)],
        );
        let missed = still_missed(&[lesson, daily], 10);
        assert_eq!(missed.len(), 1);
        assert_eq!(missed[0].text, "G4A");
    }

    #[test]
    fn weak_characters_are_those_missed_most_for_their_number() {
        let mut calls = vec![call("H", "S", 20); 4];
        calls.extend(vec![call("E", "E", 20); 40]);
        calls.extend(vec![call("E", "I", 20); 2]);
        calls.extend(vec![call("AB6", "AB5", 20); 3]);
        calls.push(call("X", "Y", 20));
        assert_eq!(
            weak_characters(&[record(1, Kind::Lesson, calls)]),
            ['H', '6']
        );
        assert!(weak_characters(&[]).is_empty());
    }

    #[test]
    fn the_race_is_against_the_best_run_that_counts() {
        let slow = record(1, Kind::Standard, vec![call("G4A", "G4A", 30); 2]);
        let best_run = record(2, Kind::Standard, vec![call("G4A", "G4A", 40); 3]);
        let mut noisy = record(3, Kind::Standard, vec![call("G4A", "G4A", 50); 9]);
        noisy.real = true;
        let got = race(&[slow, best_run, noisy], None).unwrap();
        assert_eq!((got.wpm, got.score), (vec![40.0; 3], vec![50, 100, 150]));
        assert_eq!(race(&[], None), None);
    }

    #[test]
    fn best_scores_are_kept_apart_by_list() {
        let mut mine = record(1, Kind::Standard, vec![call("G4A", "G4A", 30); 3]);
        mine.list = Some("club.txt".into());
        let built_in = record(2, Kind::Standard, vec![call("G4A", "G4A", 30)]);
        let quick = record(3, Kind::Quick, vec![call("G4A", "G4A", 30); 9]);
        let runs = [mine.summary(), built_in.summary(), quick.summary()];
        assert_eq!(best_score(&runs, None), Some(50));
        assert_eq!(best_score(&runs, Some("club.txt")), Some(150));
        assert_eq!(best_score(&runs, Some("other")), None);
    }
}
