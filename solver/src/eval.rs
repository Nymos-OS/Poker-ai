//! 5~7장 핸드 평가. 값이 클수록 강함. (Python poker_ai.cards.evaluate 와 같은 점수 체계)

use crate::cards::Card;

fn straight_high(rank_mask: u32) -> i32 {
    let m = (rank_mask << 1) | ((rank_mask >> 12) & 1);
    for top in (4..=13).rev() {
        if (m >> (top - 4)) & 0b11111 == 0b11111 {
            return top as i32 - 1;
        }
    }
    -1
}

fn score(cat: u32, kickers: &[u32]) -> u32 {
    let mut s = cat;
    for i in 0..5 {
        s = (s << 4) | kickers.get(i).copied().unwrap_or(0);
    }
    s
}

pub fn evaluate(cards: &[Card]) -> u32 {
    let mut counts = [0u8; 13];
    let mut suit_masks = [0u32; 4];
    for &c in cards {
        counts[(c / 4) as usize] += 1;
        suit_masks[(c % 4) as usize] |= 1 << (c / 4);
    }

    let mut flush_score = None;
    for &sm in &suit_masks {
        if sm.count_ones() >= 5 {
            let sh = straight_high(sm);
            if sh >= 0 {
                return score(8, &[sh as u32]);
            }
            let ranks: Vec<u32> = (0..13).rev().filter(|r| sm >> r & 1 == 1).take(5).collect();
            flush_score = Some(score(5, &ranks));
            break;
        }
    }

    let by = |n: u8| -> Vec<u32> { (0..13u32).rev().filter(|&r| counts[r as usize] == n).collect() };
    let quads = by(4);
    let trips = by(3);
    let pairs = by(2);
    let present = |excl: &[u32]| -> Vec<u32> {
        (0..13u32).rev().filter(|&r| counts[r as usize] > 0 && !excl.contains(&r)).collect()
    };

    if let Some(&q) = quads.first() {
        return score(7, &[q, present(&[q])[0]]);
    }
    if !trips.is_empty() && (trips.len() >= 2 || !pairs.is_empty()) {
        let t = trips[0];
        let mut p = pairs.first().copied().unwrap_or(0);
        if trips.len() >= 2 {
            p = p.max(trips[1]);
        }
        return score(6, &[t, p]);
    }
    if let Some(f) = flush_score {
        return f;
    }
    let rank_mask = (0..13).filter(|&r| counts[r] > 0).fold(0u32, |m, r| m | (1 << r));
    let sh = straight_high(rank_mask);
    if sh >= 0 {
        return score(4, &[sh as u32]);
    }
    if let Some(&t) = trips.first() {
        let k = present(&[t]);
        return score(3, &[t, k[0], k[1]]);
    }
    if pairs.len() >= 2 {
        let (p1, p2) = (pairs[0], pairs[1]);
        return score(2, &[p1, p2, present(&[p1, p2])[0]]);
    }
    if let Some(&p) = pairs.first() {
        let k = present(&[p]);
        return score(1, &[p, k[0], k[1], k[2]]);
    }
    score(0, &present(&[])[..5.min(present(&[]).len())])
}

pub fn category(score: u32) -> u32 {
    score >> 20
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::parse_cards;

    fn cat(s: &str) -> u32 {
        category(evaluate(&parse_cards(s).unwrap()))
    }

    #[test]
    fn categories() {
        assert_eq!(cat("AhKhQhJhTh2c3d"), 8);
        assert_eq!(cat("AhAdAcAs2h3c4d"), 7);
        assert_eq!(cat("AhAdAcKsKh3c4d"), 6);
        assert_eq!(cat("2h7h9hJhKh3c4d"), 5);
        assert_eq!(cat("Ah2d3c4s5h9cJd"), 4);
        assert_eq!(cat("AhAdAc7s2h3c9d"), 3);
        assert_eq!(cat("AhAdKcKs2h3c9d"), 2);
        assert_eq!(cat("AhAdKcQs2h3c9d"), 1);
        assert_eq!(cat("AhJdKcQs2h3c9d"), 0);
    }

    #[test]
    fn ordering() {
        let e = |s: &str| evaluate(&parse_cards(s).unwrap());
        assert!(e("AhAdKc7s2h3c9d") > e("AhAdQc7s2h3c9d"));
        assert!(e("6h7d8c9sTh2c2d") > e("5h6d7c8s9h2c2d"));
        assert_eq!(e("AhKdQcJs9h"), e("AsKcQdJh9c"));
        // 트리플 두 개 = 풀하우스
        assert_eq!(cat("AhAdAcKsKhKc2d"), 6);
    }
}
