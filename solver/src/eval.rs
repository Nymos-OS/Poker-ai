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

#[cfg(test)]
fn score(cat: u32, kickers: &[u32]) -> u32 {
    let mut s = cat;
    for i in 0..5 {
        s = (s << 4) | kickers.get(i).copied().unwrap_or(0);
    }
    s
}

#[cfg(test)]
fn evaluate_slow(cards: &[Card]) -> u32 {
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

/// 마스크에서 높은 랭크부터 k개를 kickers 자리에 채운다 (메모리 할당 없음)
#[inline]
fn push_top(mut mask: u32, k: usize, out: &mut [u32; 5], n: &mut usize) {
    for _ in 0..k {
        if mask == 0 {
            break;
        }
        let r = 31 - mask.leading_zeros();
        out[*n] = r;
        *n += 1;
        mask &= !(1 << r);
    }
}

#[inline]
fn score5(cat: u32, k: &[u32; 5]) -> u32 {
    (cat << 20) | (k[0] << 16) | (k[1] << 12) | (k[2] << 8) | (k[3] << 4) | k[4]
}

/// 5~7장 평가 (할당 없는 빠른 버전, 점수는 예전 구현과 같다)
pub fn evaluate(cards: &[Card]) -> u32 {
    let mut counts = [0u8; 13];
    let mut suit_masks = [0u32; 4];
    for &c in cards {
        counts[(c / 4) as usize] += 1;
        suit_masks[(c % 4) as usize] |= 1 << (c / 4);
    }
    let mut k = [0u32; 5];
    let mut n = 0usize;
    let mut flush: Option<u32> = None;
    for &sm in &suit_masks {
        if sm.count_ones() >= 5 {
            let sh = straight_high(sm);
            if sh >= 0 {
                return score5(8, &[sh as u32, 0, 0, 0, 0]);
            }
            push_top(sm, 5, &mut k, &mut n);
            flush = Some(score5(5, &k));
            break;
        }
    }
    let (mut present, mut m2, mut m3, mut m4) = (0u32, 0u32, 0u32, 0u32);
    for r in 0..13 {
        match counts[r] {
            0 => {}
            1 => present |= 1 << r,
            2 => {
                present |= 1 << r;
                m2 |= 1 << r
            }
            3 => {
                present |= 1 << r;
                m3 |= 1 << r
            }
            _ => {
                present |= 1 << r;
                m4 |= 1 << r
            }
        }
    }
    let top = |m: u32| 31 - m.leading_zeros();
    let mut k = [0u32; 5];
    if m4 != 0 {
        let q = top(m4);
        let rest = present & !(1 << q);
        return score5(7, &[q, if rest != 0 { top(rest) } else { 0 }, 0, 0, 0]);
    }
    if m3 != 0 && (m3.count_ones() >= 2 || m2 != 0) {
        let t = top(m3);
        let mut p = if m2 != 0 { top(m2) } else { 0 };
        let m3b = m3 & !(1 << t);
        if m3b != 0 {
            p = p.max(top(m3b));
        }
        return score5(6, &[t, p, 0, 0, 0]);
    }
    if let Some(f) = flush {
        return f;
    }
    let sh = straight_high(present);
    if sh >= 0 {
        return score5(4, &[sh as u32, 0, 0, 0, 0]);
    }
    let mut n = 0usize;
    if m3 != 0 {
        let t = top(m3);
        k[0] = t;
        n = 1;
        push_top(present & !(1 << t), 2, &mut k, &mut n);
        return score5(3, &k);
    }
    if m2.count_ones() >= 2 {
        let p1 = top(m2);
        let p2 = top(m2 & !(1 << p1));
        k[0] = p1;
        k[1] = p2;
        n = 2;
        push_top(present & !(1 << p1) & !(1 << p2), 1, &mut k, &mut n);
        return score5(2, &k);
    }
    if m2 != 0 {
        let p = top(m2);
        k[0] = p;
        n = 1;
        push_top(present & !(1 << p), 3, &mut k, &mut n);
        return score5(1, &k);
    }
    push_top(present, 5, &mut k, &mut n);
    score5(0, &k)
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
    fn fast_matches_slow() {
        let mut x: u64 = 12345;
        let mut next = || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        for t in 0..300_000 {
            let n = 5 + (t % 3);
            let mut cards: Vec<Card> = Vec::new();
            while cards.len() < n {
                let c = (next() % 52) as Card;
                if !cards.contains(&c) {
                    cards.push(c);
                }
            }
            assert_eq!(evaluate(&cards), evaluate_slow(&cards), "{cards:?}");
        }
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
