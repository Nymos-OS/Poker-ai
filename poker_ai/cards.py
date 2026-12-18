"""카드 표현과 7장 핸드 평가기.

카드는 0~51 정수: rank = c // 4 (0=2 ... 12=A), suit = c % 4.
"""
from __future__ import annotations

import random

RANKS = "23456789TJQKA"
SUITS = "cdhs"
SUIT_SYMBOLS = {"c": "♣", "d": "♦", "h": "♥", "s": "♠"}

HAND_NAMES = [
    "하이카드", "원페어", "투페어", "트리플", "스트레이트",
    "플러시", "풀하우스", "포카드", "스트레이트 플러시",
]


def rank(c: int) -> int:
    return c // 4


def suit(c: int) -> int:
    return c % 4


def card_str(c: int) -> str:
    return RANKS[rank(c)] + SUITS[suit(c)]


def pretty(c: int) -> str:
    return RANKS[rank(c)] + SUIT_SYMBOLS[SUITS[suit(c)]]


def parse(s: str) -> int:
    s = s.strip()
    return RANKS.index(s[0].upper()) * 4 + SUITS.index(s[1].lower())


def new_deck(rng: random.Random | None = None) -> list[int]:
    d = list(range(52))
    (rng or random).shuffle(d)
    return d


def _straight_high(rank_mask: int) -> int:
    """rank 비트마스크에서 가장 높은 스트레이트의 top rank, 없으면 -1."""
    # A를 1로도 쓸 수 있게 bit -1 위치 대신 아래로 한 칸 shift한 비트 추가
    m = (rank_mask << 1) | ((rank_mask >> 12) & 1)
    for top in range(13, 3, -1):
        if (m >> (top - 4)) & 0b11111 == 0b11111:
            return top - 1
    return -1


def _score(cat: int, kickers: list[int]) -> int:
    s = cat
    for i in range(5):
        s = (s << 4) | (kickers[i] if i < len(kickers) else 0)
    return s


def evaluate(cards: list[int]) -> int:
    """5~7장 카드의 강도. 값이 클수록 강함."""
    counts = [0] * 13
    suit_masks = [0] * 4
    for c in cards:
        r, s = c // 4, c % 4
        counts[r] += 1
        suit_masks[s] |= 1 << r

    # 플러시 / 스트레이트 플러시
    for sm in suit_masks:
        if bin(sm).count("1") >= 5:
            sh = _straight_high(sm)
            if sh >= 0:
                return _score(8, [sh])
            flush_ranks = [r for r in range(12, -1, -1) if sm >> r & 1][:5]
            flush_score = _score(5, flush_ranks)
            break
    else:
        flush_score = -1

    quads = [r for r in range(12, -1, -1) if counts[r] == 4]
    trips = [r for r in range(12, -1, -1) if counts[r] == 3]
    pairs = [r for r in range(12, -1, -1) if counts[r] == 2]
    singles = [r for r in range(12, -1, -1) if counts[r] == 1]

    if quads:
        q = quads[0]
        kick = max(r for r in range(13) if counts[r] and r != q)
        return _score(7, [q, kick])
    if trips and (len(trips) >= 2 or pairs):
        t = trips[0]
        p = max(([trips[1]] if len(trips) > 1 else []) + pairs)
        return _score(6, [t, p])
    if flush_score >= 0:
        return flush_score
    rank_mask = 0
    for r in range(13):
        if counts[r]:
            rank_mask |= 1 << r
    sh = _straight_high(rank_mask)
    if sh >= 0:
        return _score(4, [sh])
    if trips:
        t = trips[0]
        kick = sorted((r for r in range(13) if counts[r] and r != t), reverse=True)[:2]
        return _score(3, [t] + kick)
    if len(pairs) >= 2:
        p1, p2 = pairs[0], pairs[1]
        kick = max(r for r in range(13) if counts[r] and r not in (p1, p2))
        return _score(2, [p1, p2, kick])
    if pairs:
        p = pairs[0]
        kick = sorted((r for r in range(13) if counts[r] and r != p), reverse=True)[:3]
        return _score(1, [p] + kick)
    return _score(0, singles[:5])


def hand_category(score: int) -> int:
    return score >> 20


def hand_name(cards: list[int]) -> str:
    return HAND_NAMES[hand_category(evaluate(cards))]
