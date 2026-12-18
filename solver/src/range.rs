//! 레인지 문자열 파서.
//!
//! 예: "AA,KK,QQ+,AKs,AQo:0.5,KQ,A5s-A2s,22-55,AhKh"
//! - `+` : 페어는 그 이상, 논페어는 두 번째 카드를 첫 카드 바로 아래까지
//! - `-` : 구간
//! - `:w` : 비중 (0~1)
//! - s=수딧, o=오프수딧, 생략하면 둘 다

use crate::cards::{parse_card, rank_from_char, Card};
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Pair,
    Suited,
    Offsuit,
    Any,
}

fn class_combos(r1: u8, r2: u8, kind: Kind) -> Vec<(Card, Card)> {
    let mut out = Vec::new();
    for s1 in 0..4u8 {
        for s2 in 0..4u8 {
            let a = r1 * 4 + s1;
            let b = r2 * 4 + s2;
            if a == b {
                continue;
            }
            let ok = match kind {
                Kind::Pair => r1 == r2 && s1 < s2,
                Kind::Suited => r1 != r2 && s1 == s2,
                Kind::Offsuit => r1 != r2 && s1 != s2,
                Kind::Any => r1 != r2,
            };
            if ok {
                out.push(if a > b { (a, b) } else { (b, a) });
            }
        }
    }
    out
}

fn parse_class(s: &str) -> Result<(u8, u8, Kind), String> {
    let ch: Vec<char> = s.chars().collect();
    if ch.len() < 2 || ch.len() > 3 {
        return Err(format!("잘못된 핸드: {s}"));
    }
    let a = rank_from_char(ch[0])?;
    let b = rank_from_char(ch[1])?;
    let (r1, r2) = if a >= b { (a, b) } else { (b, a) };
    let kind = if r1 == r2 {
        if ch.len() == 3 {
            return Err(format!("페어에는 s/o를 붙일 수 없음: {s}"));
        }
        Kind::Pair
    } else {
        match ch.get(2).map(|c| c.to_ascii_lowercase()) {
            None => Kind::Any,
            Some('s') => Kind::Suited,
            Some('o') => Kind::Offsuit,
            _ => return Err(format!("잘못된 핸드: {s}")),
        }
    };
    Ok((r1, r2, kind))
}

fn expand(token: &str) -> Result<Vec<(Card, Card)>, String> {
    // 특정 콤보 "AhKh"
    if token.len() == 4 && token.chars().nth(1).map_or(false, |c| "cdhsCDHS".contains(c)) {
        let a = parse_card(&token[0..2])?;
        let b = parse_card(&token[2..4])?;
        if a == b {
            return Err(format!("같은 카드 두 장: {token}"));
        }
        return Ok(vec![if a > b { (a, b) } else { (b, a) }]);
    }
    let mut out = Vec::new();
    if let Some(base) = token.strip_suffix('+') {
        let (r1, r2, kind) = parse_class(base)?;
        if kind == Kind::Pair {
            for r in r1..13 {
                out.extend(class_combos(r, r, kind));
            }
        } else {
            for r in r2..r1 {
                out.extend(class_combos(r1, r, kind));
            }
        }
    } else if let Some((lo_s, hi_s)) = token.split_once('-') {
        let (a1, a2, k1) = parse_class(lo_s)?;
        let (b1, b2, k2) = parse_class(hi_s)?;
        if k1 != k2 {
            return Err(format!("구간 양쪽 종류가 다름: {token}"));
        }
        if k1 == Kind::Pair {
            for r in a1.min(b1)..=a1.max(b1) {
                out.extend(class_combos(r, r, k1));
            }
        } else {
            if a1 != b1 {
                return Err(format!("구간은 첫 카드가 같아야 함: {token}"));
            }
            for r in a2.min(b2)..=a2.max(b2) {
                out.extend(class_combos(a1, r, k1));
            }
        }
    } else {
        let (r1, r2, kind) = parse_class(token)?;
        out.extend(class_combos(r1, r2, kind));
    }
    Ok(out)
}

/// 레인지를 (높은 카드, 낮은 카드, 비중) 목록으로. 보드와 겹치는 콤보는 제외.
pub fn parse_range(s: &str, board_mask: u64) -> Result<Vec<(Card, Card, f32)>, String> {
    let mut map: BTreeMap<(Card, Card), f32> = BTreeMap::new();
    for raw in s.split(',') {
        let raw = raw.trim();
        if raw.is_empty() {
            continue;
        }
        let (tok, w) = match raw.split_once(':') {
            Some((t, w)) => (t.trim(), w.trim().parse::<f32>().map_err(|_| format!("잘못된 비중: {raw}"))?),
            None => (raw, 1.0),
        };
        if !(0.0..=1.0).contains(&w) {
            return Err(format!("비중은 0~1: {raw}"));
        }
        for c in expand(tok)? {
            map.insert(c, w);
        }
    }
    Ok(map
        .into_iter()
        .filter(|&((a, b), w)| w > 0.0 && board_mask & ((1u64 << a) | (1u64 << b)) == 0)
        .map(|((a, b), w)| (a, b, w))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts() {
        assert_eq!(parse_range("AA", 0).unwrap().len(), 6);
        assert_eq!(parse_range("AKs", 0).unwrap().len(), 4);
        assert_eq!(parse_range("AKo", 0).unwrap().len(), 12);
        assert_eq!(parse_range("AK", 0).unwrap().len(), 16);
        assert_eq!(parse_range("QQ+", 0).unwrap().len(), 18);
        assert_eq!(parse_range("ATs+", 0).unwrap().len(), 16);
        assert_eq!(parse_range("22-44", 0).unwrap().len(), 18);
        assert_eq!(parse_range("A5s-A2s", 0).unwrap().len(), 16);
        assert_eq!(parse_range("AhKh", 0).unwrap().len(), 1);
        let r = parse_range("AA:0.5,KK", 0).unwrap();
        assert_eq!(r.len(), 12);
        assert!(r.iter().any(|x| x.2 == 0.5));
    }

    #[test]
    fn board_removal() {
        let board = crate::cards::mask_of(&crate::cards::parse_cards("AhKd2c").unwrap());
        assert_eq!(parse_range("AA", board).unwrap().len(), 3);
    }
}
