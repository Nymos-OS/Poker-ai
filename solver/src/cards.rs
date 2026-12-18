//! 카드 표현: 0~51, rank = c / 4 (0=2 ... 12=A), suit = c % 4 (c d h s).

pub type Card = u8;

pub const RANKS: &[u8] = b"23456789TJQKA";
pub const SUITS: &[u8] = b"cdhs";

#[inline]
pub fn rank(c: Card) -> u8 {
    c / 4
}

#[inline]
pub fn suit(c: Card) -> u8 {
    c % 4
}

pub fn rank_from_char(ch: char) -> Result<u8, String> {
    RANKS
        .iter()
        .position(|&r| r as char == ch.to_ascii_uppercase())
        .map(|p| p as u8)
        .ok_or_else(|| format!("잘못된 랭크: {ch}"))
}

pub fn suit_from_char(ch: char) -> Result<u8, String> {
    SUITS
        .iter()
        .position(|&s| s as char == ch.to_ascii_lowercase())
        .map(|p| p as u8)
        .ok_or_else(|| format!("잘못된 무늬: {ch}"))
}

pub fn parse_card(s: &str) -> Result<Card, String> {
    let mut it = s.chars();
    let (r, su) = match (it.next(), it.next(), it.next()) {
        (Some(r), Some(su), None) => (r, su),
        _ => return Err(format!("잘못된 카드: {s}")),
    };
    Ok(rank_from_char(r)? * 4 + suit_from_char(su)?)
}

/// "Ks7d2c" 또는 "Ks 7d 2c" 형식.
pub fn parse_cards(s: &str) -> Result<Vec<Card>, String> {
    let compact: String = s.chars().filter(|c| !c.is_whitespace() && *c != ',').collect();
    if compact.len() % 2 != 0 {
        return Err(format!("잘못된 카드 목록: {s}"));
    }
    let cards: Vec<Card> = (0..compact.len() / 2)
        .map(|i| parse_card(&compact[i * 2..i * 2 + 2]))
        .collect::<Result<_, _>>()?;
    let mut mask = 0u64;
    for &c in &cards {
        if mask & (1 << c) != 0 {
            return Err(format!("중복된 카드: {}", card_str(c)));
        }
        mask |= 1 << c;
    }
    Ok(cards)
}

pub fn card_str(c: Card) -> String {
    format!("{}{}", RANKS[rank(c) as usize] as char, SUITS[suit(c) as usize] as char)
}

pub fn hand_str(a: Card, b: Card) -> String {
    let (hi, lo) = if a > b { (a, b) } else { (b, a) };
    format!("{}{}", card_str(hi), card_str(lo))
}

pub fn mask_of(cards: &[Card]) -> u64 {
    cards.iter().fold(0u64, |m, &c| m | (1u64 << c))
}
