//! Splits a long chapter into parts at paragraph boundaries.

/// Counts characters that aren't whitespace.
pub fn char_count(s: &str) -> usize {
    s.chars().filter(|c| !c.is_whitespace()).count()
}

/// Groups paragraphs so each group stays within `limit` characters, never splitting inside a
/// paragraph. One group when `limit == 0` or the total is at most `limit`. A paragraph that
/// alone exceeds `limit` becomes its own group. The last two groups are then evened out.
pub fn split_paragraphs(paras: &[String], limit: usize) -> Vec<Vec<String>> {
    let sizes: Vec<usize> = paras.iter().map(|p| char_count(p)).collect();
    let total: usize = sizes.iter().sum();
    if limit == 0 || total <= limit {
        return vec![paras.to_vec()];
    }

    let mut groups: Vec<Vec<String>> = Vec::new();
    let mut group_sizes: Vec<usize> = Vec::new();
    let mut cur: Vec<String> = Vec::new();
    let mut cur_size = 0usize;
    for (p, &s) in paras.iter().zip(&sizes) {
        if s > limit {
            if !cur.is_empty() {
                groups.push(std::mem::take(&mut cur));
                group_sizes.push(cur_size);
                cur_size = 0;
            }
            groups.push(vec![p.clone()]);
            group_sizes.push(s);
        } else if !cur.is_empty() && cur_size + s > limit {
            groups.push(std::mem::take(&mut cur));
            group_sizes.push(cur_size);
            cur.push(p.clone());
            cur_size = s;
        } else {
            cur.push(p.clone());
            cur_size += s;
        }
    }
    if !cur.is_empty() {
        groups.push(cur);
        group_sizes.push(cur_size);
    }

    // Even out the last two groups: move paragraphs from the second-to-last to the last
    // while that shrinks the difference between them.
    let n = groups.len();
    if n >= 2 {
        let (head, tail) = groups.split_at_mut(n - 1);
        let prev = &mut head[n - 2];
        let last = &mut tail[0];
        let mut a = group_sizes[n - 2];
        let mut b = group_sizes[n - 1];
        while prev.len() > 1 {
            let s = char_count(prev.last().unwrap());
            if s == 0 || a < b || s >= a - b {
                break;
            }
            last.insert(0, prev.pop().unwrap());
            a -= s;
            b += s;
        }
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paras(n: usize, chars: usize) -> Vec<String> {
        (0..n).map(|_| "字".repeat(chars)).collect()
    }
    fn size(g: &[String]) -> usize {
        g.iter().map(|p| char_count(p)).sum()
    }

    #[test]
    fn under_limit_is_one_group() {
        let g = split_paragraphs(&paras(5, 100), 4000);
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].len(), 5);
    }

    #[test]
    fn exactly_limit_is_one_group() {
        assert_eq!(split_paragraphs(&paras(40, 100), 4000).len(), 1);
    }

    #[test]
    fn nine_thousand_chars_make_three_groups_at_paragraph_boundaries() {
        let input = paras(90, 100);
        let g = split_paragraphs(&input, 4000);
        assert_eq!(g.len(), 3);
        for grp in &g {
            assert!(size(grp) <= 4000);
        }
        let flat: Vec<String> = g.into_iter().flatten().collect();
        assert_eq!(flat, input);
    }

    #[test]
    fn huge_single_paragraph_stays_whole() {
        let mut input = paras(3, 100);
        input.insert(1, "字".repeat(5000));
        let g = split_paragraphs(&input, 4000);
        assert!(g.iter().any(|grp| grp.len() == 1 && size(grp) == 5000));
        let flat: Vec<String> = g.into_iter().flatten().collect();
        assert_eq!(flat, input);
    }

    #[test]
    fn last_two_groups_are_balanced() {
        let g = split_paragraphs(&paras(90, 100), 4000);
        let n = g.len();
        let diff = size(&g[n - 2]).abs_diff(size(&g[n - 1]));
        assert!(diff <= 100, "diff was {diff}");
        assert_eq!(size(&g[0]), 4000);
    }

    #[test]
    fn zero_limit_means_off() {
        assert_eq!(split_paragraphs(&paras(90, 100), 0).len(), 1);
    }

    #[test]
    fn korean_counts_without_spaces() {
        assert_eq!(char_count("안녕 하세요\n 반갑습니다"), 10);
        let p = vec!["안녕 하세요".to_string(), "안녕 하세요".to_string(), "안녕 하세요".to_string()];
        assert_eq!(split_paragraphs(&p, 10).len(), 2);
        assert_eq!(split_paragraphs(&p, 15).len(), 1);
    }
}
