//! The course: every path and lesson, what each one sends, and how far the user
//! has come. Progress is worked out from saved runs, so nothing else is stored.

use crate::band::Band;
use crate::calls;
use crate::insights::MixUp;
use crate::record::{accuracy, RunRecord};
use crate::rng::Rng;
use crate::training::{self, TrainingSpec};
use serde::Serialize;
use std::collections::HashMap;

/// Share of characters to copy before a lesson counts as passed.
pub const PASS: f64 = 0.9;
/// How fast letters are sent in the first four paths, unless changed.
pub const LETTER_WPM: f64 = 18.0;
/// Overall speed of those paths, as a share of the letter speed. The rest is
/// extra space to think in.
pub const PACE: f64 = 0.6;

/// Two new letters at a time, in the order Ludwig Koch's method is usually
/// taught: very different sounds first.
const LETTER_PAIRS: [&str; 13] = [
    "KM", "RS", "UA", "PT", "LO", "WI", "NJ", "EF", "YV", "GQ", "ZH", "BC", "DX",
];
const NUMBER_PAIRS: [&str; 5] = ["05", "19", "28", "37", "46"];

#[rustfmt::skip]
const SHORT_WORDS: &[&str] = &[
    "THE", "AND", "FOR", "YOU", "ARE", "NOT", "ALL", "CAN", "HER", "WAS", "ONE", "OUR", "OUT", "DAY",
    "GET", "HAS", "HIM", "HOW", "MAN", "NEW", "NOW", "OLD", "SEE", "TWO", "WAY", "WHO", "BOY", "DID",
    "ITS", "LET", "PUT", "SAY", "SHE", "TOO", "USE", "SUN", "SEA", "TEA", "HAT", "DOG", "CAT", "BUS",
];
#[rustfmt::skip]
const LONGER_WORDS: &[&str] = &[
    "ABOUT", "AFTER", "AGAIN", "BEACH", "BRIDGE", "CLOUD", "COFFEE", "EARLY", "FAMILY", "FIELD",
    "GARDEN", "HAPPY", "HOUSE", "ISLAND", "KITCHEN", "LIGHT", "MARKET", "MORNING", "MUSIC", "NIGHT",
    "NORTH", "ORANGE", "PAPER", "PEOPLE", "QUICK", "RADIO", "RIVER", "SCHOOL", "SMALL", "SOUTH",
    "STATION", "SUMMER", "TABLE", "THANK", "TRAIN", "UNDER", "VOICE", "WATER", "WEATHER", "WINTER",
];
#[rustfmt::skip]
const NAMES: &[&str] = &[
    "ADAM", "ALAN", "ALEX", "ANNA", "BEN", "BILL", "BOB", "CARL", "CHRIS", "DAVE", "ELENA", "EMMA",
    "ERIC", "FRANK", "GARY", "HANS", "IAN", "IVAN", "JACK", "JANE", "JIM", "JOHN", "JOSE", "KATE",
    "KEN", "LARS", "LISA", "LUIS", "MARIA", "MARK", "MIKE", "NICK", "PAUL", "PETER", "RAY", "ROB",
    "SAM", "SARAH", "STEVE", "TOM", "YUKI", "ZOE",
];
#[rustfmt::skip]
const COMMON_SHORT_FORMS: &[&str] = &[
    "CQ", "DE", "K", "R", "TU", "73", "TNX", "PSE", "AGN", "UR", "ES", "FB", "OM", "HW", "CPY", "GM",
    "GA", "GE", "NAME", "WX", "ANT", "RIG", "PWR", "TEST", "SK", "BK", "HR", "VY", "GL", "CUL",
];
#[rustfmt::skip]
const Q_CODES: &[&str] = &[
    "QRL?", "QRM", "QRN", "QRO", "QRP", "QRQ", "QRS", "QRT", "QRV", "QRX", "QRZ?", "QSB", "QSL", "QSO",
    "QSY", "QTH",
];
#[rustfmt::skip]
const REPORTS: &[&str] = &[
    "599", "5NN", "579", "559", "589", "339", "449", "569", "5NN 001", "5NN 14", "5NN 073", "599 05",
    "5NN 128", "5NN 27", "5NN 3", "599 212", "5NN 40", "5NN 086", "NR 15", "NR 209",
];

#[derive(Debug, Clone, PartialEq)]
enum Drill {
    /// New characters among those already met.
    Learn {
        known: String,
    },
    /// Everything in `characters`, evenly.
    Review,
    /// One at a time at first, then a few together.
    TellApart,
    /// The same, for whatever the user mixes up.
    OwnMixUps,
    Words(Vec<&'static str>),
    Calls {
        slashed: usize,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Lesson {
    /// Kept in saved runs, so these must never change.
    pub id: String,
    pub title: String,
    pub about: String,
    /// The characters it is about, if it is about any in particular.
    pub characters: String,
    /// Set for lessons with their own speed. The others follow the user's.
    pub wpm: Option<f64>,
    pub count: usize,
    #[serde(skip)]
    drill: Drill,
    #[serde(skip)]
    pub band: Option<Band>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Path {
    pub title: &'static str,
    pub about: &'static str,
    pub lessons: Vec<Lesson>,
}

fn lesson(
    id: &str,
    title: &str,
    about: &str,
    characters: &str,
    count: usize,
    drill: Drill,
) -> Lesson {
    Lesson {
        id: id.into(),
        title: title.into(),
        about: about.into(),
        characters: characters.into(),
        wpm: None,
        count,
        drill,
        band: None,
    }
}

/// "KM" as "K and M", "SH5" as "S, H and 5".
fn listed(characters: &str) -> String {
    let all: Vec<String> = characters.chars().map(String::from).collect();
    match all.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => characters.into(),
    }
}

/// The whole syllabus, in order.
pub fn syllabus() -> Vec<Path> {
    vec![
        letters(),
        numbers(),
        sound_alikes(),
        words(),
        callsigns(),
        on_the_air(),
    ]
}

fn letters() -> Path {
    let mut known = String::new();
    let mut lessons = Vec::new();
    for (i, pair) in LETTER_PAIRS.iter().enumerate() {
        known += pair;
        let about = match i {
            0 => "Your first two letters. Listen for the rhythm, and try not to count dots.",
            _ => "Two new letters, mixed with the ones you know.",
        };
        lessons.push(lesson(
            &format!("letters-{}", pair.to_lowercase()),
            &listed(pair),
            about,
            pair,
            25,
            Drill::Learn {
                known: known.clone(),
            },
        ));
        if i == 4 || i == 8 {
            lessons.push(lesson(
                &format!("letters-first-{}", known.len()),
                &format!("The first {}", known.len()),
                "Nothing new. A check that everything so far has settled in.",
                &known,
                25,
                Drill::Review,
            ));
        }
    }
    lessons.push(lesson(
        "letters-all",
        "The whole alphabet",
        "All 26 letters. Pass this and you know the alphabet by ear.",
        &known,
        30,
        Drill::Review,
    ));
    Path {
        title: "Letters",
        about: "The alphabet by ear, two letters at a time.",
        lessons,
    }
}

fn numbers() -> Path {
    let mut known = String::new();
    let mut lessons = Vec::new();
    for pair in NUMBER_PAIRS {
        known += pair;
        lessons.push(lesson(
            &format!("numbers-{pair}"),
            &listed(pair),
            "Numbers are long, so there is time to hear the pattern in them.",
            pair,
            25,
            Drill::Learn {
                known: known.clone(),
            },
        ));
    }
    lessons.push(lesson(
        "numbers-all",
        "All the numbers",
        "Zero to nine, in any order.",
        &known,
        25,
        Drill::Review,
    ));
    lessons.push(lesson(
        "numbers-slash",
        "Slash and question mark",
        "The slash is in calls such as G4ABC/P. The question mark asks for a repeat.",
        "/?",
        25,
        Drill::Learn {
            known: "/?KMRS05".into(),
        },
    ));
    lessons.push(lesson(
        "numbers-stops",
        "Full stop, comma and equals",
        "The equals sign is used between sentences.",
        ".,=",
        25,
        Drill::Learn {
            known: ".,=/?UAPT".into(),
        },
    ));
    lessons.push(lesson(
        "numbers-everything",
        "Everything together",
        "Every letter, number and symbol the app can send.",
        training::CHARACTERS,
        30,
        Drill::Review,
    ));
    Path {
        title: "Numbers and symbols",
        about: "The other half of a callsign.",
        lessons,
    }
}

fn sound_alikes() -> Path {
    let about = [
        ("EIS", "One dot, two or three? Short sounds go by fast."),
        (
            "SH5",
            "Three dots, four or five. The pair most people mix up longest.",
        ),
        ("TMO", "One dash, two or three."),
        (
            "AUV4",
            "One dash at the end, with one, two, three or four dots before it.",
        ),
        (
            "NDB6",
            "The same the other way round: a dash, then the dots.",
        ),
        ("WJ1", "One dot, then two, three or four dashes."),
        ("GZ7", "Dashes first, then one, two or three dots."),
        (
            "RLF",
            "A single dash among dots. Listen for where it falls.",
        ),
        ("KCYQ", "Dashes at both ends. The middle tells them apart."),
    ];
    let mut lessons: Vec<Lesson> = about
        .iter()
        .map(|(set, about)| {
            let id = format!("sounds-{}", set.to_lowercase());
            lesson(&id, &listed(set), about, set, 30, Drill::TellApart)
        })
        .collect();
    lessons.push(lesson(
        "sounds-own",
        "Your own mix-ups",
        "Made from the characters you have confused lately, so it changes as you do.",
        "",
        30,
        Drill::OwnMixUps,
    ));
    Path {
        title: "Sounds that fool you",
        about: "You hear one. Which was it?",
        lessons,
    }
}

fn words() -> Path {
    let all = [
        SHORT_WORDS,
        LONGER_WORDS,
        NAMES,
        COMMON_SHORT_FORMS,
        Q_CODES,
    ]
    .concat();
    let sets: [(&str, &str, &str, Vec<&'static str>); 7] = [
        (
            "words-short",
            "Short words",
            "Hear THE as one sound, not three letters.",
            SHORT_WORDS.to_vec(),
        ),
        (
            "words-longer",
            "Longer words",
            "Hold the start in your head while the rest arrives.",
            LONGER_WORDS.to_vec(),
        ),
        (
            "words-names",
            "Names",
            "Nearly every contact begins with one.",
            NAMES.to_vec(),
        ),
        (
            "words-forms",
            "Short forms",
            "TNX for thanks, ES for and, 73 for best regards.",
            COMMON_SHORT_FORMS.to_vec(),
        ),
        (
            "words-q",
            "Q codes",
            "Three letters that stand for a sentence. QTH is where you live.",
            Q_CODES.to_vec(),
        ),
        (
            "words-reports",
            "Signal reports",
            "What contest stations send after your call. N often stands for 9.",
            REPORTS.to_vec(),
        ),
        (
            "words-all",
            "All of it",
            "Words, names, short forms and Q codes, mixed.",
            all,
        ),
    ];
    Path {
        title: "Words and short forms",
        about: "Whole sounds instead of single letters.",
        lessons: sets
            .into_iter()
            .map(|(id, title, about, set)| lesson(id, title, about, "", 25, Drill::Words(set)))
            .collect(),
    }
}

fn callsigns() -> Path {
    let mut lessons = vec![lesson(
        "calls-spaced",
        "Room to think",
        "Real-looking callsigns, with long gaps between the letters.",
        "",
        20,
        Drill::Calls { slashed: 0 },
    )];
    for (wpm, slashed, about) in [
        (12, 0, "The gaps are gone, but the pace is gentle."),
        (15, 0, "A comfortable speed for a first contact."),
        (18, 0, "Where many everyday contacts happen."),
        (
            20,
            4,
            "Some of these end in /P or /M, or begin with another country.",
        ),
        (25, 2, "Brisk. Let each call arrive before you type."),
        (
            30,
            2,
            "Contest speed. Pass this and you can hold your own on a busy weekend.",
        ),
    ] {
        let mut l = lesson(
            &format!("calls-{wpm}"),
            &format!("At {wpm} WPM"),
            about,
            "",
            20,
            Drill::Calls { slashed },
        );
        l.wpm = Some(f64::from(wpm));
        lessons.push(l);
    }
    Path {
        title: "Callsigns",
        about: "The real thing, a step faster each time.",
        lessons,
    }
}

fn on_the_air() -> Path {
    // Static, fading, nearby stations, uneven sending, stations at once, speed.
    let steps = [
        (
            "air-quiet",
            "A quiet evening",
            "A little static, and nothing else.",
            [25, 0, 0, 0],
            1,
            18,
        ),
        (
            "air-hand",
            "Sent by hand",
            "People don't send like machines. Dashes drag and gaps wander.",
            [20, 0, 0, 70],
            1,
            18,
        ),
        (
            "air-fading",
            "Fading",
            "Signals sink into the noise and come back. Fill in what you can.",
            [30, 75, 0, 20],
            1,
            18,
        ),
        (
            "air-nearby",
            "Neighbours",
            "Other stations close by. Hold on to the pitch you want.",
            [25, 20, 80, 20],
            1,
            18,
        ),
        (
            "air-busy",
            "A busy evening",
            "All of it at once, as on most weekends.",
            [50, 50, 50, 40],
            1,
            20,
        ),
        (
            "air-two",
            "Two at once",
            "Two stations call you together. Type either one, and the other calls again.",
            [25, 15, 0, 25],
            2,
            18,
        ),
        (
            "air-three",
            "Three at once",
            "Pick one pitch and let the others go by.",
            [30, 25, 20, 30],
            3,
            18,
        ),
        (
            "air-rough",
            "A rough night",
            "A pile-up in bad conditions. If you pass this, you're ready.",
            [70, 60, 50, 50],
            3,
            20,
        ),
    ];
    Path {
        title: "On the air",
        about: "What a real band does to a signal.",
        lessons: steps
            .into_iter()
            .map(
                |(id, title, about, [noise, fading, nearby, uneven], callers, wpm)| {
                    let mut l = lesson(id, title, about, "", 20, Drill::Calls { slashed: 0 });
                    l.wpm = Some(f64::from(wpm));
                    l.band = Some(Band {
                        on: true,
                        noise,
                        fading,
                        nearby,
                        uneven,
                        callers,
                    });
                    l
                },
            )
            .collect(),
    }
}

pub fn find(id: &str) -> Option<Lesson> {
    let all = syllabus().into_iter().flat_map(|p| p.lessons);
    all.into_iter().find(|l| l.id == id)
}

impl Lesson {
    /// Overall speed, and the speed of each letter if that is faster.
    pub fn speeds(&self, letter_wpm: f64) -> (f64, Option<f64>) {
        match self.wpm {
            Some(wpm) => (wpm, None),
            None => (letter_wpm * PACE, Some(letter_wpm)),
        }
    }

    /// What it sends, different each time.
    pub fn items(&self, rng: &mut Rng, mix_ups: &[MixUp]) -> Vec<String> {
        match &self.drill {
            Drill::Learn { known } => learn(rng, &self.characters, known, self.count),
            Drill::Review => mixed(rng, &self.characters, 2, 4, self.count),
            Drill::TellApart => tell_apart(rng, &self.characters, self.count),
            Drill::OwnMixUps => tell_apart(rng, &confused(mix_ups), self.count),
            Drill::Words(words) => draw(rng, words, self.count),
            Drill::Calls { slashed } => calls::generate(rng, self.count, *slashed),
        }
    }
}

/// The characters in the user's worst mix-ups, or the usual suspects.
fn confused(mix_ups: &[MixUp]) -> String {
    let mut out = String::new();
    for m in mix_ups.iter().take(3) {
        for c in [m.sent, m.typed] {
            if training::CHARACTERS.contains(c) && !out.contains(c) {
                out.push(c);
            }
        }
    }
    if out.len() < 2 {
        "SH5B6V4".into()
    } else {
        out
    }
}

fn mixed(
    rng: &mut Rng,
    characters: &str,
    shortest: usize,
    longest: usize,
    count: usize,
) -> Vec<String> {
    let spec = TrainingSpec {
        characters: characters.into(),
        min_len: shortest,
        max_len: longest,
        ..Default::default()
    };
    training::groups(rng, &spec, count)
}

/// The new characters alone first, then in groups that are about half new.
fn learn(rng: &mut Rng, new: &str, known: &str, count: usize) -> Vec<String> {
    let fresh: Vec<char> = new.chars().collect();
    let mut out: Vec<String> = Vec::new();
    while out.len() < 8 {
        let mut round = fresh.clone();
        rng.shuffle(&mut round);
        out.extend(round.into_iter().map(String::from));
    }
    let weighted: String = {
        let old: Vec<char> = known.chars().filter(|c| !new.contains(*c)).collect();
        let times = (old.len() / fresh.len()).max(1);
        old.iter()
            .chain(fresh.iter().cycle().take(fresh.len() * times))
            .collect()
    };
    out.extend(mixed(rng, &weighted, 2, 4, count.saturating_sub(out.len())));
    out.truncate(count);
    out
}

/// Two thirds single characters, then twos and threes.
fn tell_apart(rng: &mut Rng, characters: &str, count: usize) -> Vec<String> {
    let set: Vec<char> = characters.chars().collect();
    let single = count * 2 / 3;
    let mut out: Vec<String> = Vec::new();
    while out.len() < single {
        let mut round = set.clone();
        rng.shuffle(&mut round);
        // Going through the set in rounds would give away the last of each.
        if rng.below(2) == 0 {
            round.push(*rng.pick(&set));
        }
        out.extend(round.into_iter().map(String::from));
    }
    out.truncate(single);
    out.extend(mixed(rng, characters, 2, 3, count - single));
    out
}

fn draw(rng: &mut Rng, words: &[&str], count: usize) -> Vec<String> {
    let mut pool = words.to_vec();
    let mut out: Vec<String> = Vec::new();
    while out.len() < count {
        rng.shuffle(&mut pool);
        let left = count - out.len();
        out.extend(pool.iter().take(left).map(|w| w.to_string()));
    }
    out
}

/// How a lesson has gone so far.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct Standing {
    /// Best share copied in a finished try, from 0 to 1.
    pub best: f64,
    pub tries: usize,
    pub passed: bool,
}

/// Whether a run passes the lesson it belongs to.
pub fn passes(run: &RunRecord) -> bool {
    run.lesson.is_some() && run.complete && accuracy(&run.calls) >= PASS
}

pub fn standings(runs: &[RunRecord]) -> HashMap<String, Standing> {
    let mut out: HashMap<String, Standing> = HashMap::new();
    for run in runs.iter().filter(|r| r.complete) {
        if let Some(id) = &run.lesson {
            let s = out.entry(id.clone()).or_default();
            s.best = s.best.max(accuracy(&run.calls));
            s.tries += 1;
            s.passed |= passes(run);
        }
    }
    out
}

/// The lesson to suggest: the last one tried if it isn't passed yet, otherwise
/// the first unpassed one after it. Starts again from the top when none is left
/// further on, and returns nothing once every lesson is passed.
pub fn next(runs: &[RunRecord]) -> Option<String> {
    let done = standings(runs);
    let ids: Vec<String> = syllabus()
        .into_iter()
        .flat_map(|p| p.lessons)
        .map(|l| l.id)
        .collect();
    let last = runs.iter().rev().find_map(|r| r.lesson.as_ref());
    let from = last
        .and_then(|id| ids.iter().position(|i| i == id))
        .unwrap_or(0);
    let open = |id: &&String| !done.get(*id).is_some_and(|s| s.passed);
    ids[from..].iter().chain(&ids[..from]).find(open).cloned()
}

/// Characters from the letter and number lessons the user has passed.
pub fn learned(runs: &[RunRecord]) -> String {
    let done = standings(runs);
    let mut out = String::new();
    for l in letters().lessons.iter().chain(&numbers().lessons) {
        if done.get(&l.id).is_some_and(|s| s.passed) {
            for c in l
                .characters
                .chars()
                .filter(|c| !out.contains(*c))
                .collect::<Vec<_>>()
            {
                out.push(c);
            }
        }
    }
    out
}

/// Whether the user is still learning characters: their last lesson or full
/// run was in the first two paths.
pub fn still_learning(runs: &[RunRecord]) -> bool {
    use crate::run::Kind;
    let told = |r: &&RunRecord| !matches!(r.kind, Kind::Daily | Kind::Review);
    let last = runs.iter().rev().find(told);
    last.and_then(|r| r.lesson.as_ref())
        .is_some_and(|id| id.starts_with("letters-") || id.starts_with("numbers-"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::tests::{call, record};
    use crate::run::Kind;
    use std::collections::HashSet;

    fn all() -> Vec<Lesson> {
        syllabus().into_iter().flat_map(|p| p.lessons).collect()
    }

    fn tried(at: u64, id: &str, typed: &str) -> RunRecord {
        let mut run = record(at, Kind::Lesson, vec![call("KMKMKMKMKM", typed, 18)]);
        run.lesson = Some(id.into());
        run
    }

    const GOOD: &str = "KMKMKMKMKM";
    const POOR: &str = "KMKMKM";

    #[test]
    fn the_letters_path_teaches_the_whole_alphabet_once() {
        let mut taught: Vec<char> = LETTER_PAIRS.concat().chars().collect();
        taught.sort_unstable();
        assert_eq!(taught, ('A'..='Z').collect::<Vec<_>>());
        let mut numbers: Vec<char> = NUMBER_PAIRS.concat().chars().collect();
        numbers.sort_unstable();
        assert_eq!(numbers, ('0'..='9').collect::<Vec<_>>());
    }

    #[test]
    fn every_lesson_has_its_own_id_and_can_be_sent() {
        let lessons = all();
        let ids: HashSet<&String> = lessons.iter().map(|l| &l.id).collect();
        assert_eq!(ids.len(), lessons.len());
        for l in &lessons {
            assert_eq!(find(&l.id).as_ref(), Some(l));
            for seed in 0..20 {
                let items = l.items(&mut Rng::new(seed), &[]);
                assert_eq!(items.len(), l.count, "{}", l.id);
                for text in items {
                    assert!(!text.is_empty() && text.len() <= calls::MAX_LEN, "{}", l.id);
                    assert!(crate::keyer::envelope(&text, 25.0, 8_000).is_ok(), "{text}");
                }
            }
        }
    }

    #[test]
    fn a_lesson_only_uses_characters_met_by_then() {
        let mut met = String::new();
        for l in letters().lessons {
            met += &l.characters;
            let items = l.items(&mut Rng::new(2), &[]).concat();
            assert!(items.chars().all(|c| met.contains(c)), "{}: {items}", l.id);
            let new = items.chars().filter(|c| l.characters.contains(*c)).count();
            assert!(
                new * 5 >= items.len() * 2,
                "{}: too little of what is new",
                l.id
            );
        }
    }

    #[test]
    fn sound_alikes_begin_one_at_a_time() {
        let items = find("sounds-sh5").unwrap().items(&mut Rng::new(1), &[]);
        assert!(items[..20].iter().all(|i| i.len() == 1));
        assert!(items[20..].iter().all(|i| i.len() > 1));
        for c in ["S", "H", "5"] {
            assert!(items[..20].iter().filter(|i| *i == c).count() >= 4);
        }
    }

    #[test]
    fn own_mix_ups_follow_the_user() {
        let mix = |sent, typed| MixUp {
            sent,
            typed,
            count: 3,
        };
        let own = find("sounds-own").unwrap();
        let items = own.items(
            &mut Rng::new(1),
            &[mix('G', 'Z'), mix('Z', 'G'), mix('Q', 'Y')],
        );
        assert!(items.concat().chars().all(|c| "GZQY".contains(c)));
    }

    #[test]
    fn speeds_follow_the_user_until_a_lesson_sets_its_own() {
        let (overall, letters) = find("letters-km").unwrap().speeds(20.0);
        assert_eq!((overall, letters), (12.0, Some(20.0)));
        assert_eq!(find("calls-25").unwrap().speeds(20.0), (25.0, None));
    }

    #[test]
    fn a_lesson_is_passed_at_ninety_percent_and_only_if_finished() {
        let mut stopped = tried(1, "letters-km", GOOD);
        stopped.complete = false;
        assert!(standings(&[stopped]).is_empty());
        let got = standings(&[
            tried(1, "letters-km", POOR),
            tried(2, "letters-km", GOOD),
            tried(3, "letters-km", POOR),
            tried(4, "letters-rs", "KMKMKMKMK"),
            tried(5, "letters-ua", "KMKMKMKM"),
        ]);
        let km = got["letters-km"];
        assert_eq!((km.best, km.tries, km.passed), (1.0, 3, true));
        assert!(got["letters-rs"].passed, "exactly 90% is enough");
        assert!(!got["letters-ua"].passed);
    }

    #[test]
    fn the_next_lesson_follows_the_last_one_tried() {
        let next = |runs: &[RunRecord]| next(runs).unwrap();
        assert_eq!(next(&[]), "letters-km");
        let first = tried(1, "letters-km", GOOD);
        assert_eq!(next(std::slice::from_ref(&first)), "letters-rs");
        assert_eq!(
            next(&[first.clone(), tried(2, "letters-rs", POOR)]),
            "letters-rs"
        );
        // Jumping ahead moves the suggestion too.
        assert_eq!(
            next(&[first.clone(), tried(2, "calls-15", GOOD)]),
            "calls-18"
        );
        // At the end it comes back for what was skipped.
        assert_eq!(next(&[first, tried(2, "air-rough", GOOD)]), "letters-rs");
        let everything: Vec<RunRecord> = all()
            .iter()
            .enumerate()
            .map(|(i, l)| tried(i as u64, &l.id, GOOD))
            .collect();
        assert_eq!(super::next(&everything), None);
    }

    #[test]
    fn what_was_learned_and_whether_learning_goes_on() {
        let mut runs = vec![tried(1, "letters-km", GOOD), tried(2, "letters-rs", POOR)];
        assert_eq!(learned(&runs), "KM");
        assert!(still_learning(&runs));
        runs.push(record(3, Kind::Daily, vec![]));
        assert!(still_learning(&runs), "daily practice changes nothing");
        runs.push(record(4, Kind::Standard, vec![]));
        assert!(!still_learning(&runs));
        assert!(!still_learning(&[]));
    }
}
