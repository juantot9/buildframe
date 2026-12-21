//! Which part of a line changed, when it replaces another.

fn words(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut joining = false;
    for c in text.chars() {
        let word = c.is_alphanumeric();
        match out.last_mut() {
            Some(last) if word && joining => last.push(c),
            _ => out.push(c.into()),
        }
        joining = word;
    }
    out
}

pub type Range = (usize, usize);

/// The differing middle of two lines, in characters. None when they share too little to help.
pub fn changed(old: &str, new: &str) -> Option<(Range, Range)> {
    let (a, b) = (words(old), words(new));
    let head = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let most = a.len().min(b.len()) - head;
    let tail = a.iter().rev().zip(b.iter().rev()).take(most).take_while(|(x, y)| x == y).count();
    let length = |w: &[String]| w.iter().map(|x| x.chars().count()).sum::<usize>();
    let start = length(&a[..head]);
    let (end_a, end_b) = (start + length(&a[head..a.len() - tail]), start + length(&b[head..b.len() - tail]));
    let whole = old.trim().chars().count().max(1);
    let same = whole.saturating_sub(end_a - start);
    (same * 3 >= whole).then_some(((start, end_a), (start, end_b)))
}
