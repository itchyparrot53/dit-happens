//! Today's practice: five minutes made from what the user finds hard.

use crate::calls;
use crate::course;
use crate::insights;
use crate::record::RunRecord;
use crate::rng::Rng;
use crate::training::{self, TrainingSpec};
use serde::Serialize;

pub const MINUTES: u32 = 5;
/// More than anyone can answer in the time.
const ENOUGH: usize = 200;
/// Missed calls brought back.
const MISSED: usize = 12;

/// What today's practice is about.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Focus {
    /// Still learning characters, so groups are sent instead of callsigns.
    pub learning: bool,
    /// The characters to work on, hardest first.
    pub characters: Vec<char>,
    /// Missed calls that will come back.
    pub missed: usize,
}

pub fn focus(runs: &[RunRecord]) -> Focus {
    let learning = course::still_learning(runs);
    let mut characters = insights::weak_characters(runs);
    if learning {
        let known = known(runs);
        characters.retain(|c| known.contains(*c));
    }
    Focus {
        learning,
        characters,
        missed: if learning {
            0
        } else {
            insights::still_missed(runs, MISSED).len()
        },
    }
}

/// Characters to practise while learning. Someone who has passed nothing yet
/// works on the first lesson's.
fn known(runs: &[RunRecord]) -> String {
    let known = course::learned(runs);
    if known.len() < 2 {
        "KM".into()
    } else {
        known
    }
}

/// What to send. `list` replaces made-up callsigns if the user has their own.
pub fn items(rng: &mut Rng, runs: &[RunRecord], list: Option<&[String]>) -> Vec<String> {
    let focus = focus(runs);
    if focus.learning {
        let known = known(runs);
        // Hard characters come up about three times as often as the others.
        let hard: String = focus.characters.iter().collect();
        let spec = TrainingSpec {
            characters: format!("{known}{hard}{hard}"),
            min_len: 1,
            max_len: 4,
            ..Default::default()
        };
        return training::groups(rng, &spec, ENOUGH);
    }
    let mut fresh = match list {
        Some(list) => calls::choose(rng, list, ENOUGH, None),
        None => {
            let slashed = calls::usual_slashed(rng, ENOUGH);
            calls::generate(rng, ENOUGH, slashed)
        }
    }
    .into_iter();
    let mut hard = match list {
        _ if focus.characters.is_empty() => Vec::new(),
        Some(list) => {
            let with: Vec<String> = list
                .iter()
                .filter(|c| c.contains(&focus.characters[..]))
                .cloned()
                .collect();
            calls::choose(rng, &with, ENOUGH / 4, None)
        }
        None => calls::containing(rng, &focus.characters, ENOUGH / 4),
    }
    .into_iter();
    let mut missed = insights::still_missed(runs, MISSED)
        .into_iter()
        .map(|m| m.text);
    // Three fresh calls to warm up, then the hard ones among easier ones.
    let mut out: Vec<String> = fresh.by_ref().take(3).collect();
    while out.len() < ENOUGH {
        let before = out.len();
        out.extend(missed.next());
        out.extend(hard.by_ref().take(2));
        out.extend(fresh.next());
        if out.len() == before {
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::tests::{call, record};
    use crate::run::Kind;

    #[test]
    fn a_new_user_gets_ordinary_callsigns() {
        let made = items(&mut Rng::new(1), &[], None);
        assert_eq!(made.len(), ENOUGH);
        assert!(made.iter().all(|c| calls::looks_like_a_call(c)));
        let nothing = Focus {
            learning: false,
            characters: vec![],
            missed: 0,
        };
        assert_eq!(focus(&[]), nothing);
    }

    #[test]
    fn missed_calls_and_hard_characters_come_early() {
        let run = record(
            1,
            Kind::Standard,
            vec![call("G4HHH", "G4HSS", 30), call("DL5ABC", "DL5ABC", 30)],
        );
        let runs = [run];
        assert_eq!(focus(&runs).characters, ['H']);
        assert_eq!(focus(&runs).missed, 1);
        let made = items(&mut Rng::new(1), &runs, None);
        assert_eq!(made[3], "G4HHH");
        assert!(made[4].contains('H') && made[5].contains('H'));
        assert!(made.iter().filter(|c| c.contains('H')).count() > 45);
    }

    #[test]
    fn learners_get_only_what_they_have_learned() {
        let mut passed = record(1, Kind::Lesson, vec![call("KM", "KM", 18); 9]);
        passed.lesson = Some("letters-km".into());
        let mut next = record(2, Kind::Lesson, vec![call("RSM", "RSK", 18); 3]);
        next.lesson = Some("letters-rs".into());
        let runs = [passed, next];
        assert_eq!(focus(&runs).characters, ['M'], "R and S aren't passed yet");
        let made = items(&mut Rng::new(1), &runs, None).concat();
        assert!(made.chars().all(|c| "KM".contains(c)));
        let hard = made.chars().filter(|c| *c == 'M').count();
        assert!(hard * 2 > made.len(), "the hard one comes up more");
    }

    #[test]
    fn an_own_list_is_followed_even_if_short() {
        let list: Vec<String> = ["G4AAA", "DL1BBB"].map(String::from).to_vec();
        let missed = record(1, Kind::Standard, vec![call("G4AAA", "G4AAA", 30)]);
        let made = items(&mut Rng::new(1), &[missed], Some(&list));
        assert_eq!(made.len(), ENOUGH);
        assert!(made.iter().all(|c| list.contains(c)));
    }
}
