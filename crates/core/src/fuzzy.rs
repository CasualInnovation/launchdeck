/// Case-insensitive subsequence match used by the project chooser and quick-open. Returns `None`
/// when the characters of `query` do not all appear in `candidate` in order; otherwise a score
/// where higher is better: consecutive matches, matches at the start of a word (after `/`, `_`,
/// `-`, `.` or a space, or at the very start) and shorter candidates rank higher.
pub fn fuzzy_score(query: &str, candidate: &str) -> Option<i32> {
    let q: Vec<char> = query.chars().flat_map(char::to_lowercase).filter(|c| !c.is_whitespace()).collect();
    if q.is_empty() {
        return Some(0);
    }
    let cand: Vec<char> = candidate.chars().collect();
    let lower: Vec<char> = cand.iter().flat_map(|c| c.to_lowercase()).collect();
    if lower.len() != cand.len() {
        // a character changed length when lowercased: compare on the lowercased text only
        return subsequence_score(&q, &lower, &lower);
    }
    subsequence_score(&q, &lower, &cand)
}

/// Best score over every possible position of the first query character (greedy afterwards), so
/// `launch` finds the word `launch` in `casual-launch` and not the scattered letters before it.
fn subsequence_score(q: &[char], lower: &[char], original: &[char]) -> Option<i32> {
    (0..lower.len()).filter(|&i| lower[i] == q[0]).filter_map(|start| greedy_score(q, lower, original, start)).max()
}

fn greedy_score(q: &[char], lower: &[char], original: &[char], start: usize) -> Option<i32> {
    let mut score = 0;
    let mut pos = start;
    let mut previous: Option<usize> = None;
    for &qc in q {
        let found = (pos..lower.len()).find(|&i| lower[i] == qc)?;
        score += 1;
        if previous.is_some_and(|p| p + 1 == found) {
            score += 5; // consecutive
        }
        let word_start = found == 0 || matches!(original.get(found - 1), Some('/' | '_' | '-' | '.' | ' '));
        if word_start {
            score += 3;
        }
        if found == 0 {
            score += 6; // prefix
        }
        previous = Some(found);
        pos = found + 1;
    }
    Some(score * 10 - lower.len() as i32)
}

/// Indexes of `items` that match `query`, best first (ties keep their original order). An empty
/// query returns every index in order.
pub fn fuzzy_rank<T: AsRef<str>>(query: &str, items: &[T]) -> Vec<usize> {
    let mut hits: Vec<(i32, usize)> = items
        .iter()
        .enumerate()
        .filter_map(|(i, s)| fuzzy_score(query, s.as_ref()).map(|score| (score, i)))
        .collect();
    hits.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    hits.into_iter().map(|(_, i)| i).collect()
}
