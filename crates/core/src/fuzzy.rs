//! Search that forgives typos. A typed word may differ a little from the start of a word in the clip.

/// Long clips are only checked this far, to keep typing fast
const REACH: usize = 2000;

pub struct Word {
    text: String,
    chars: Vec<char>,
    slips: usize,
}

impl Word {
    pub fn new(text: &str) -> Self {
        let chars: Vec<char> = text.chars().collect();
        // One wrong letter in a short word or a number makes it a different one
        let slips = if text.contains(|c: char| c.is_ascii_digit()) {
            0
        } else {
            match chars.len() {
                0..=3 => 0,
                4..=7 => 1,
                _ => 2,
            }
        };
        Self {
            text: text.into(),
            chars,
            slips,
        }
    }

    pub fn exact(&self, hay: &str) -> bool {
        hay.contains(&self.text)
    }

    pub fn close(&self, hay: &str) -> bool {
        self.exact(hay)
            || (self.slips > 0
                && hay[..hay.floor_char_boundary(REACH)]
                    .split(|c: char| !c.is_alphanumeric())
                    .any(|w| self.starts(w)))
    }

    /// Counts wrong, missing, extra and swapped letters. The first letter has to be right.
    fn starts(&self, word: &str) -> bool {
        let n = self.chars.len();
        if word.chars().next() != self.chars.first().copied() || word.len() + self.slips < n {
            return false;
        }
        let word: Vec<char> = word.chars().take(n + self.slips).collect();
        let (mut before, mut last): (Vec<usize>, Vec<usize>) = (vec![], (0..=n).collect());
        let mut best = last[n];
        for i in 1..=word.len() {
            let mut row = vec![i; n + 1];
            for j in 1..=n {
                let same = word[i - 1] == self.chars[j - 1];
                row[j] = (last[j - 1] + usize::from(!same)).min(last[j] + 1).min(row[j - 1] + 1);
                if i > 1 && j > 1 && word[i - 1] == self.chars[j - 2] && word[i - 2] == self.chars[j - 1] {
                    row[j] = row[j].min(before[j - 2] + 1);
                }
            }
            best = best.min(row[n]);
            (before, last) = (last, row);
        }
        best <= self.slips
    }
}

/// The first match in the text of an image, as (before, match, after), with a few words around it
pub fn hit(text: &str, query: &str, fuzzy: bool) -> Option<[String; 3]> {
    const BEFORE: usize = 4;
    const AFTER: usize = 12;
    let words: Vec<Word> = query.to_lowercase().split_whitespace().map(Word::new).collect();
    let tokens: Vec<&str> = text.split_whitespace().collect();
    let find = |test: fn(&Word, &str) -> bool| {
        tokens.iter().position(|t| {
            let t = t.to_lowercase();
            words.iter().any(|w| test(w, &t))
        })
    };
    let at = find(Word::exact).or_else(|| if fuzzy { find(Word::close) } else { None })?;
    let (from, to) = (at.saturating_sub(BEFORE), (at + 1 + AFTER).min(tokens.len()));
    let mut before: String = tokens[from..at].iter().map(|t| format!("{t} ")).collect();
    let mut after: String = tokens[at + 1..to].iter().map(|t| format!(" {t}")).collect();
    if from > 0 {
        before.insert(0, '…');
    }
    if to < tokens.len() {
        after.push('…');
    }
    Some([before, tokens[at].into(), after])
}
