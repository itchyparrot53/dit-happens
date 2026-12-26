//! What past runs say about where to practise next.

use crate::compare::align;
use crate::record::{RunRecord, Summary};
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

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Unfinished {
    pub text: String,
    pub wpm: f64,
}

/// Texts whose latest attempt was a miss, newest first.
pub fn still_missed(runs: &[RunRecord], limit: usize) -> Vec<Unfinished> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for run in runs.iter().rev() {
        for c in run.calls.iter().rev() {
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
    use crate::run::Kind;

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
