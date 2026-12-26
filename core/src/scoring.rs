//! RufzXP's scoring rules, checked against 218 calls recorded from it.

const POINTS_FACTOR: f64 = 0.11556975;

/// Points for a perfect, instant answer.
///
/// ```
/// assert_eq!(dithappens_core::scoring::max_points(45.0, 5), 619);
/// ```
pub fn max_points(wpm: f64, sent_len: usize) -> u32 {
    (POINTS_FACTOR * wpm * wpm * ((sent_len + 2) as f64).sqrt()).floor() as u32
}

/// Points earned. `seconds` runs from the end of the Morse to Enter.
///
/// ```
/// assert_eq!(dithappens_core::scoring::gained_points(619, 5, 0, 1.531, false), 589);
/// ```
pub fn gained_points(
    max: u32,
    sent_len: usize,
    errors: usize,
    seconds: f64,
    replayed: bool,
) -> u32 {
    if 2 * sent_len.saturating_sub(errors) < sent_len {
        return 0;
    }
    let time = 1.0 + (1.0 + seconds.max(0.0) / 30.0).ln();
    let mistakes = ((1 + errors) * (1 + errors)) as f64;
    let replay = if replayed { 2.0 } else { 1.0 };
    (f64::from(max) / time / mistakes / replay).floor() as u32
}

/// Errors as RufzXP counts them: first character against first, second against
/// second, and so on. One missed letter therefore shifts everything after it.
pub fn position_errors(sent: &str, typed: &str) -> usize {
    let (mut s, mut t) = (sent.chars(), typed.chars());
    let mut errors = 0;
    loop {
        match (s.next(), t.next()) {
            (None, None) => return errors,
            (a, b) if a != b => errors += 1,
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_every_call_recorded_from_rufzxp() {
        let csv = include_str!("../../reference-data/attempts.csv");
        let mut rows = 0;
        for line in csv.trim_start_matches('\u{feff}').lines().skip(1) {
            let f: Vec<&str> = line.split(',').map(|v| v.trim_matches('"')).collect();
            let (sent, typed) = (f[2], f[3]);
            let errors = position_errors(sent, typed);
            assert_eq!(errors, f[4].parse::<usize>().unwrap(), "errors: {line}");
            let max = max_points(f[5].parse().unwrap(), sent.len());
            assert_eq!(max, f[8].parse::<u32>().unwrap(), "maximum: {line}");
            let seconds = f[7].parse::<f64>().unwrap() / 1000.0;
            let gained = gained_points(max, sent.len(), errors, seconds, f[11] == "True");
            assert_eq!(gained, f[9].parse::<u32>().unwrap(), "gained: {line}");
            rows += 1;
        }
        assert_eq!(rows, 218);
    }

    #[test]
    fn a_clock_that_runs_backwards_cannot_add_points() {
        assert!(gained_points(600, 5, 0, -5.0, false) <= 600);
    }

    #[test]
    fn extra_and_missing_characters_count() {
        assert_eq!(position_errors("G4ABC", ""), 5);
        assert_eq!(position_errors("G4ABC", "G4ABCD"), 1);
        assert_eq!(position_errors("G4ABC", "GABC"), 4);
    }
}
