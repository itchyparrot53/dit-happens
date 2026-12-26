//! Works out what was really misheard, for showing to the user.
//!
//! Points use [`crate::scoring::position_errors`]. This is the kinder view: one
//! missed letter shows as one missed letter.

use serde::Serialize;

/// One column of the comparison. A letter left out has no `typed`; an extra
/// letter has no `sent`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Mark {
    pub sent: Option<char>,
    pub typed: Option<char>,
}

/// Lines up two strings with as few differences as possible.
pub fn align(sent: &str, typed: &str) -> Vec<Mark> {
    let s: Vec<char> = sent.chars().collect();
    let t: Vec<char> = typed.chars().collect();
    // cost[i][j]: fewest differences between the rest of each, from i and j.
    let mut cost = vec![vec![0; t.len() + 1]; s.len() + 1];
    for i in (0..=s.len()).rev() {
        for j in (0..=t.len()).rev() {
            cost[i][j] = if i == s.len() {
                t.len() - j
            } else if j == t.len() {
                s.len() - i
            } else {
                (cost[i + 1][j + 1] + usize::from(s[i] != t[j]))
                    .min(cost[i + 1][j] + 1)
                    .min(cost[i][j + 1] + 1)
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    let mut out = Vec::new();
    while i < s.len() || j < t.len() {
        let both = i < s.len() && j < t.len();
        // Prefer "heard as" over "left one out and added another".
        if both && cost[i][j] == cost[i + 1][j + 1] + usize::from(s[i] != t[j]) {
            out.push(Mark {
                sent: Some(s[i]),
                typed: Some(t[j]),
            });
            i += 1;
            j += 1;
        } else if i < s.len() && cost[i][j] == cost[i + 1][j] + 1 {
            out.push(Mark {
                sent: Some(s[i]),
                typed: None,
            });
            i += 1;
        } else {
            out.push(Mark {
                sent: None,
                typed: Some(t[j]),
            });
            j += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn show(sent: &str, typed: &str) -> String {
        let c = |v: Option<char>| v.unwrap_or('_');
        align(sent, typed)
            .iter()
            .map(|m| format!("{}{}", c(m.sent), c(m.typed)))
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[test]
    fn tells_wrong_missing_and_extra_apart() {
        assert_eq!(show("G4ABC", "G4ABC"), "GG 44 AA BB CC");
        assert_eq!(show("G4ABC", "G4A6C"), "GG 44 AA B6 CC");
        assert_eq!(show("G4ABC", "GABC"), "GG 4_ AA BB CC");
        assert_eq!(show("G4ABC", "G4EABC"), "GG 44 _E AA BB CC");
        assert_eq!(show("G4", ""), "G_ 4_");
    }

    #[test]
    fn always_rebuilds_both_strings() {
        let words = ["", "G4ABC", "HB9/G4ABC", "5H1S", "HHSS55", "K1A"];
        for s in words {
            for t in words {
                let a = align(s, t);
                assert_eq!(a.iter().filter_map(|m| m.sent).collect::<String>(), s);
                assert_eq!(a.iter().filter_map(|m| m.typed).collect::<String>(), t);
            }
        }
    }
}
