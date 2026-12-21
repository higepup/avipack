//! Fuzzy search for the app's search fields (task 084, doc/ui/shell.md, search): what is typed matches when its letters
//! appear in that order, not necessarily side by side (`hatof` finds `hat_off`, `vrcaa` finds `vrc.v_aa`). Words
//! typed apart (separated by spaces) each have to match, in any order. Case is ignored. A better match scores
//! higher: letters side by side, at the start of a word (after `_ - . / space`, or a capital after a small letter)
//! or at the start of the text.

/// Ready to match many texts against the same search.
pub struct Fuzzy {
    terms: Vec<Vec<char>>,
}

impl Fuzzy {
    pub fn new(search: &str) -> Self {
        let terms = search
            .split_whitespace()
            .map(|t| t.chars().flat_map(char::to_lowercase).collect())
            .collect();
        Self { terms }
    }

    /// Nothing typed: everything matches.
    pub fn is_empty(&self) -> bool {
        self.terms.is_empty()
    }

    /// The score of `text` (higher is better), or `None` when it doesn't match. Everything scores 0 while nothing
    /// is typed.
    pub fn score(&self, text: &str) -> Option<i32> {
        if self.terms.is_empty() {
            return Some(0);
        }
        let chars: Vec<char> = text.chars().collect();
        let lower: Vec<char> = chars
            .iter()
            .map(|c| c.to_lowercase().next().unwrap_or(*c))
            .collect();
        let starts: Vec<bool> = (0..chars.len())
            .map(|i| {
                i == 0
                    || is_separator(chars[i - 1])
                    || (chars[i].is_uppercase() && chars[i - 1].is_lowercase())
                    || (chars[i].is_ascii_digit() && !chars[i - 1].is_ascii_digit())
            })
            .collect();
        let mut total = 0;
        for term in &self.terms {
            total += term_score(term, &lower, &starts)?;
        }
        Some(total)
    }

    pub fn matches(&self, text: &str) -> bool {
        self.score(text).is_some()
    }
}

fn is_separator(c: char) -> bool {
    c.is_whitespace() || matches!(c, '_' | '-' | '.' | '/' | '(' | ')' | '[' | ']' | ':')
}

/// The best score of `term` as a subsequence of `text`: every place its first letter could start is tried, the
/// rest taken greedily (lists are short).
fn term_score(term: &[char], text: &[char], starts: &[bool]) -> Option<i32> {
    let first = *term.first()?;
    let mut best = None;
    for (s, &c) in text.iter().enumerate() {
        if c != first {
            continue;
        }
        let mut score = letter_score(s, None, starts);
        let mut prev = s;
        let mut ok = true;
        for &t in &term[1..] {
            match (prev + 1..text.len()).find(|&i| text[i] == t) {
                Some(i) => {
                    score += letter_score(i, Some(prev), starts);
                    prev = i;
                }
                None => {
                    ok = false;
                    break;
                }
            }
        }
        if ok {
            best = Some(best.map_or(score, |b: i32| b.max(score)));
        }
    }
    best
}

fn letter_score(i: usize, prev: Option<usize>, starts: &[bool]) -> i32 {
    let mut s = 1;
    if starts[i] {
        s += 8;
    }
    if i == 0 {
        s += 4;
    }
    match prev {
        Some(p) if p + 1 == i => s += 10,
        Some(p) => s -= ((i - p - 1) as i32).min(5),
        None => {}
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(search: &str, text: &str) -> bool {
        Fuzzy::new(search).matches(text)
    }

    #[test]
    fn letters_in_order_match() {
        assert!(m("hatof", "hat_off"));
        assert!(m("HATOFF", "hat_off"));
        assert!(m("vrcaa", "vrc.v_aa"));
        assert!(m("msl", "MouthSmileLeft"));
        assert!(!m("ofh", "hat_off"));
        assert!(!m("hatx", "hat_off"));
        assert!(m("", "anything"));
    }

    #[test]
    fn words_match_in_any_order() {
        assert!(m("off hat", "hat_off"));
        assert!(!m("off cap", "hat_off"));
    }

    #[test]
    fn closer_and_word_start_matches_score_higher() {
        let f = Fuzzy::new("hat");
        // side by side beats spread out
        assert!(f.score("hat_off").unwrap() > f.score("h_a_t").unwrap());
        // the start of a word beats the middle of one
        assert!(f.score("big_hat").unwrap() > f.score("chatter").unwrap());
        let f = Fuzzy::new("ms");
        assert!(f.score("MouthSmile").unwrap() > f.score("mouthsmile").unwrap());
    }
}
