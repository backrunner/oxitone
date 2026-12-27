//! Ranking for the palette. Word starts and unbroken runs beat scattered letters.

/// Score of `query` in `text`, or `None` when its letters do not appear in order.
pub(crate) fn score(query: &str, text: &str) -> Option<i32> {
    let letters: Vec<char> = text.to_lowercase().chars().collect();
    // Prefer a word start only if the rest of the query can still match after it.
    let lower = query.to_lowercase();
    let mut latest = Vec::new();
    let mut remaining = letters.iter().enumerate().rev();
    for wanted in lower.chars().rev().filter(|c| !c.is_whitespace()) {
        let (last, _) = remaining.find(|(_, c)| **c == wanted)?;
        latest.push((wanted, last));
    }
    let mut total = 0;
    let mut next = 0;
    let mut previous = None;
    for (wanted, last) in latest.into_iter().rev() {
        let starts = |i: usize| i == 0 || !letters[i - 1].is_alphanumeric();
        let found = |i: &usize| letters[*i] == wanted;
        // Continue a run first, then prefer the start of a later word.
        let at = previous
            .map(|p: usize| p + 1)
            .filter(|i| *i <= last && found(i))
            .or_else(|| (next..=last).filter(found).find(|i| starts(*i)))
            .or_else(|| (next..=last).find(found))?;
        total += if previous.is_some_and(|p| p + 1 == at) {
            8
        } else if starts(at) {
            6
        } else {
            1
        };
        if previous.is_none() {
            total -= at.min(12) as i32 / 3;
        }
        previous = Some(at);
        next = at + 1;
    }
    Some(total * 4 - (letters.len() as i32 / 8))
}

#[cfg(test)]
#[path = "../../../tests/unit/app/palette/search.rs"]
mod tests;
