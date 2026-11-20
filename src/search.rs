//! Literal text search with vim's smartcase: case-insensitive unless the pattern has an uppercase letter.

pub fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn fold(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

#[derive(Clone, Debug)]
pub struct Query {
    pattern: Vec<char>,
    whole_word: bool,
    case_sensitive: bool,
}

impl Query {
    /// None for an empty pattern, which would otherwise match everywhere.
    pub fn new(pattern: &str, whole_word: bool) -> Option<Self> {
        let pattern: Vec<char> = pattern.chars().collect();
        if pattern.is_empty() {
            return None;
        }
        let case_sensitive = pattern.iter().any(|c| c.is_uppercase());
        Some(Self {
            pattern,
            whole_word,
            case_sensitive,
        })
    }

    pub fn width(&self) -> usize {
        self.pattern.len()
    }

    fn matches_at(&self, text: &[char], at: usize) -> bool {
        let end = at + self.pattern.len();
        if end > text.len() {
            return false;
        }
        let same = text[at..end].iter().zip(&self.pattern).all(|(&a, &b)| {
            if self.case_sensitive {
                a == b
            } else {
                fold(a) == fold(b)
            }
        });
        if !same {
            return false;
        }
        let word_before = at > 0 && is_word(text[at - 1]);
        let word_after = end < text.len() && is_word(text[end]);
        !self.whole_word || (!word_before && !word_after)
    }

    /// Start index of each non-overlapping match, stopping after `limit`.
    pub fn find_all(&self, text: &[char], limit: usize) -> Vec<usize> {
        let mut found = Vec::new();
        let mut i = 0;
        while i + self.pattern.len() <= text.len() && found.len() < limit {
            if self.matches_at(text, i) {
                found.push(i);
                i += self.pattern.len();
            } else {
                i += 1;
            }
        }
        found
    }

    /// Nearest match strictly after (or before) `from`, wrapping around the buffer.
    pub fn next(&self, text: &[char], from: usize, forward: bool) -> Option<usize> {
        let len = text.len();
        let from = from.min(len);
        if forward {
            (from + 1..len)
                .chain(0..=from)
                .find(|&i| self.matches_at(text, i))
        } else {
            (0..from)
                .rev()
                .chain((from..len).rev())
                .find(|&i| self.matches_at(text, i))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chars(s: &str) -> Vec<char> {
        s.chars().collect()
    }

    #[test]
    fn empty_pattern_has_no_query() {
        assert!(Query::new("", false).is_none());
    }

    #[test]
    fn lowercase_pattern_ignores_case() {
        let q = Query::new("foo", false).unwrap();
        assert_eq!(q.find_all(&chars("Foo foo FOO"), 10), vec![0, 4, 8]);
    }

    #[test]
    fn uppercase_in_pattern_is_case_sensitive() {
        let q = Query::new("Foo", false).unwrap();
        assert_eq!(q.find_all(&chars("Foo foo FOO"), 10), vec![0]);
    }

    #[test]
    fn whole_word_skips_substrings() {
        let q = Query::new("foo", true).unwrap();
        assert_eq!(q.find_all(&chars("foo foobar foo_ foo"), 10), vec![0, 16]);
    }

    #[test]
    fn find_all_respects_limit() {
        let q = Query::new("a", false).unwrap();
        assert_eq!(q.find_all(&chars("aaaa"), 2), vec![0, 1]);
    }

    #[test]
    fn next_wraps_in_both_directions() {
        let q = Query::new("ab", false).unwrap();
        let text = chars("ab x ab");
        assert_eq!(q.next(&text, 0, true), Some(5));
        assert_eq!(q.next(&text, 5, true), Some(0));
        assert_eq!(q.next(&text, 0, false), Some(5));
        assert_eq!(q.next(&text, 5, false), Some(0));
    }

    #[test]
    fn single_match_wraps_onto_itself() {
        let q = Query::new("ab", false).unwrap();
        assert_eq!(q.next(&chars("xab"), 1, true), Some(1));
        assert_eq!(q.next(&chars("xab"), 1, false), Some(1));
    }

    #[test]
    fn no_match_is_none() {
        let q = Query::new("zz", false).unwrap();
        assert_eq!(q.next(&chars("abc"), 0, true), None);
    }
}
