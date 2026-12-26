//! Callsigns: made up from real prefix patterns, or read from the user's list.

use crate::rng::Rng;
use serde::Serialize;
use std::collections::HashSet;

/// Longest callsign or group the app will send.
pub const MAX_LEN: usize = 14;

/// Weight, prefixes, digits and suffix lengths for one group of licences.
type Pattern = (
    usize,
    &'static [&'static str],
    &'static str,
    &'static [usize],
);

/// Written from general knowledge of how countries issue callsigns, weighted
/// roughly by how often each is heard. A repeated length is a commoner one.
#[rustfmt::skip]
const PATTERNS: &[Pattern] = &[
    (10, &["K", "W", "N"], "0123456789", &[2, 3, 3, 3]),
    (5, &["AA", "AB", "AC", "AD", "AE", "AF", "AG", "AI", "AJ", "AK"], "0123456789", &[1, 2, 2]),
    (8, &["KA", "KB", "KC", "KD", "KE", "KF", "KG", "KI", "KJ", "WA", "WB", "WD"], "0123456789", &[2, 3, 3, 3]),
    (4, &["NA", "ND", "NE", "NF", "NJ", "NN", "NR", "NW", "WE", "WX", "KK", "KM", "KU"], "0123456789", &[1, 2]),
    (9, &["DL", "DJ", "DK", "DF"], "0123456789", &[2, 2, 3]),
    (4, &["DG", "DH", "DM", "DO", "DB", "DD"], "0123456789", &[2, 3, 3]),
    (4, &["G"], "0146", &[3]),
    (3, &["G"], "378", &[3]),
    (2, &["G"], "3", &[2, 3]),
    (4, &["M"], "01567", &[3]),
    (1, &["2E"], "0", &[3]),
    (2, &["GM", "GW", "GI", "MM", "MW", "MI"], "034", &[3]),
    (7, &["I"], "0123456789", &[3]),
    (4, &["IK", "IZ", "IW", "IU"], "012345678", &[3]),
    (2, &["IT"], "9", &[3]),
    (1, &["IN", "IV"], "3", &[3]),
    (6, &["JA", "JH", "JR", "JE", "JF", "JG", "JI"], "0123456789", &[2, 3, 3, 3]),
    (2, &["7K", "7L", "7N"], "1234", &[3]),
    (6, &["EA"], "1234567", &[1, 2, 3, 3]),
    (2, &["EB", "EC"], "1234567", &[2, 3]),
    (1, &["EA"], "689", &[2, 3]),
    (6, &["F"], "4568", &[3]),
    (4, &["SP"], "123456789", &[2, 3, 3]),
    (2, &["SQ", "SO"], "123456789", &[3]),
    (4, &["OK"], "12", &[2, 3, 3]),
    (2, &["OM"], "0123568", &[2, 3]),
    (4, &["OH"], "123456789", &[2, 3]),
    (4, &["SM"], "0234567", &[3]),
    (1, &["SA"], "0234567", &[3]),
    (3, &["LA", "LB"], "123456789", &[1, 2, 3]),
    (3, &["OZ"], "123456789", &[2, 3]),
    (3, &["ON"], "45678", &[2, 3]),
    (4, &["PA"], "0123", &[2, 3]),
    (1, &["PD", "PE"], "012", &[3]),
    (3, &["OE"], "123456789", &[3]),
    (3, &["HB"], "9", &[3]),
    (3, &["HA"], "0123456789", &[2, 3]),
    (2, &["YO"], "23456789", &[3]),
    (3, &["LZ"], "12345", &[2, 3]),
    (4, &["UR", "UT", "UX", "US"], "0123456789", &[2]),
    (3, &["YU", "YT"], "123456789", &[2, 3]),
    (3, &["S5"], "0123456789", &[1, 2]),
    (3, &["9A"], "1234567", &[1, 2, 3]),
    (1, &["E7"], "1234567", &[1, 2]),
    (2, &["LY"], "12345", &[1, 2]),
    (2, &["YL"], "23", &[2]),
    (1, &["ES"], "12345", &[1, 2]),
    (2, &["SV"], "123456789", &[3]),
    (3, &["CT"], "1247", &[3]),
    (2, &["EI"], "2345678", &[2]),
    (1, &["TF"], "3", &[2]),
    (1, &["LX"], "1", &[2]),
    (2, &["4X", "4Z"], "1456", &[2]),
    (1, &["TA"], "123", &[2]),
    (6, &["UA", "RA", "RW", "RV", "RK"], "1346", &[2, 3]),
    (3, &["UA", "RA", "RW"], "90", &[2, 3]),
    (4, &["VE"], "12345679", &[2, 3]),
    (1, &["VA"], "2367", &[2, 3]),
    (4, &["VK"], "2345678", &[2, 3]),
    (2, &["ZL"], "1234", &[2, 3]),
    (4, &["PY"], "12345678", &[2, 3]),
    (1, &["PP", "PU"], "12578", &[2, 3]),
    (3, &["LU"], "123456789", &[2, 3]),
    (1, &["CE"], "123", &[2, 3]),
    (1, &["CX"], "2345", &[2]),
    (1, &["XE"], "123", &[2, 3]),
    (1, &["HK"], "134", &[2, 3]),
    (1, &["YV"], "145", &[2]),
    (2, &["ZS"], "1256", &[2, 3]),
    (1, &["VU"], "23", &[2, 3]),
    (1, &["HL", "DS"], "12345", &[2, 3]),
    (3, &["BG", "BD", "BH"], "1234567", &[2, 3]),
    (1, &["BV"], "2", &[2]),
    (1, &["HS"], "0", &[3]),
    (1, &["9M"], "2", &[3]),
    (1, &["YB"], "0123", &[2, 3]),
    (1, &["DU"], "1", &[2, 3]),
    (1, &["UN"], "7", &[2]),
    (1, &["A6"], "1", &[2]),
    (1, &["5B"], "4", &[3]),
    (1, &["KH"], "6", &[2]),
    (1, &["KP"], "4", &[2, 3]),
];

const LETTERS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ";

/// Endings such as "/P". Repeats are commoner.
const ENDINGS: &[&str] = &[
    "/P", "/P", "/P", "/P", "/P", "/M", "/M", "/QRP", "/A", "/MM",
];

/// Prefixes used in front of a call when visiting another country.
const VISITING: &[&str] = &["F", "EA8", "DL", "ON", "OE", "HB9", "SV9", "PA", "LX", "OZ"];

fn plain(rng: &mut Rng) -> String {
    let total: usize = PATTERNS.iter().map(|p| p.0).sum();
    let mut left = rng.below(total);
    let mut chosen = &PATTERNS[0];
    for p in PATTERNS {
        if left < p.0 {
            chosen = p;
            break;
        }
        left -= p.0;
    }
    let (_, prefixes, digits, lengths) = chosen;
    let mut call = String::from(*rng.pick(prefixes));
    call.push(char::from(*rng.pick(digits.as_bytes())));
    let suffix_len = *rng.pick(lengths);
    let suffix = loop {
        let s: String = (0..suffix_len)
            .map(|_| char::from(*rng.pick(LETTERS)))
            .collect();
        // These are not issued: they clash with Q codes and distress signals.
        let reserved = suffix_len == 3 && (s.starts_with('Q') || s == "SOS");
        if !reserved {
            break s;
        }
    };
    call + &suffix
}

fn slashed(rng: &mut Rng) -> String {
    let call = plain(rng);
    match rng.below(10) {
        0..=6 => call + rng.pick(ENDINGS),
        7 => format!("{call}/{}", rng.below(10)),
        _ => format!("{}/{call}", rng.pick(VISITING)),
    }
}

/// Makes `count` different callsigns, `with_slash` of them such as "G4ABC/P".
pub fn generate(rng: &mut Rng, count: usize, with_slash: usize) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::with_capacity(count);
    while out.len() < count {
        let call = if out.len() < with_slash {
            slashed(rng)
        } else {
            plain(rng)
        };
        if seen.insert(call.clone()) {
            out.push(call);
        }
    }
    rng.shuffle(&mut out);
    out
}

/// How many slashed calls a normal run has: RufzXP uses 4% to 20%.
pub fn usual_slashed(rng: &mut Rng, count: usize) -> usize {
    (count * rng.between(4, 20) + 50) / 100
}

/// Up to `count` callsigns that each contain at least one of `wanted`.
pub fn containing(rng: &mut Rng, wanted: &[char], count: usize) -> Vec<String> {
    let slash = usize::from(wanted.contains(&'/'));
    let mut out: Vec<String> = Vec::new();
    for _ in 0..count * 400 {
        if out.len() == count {
            break;
        }
        for call in generate(rng, 1, slash) {
            if call.contains(wanted) && !out.contains(&call) {
                out.push(call);
            }
        }
    }
    out
}

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct CallList {
    pub calls: Vec<String>,
    /// Entries that are not callsigns, with their line numbers.
    pub skipped: Vec<(usize, String)>,
}

pub fn looks_like_a_call(text: &str) -> bool {
    (3..=MAX_LEN).contains(&text.len())
        && text
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'/')
        && text.bytes().any(|b| b.is_ascii_digit())
        && text.bytes().any(|b| b.is_ascii_uppercase())
        && !text.starts_with('/')
        && !text.ends_with('/')
}

/// Reads callsigns separated by lines, spaces, commas or semicolons. Anything
/// after `#` is a comment. Repeats are dropped quietly.
pub fn parse_list(text: &str) -> CallList {
    let mut seen = HashSet::new();
    let mut list = CallList::default();
    for (n, line) in text.trim_start_matches('\u{feff}').lines().enumerate() {
        let line = line.split('#').next().unwrap_or_default();
        for word in line.split(|c: char| c.is_whitespace() || c == ',' || c == ';') {
            let call = word.trim_matches('"').to_uppercase();
            if call.is_empty() {
                continue;
            }
            if !looks_like_a_call(&call) {
                list.skipped.push((n + 1, word.chars().take(40).collect()));
            } else if seen.insert(call.clone()) {
                list.calls.push(call);
            }
        }
    }
    list
}

/// Picks `count` calls from a list, repeating only if the list is too short.
/// `slashed_percent` is followed as far as the list allows.
pub fn choose(
    rng: &mut Rng,
    list: &[String],
    count: usize,
    slashed_percent: Option<usize>,
) -> Vec<String> {
    let mut out = match slashed_percent {
        None => draw(rng, list.iter().collect(), count),
        Some(percent) => {
            let (with, without): (Vec<_>, Vec<_>) = list.iter().partition(|c| c.contains('/'));
            let wanted = match (with.is_empty(), without.is_empty()) {
                (true, _) => 0,
                (_, true) => count,
                _ => (count * percent.min(100) + 50) / 100,
            };
            let mut out = draw(rng, with, wanted);
            out.extend(draw(rng, without, count - wanted));
            out
        }
    };
    rng.shuffle(&mut out);
    out
}

fn draw(rng: &mut Rng, mut pool: Vec<&String>, count: usize) -> Vec<String> {
    let mut out = Vec::with_capacity(count);
    while out.len() < count && !pool.is_empty() {
        rng.shuffle(&mut pool);
        let left = count - out.len();
        out.extend(pool.iter().take(left).map(|c| (*c).clone()));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn made_up_calls_are_valid_and_different() {
        let calls = generate(&mut Rng::new(3), 10_000, 1_200);
        assert_eq!(calls.len(), 10_000);
        assert!(calls.iter().all(|c| looks_like_a_call(c)));
        assert_eq!(calls.iter().filter(|c| c.contains('/')).count(), 1_200);
        assert_eq!(calls.iter().collect::<HashSet<_>>().len(), 10_000);
    }

    #[test]
    fn lengths_are_like_the_calls_rufzxp_sent() {
        // Points depend on length, so a different mix would shift scores.
        let mean = |v: &[String]| v.iter().map(|c| c.len()).sum::<usize>() as f64 / v.len() as f64;
        let recorded: Vec<String> = include_str!("../../reference-data/attempts.csv")
            .lines()
            .skip(1)
            .map(|l| l.split(',').nth(2).unwrap().trim_matches('"').to_string())
            .filter(|c| !c.contains('/'))
            .collect();
        let ours = generate(&mut Rng::new(9), 5_000, 0);
        let gap = (mean(&ours) - mean(&recorded)).abs();
        assert!(gap < 0.25, "{} vs {}", mean(&ours), mean(&recorded));
    }

    #[test]
    fn slashed_share_stays_within_rufzxps_range() {
        let mut rng = Rng::new(4);
        for _ in 0..500 {
            assert!((2..=10).contains(&usual_slashed(&mut rng, 50)));
        }
    }

    #[test]
    fn list_reports_what_it_skipped() {
        let list =
            parse_list("\u{feff}g4abc\r\n# note\nDL4MM, HB9ABC/P;G4ABC\nhello K1\nK1A # me\n");
        assert_eq!(list.calls, ["G4ABC", "DL4MM", "HB9ABC/P", "K1A"]);
        assert_eq!(list.skipped, [(4, "hello".into()), (4, "K1".into())]);
        assert_eq!(parse_list("").calls.len(), 0);
    }

    #[test]
    fn choosing_repeats_only_when_the_list_is_short() {
        let list = parse_list("G4AAA G4AAB G4AAC G4AAD/P").calls;
        let mut rng = Rng::new(2);
        let four = choose(&mut rng, &list, 4, None);
        assert_eq!(four.iter().collect::<HashSet<_>>().len(), 4);
        assert_eq!(choose(&mut rng, &list, 50, None).len(), 50);
        let slashed = |v: Vec<String>| v.iter().filter(|c| c.contains('/')).count();
        assert_eq!(slashed(choose(&mut rng, &list, 20, Some(10))), 2);
        assert_eq!(slashed(choose(&mut rng, &list[..3], 20, Some(50))), 0);
        assert!(choose(&mut rng, &[], 5, None).is_empty());
    }

    #[test]
    fn drill_calls_contain_a_wanted_character() {
        for wanted in [['H', 'S'], ['5', 'H'], ['/', 'X']] {
            let calls = containing(&mut Rng::new(8), &wanted, 10);
            assert_eq!(calls.len(), 10);
            assert!(calls.iter().all(|c| c.contains(wanted)));
        }
    }
}
