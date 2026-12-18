"""카드 추상화: 비슷한 강도의 핸드를 같은 '버킷'으로 묶어서 학습량을 줄인다.

- 프리플랍: 169가지 핸드 종류(AKs, 72o, QQ 등) 그대로 사용
- 플랍/턴/리버: 랜덤 상대 대비 승률(에퀴티)을 몬테카를로로 추정해 N개 구간으로 나눔
"""
from __future__ import annotations

import random

from .cards import RANKS, evaluate, rank, suit

POSTFLOP_BUCKETS = 10
EQUITY_SAMPLES = 60


def preflop_class(hole: tuple[int, int]) -> str:
    """'AKs', 'T9o', '77' 같은 169 클래스 이름."""
    r1, r2 = sorted((rank(hole[0]), rank(hole[1])), reverse=True)
    if r1 == r2:
        return RANKS[r1] * 2
    return RANKS[r1] + RANKS[r2] + ("s" if suit(hole[0]) == suit(hole[1]) else "o")


def equity(hole: tuple[int, int], board: tuple[int, ...], samples: int = EQUITY_SAMPLES,
           rng: random.Random | None = None) -> float:
    """랜덤 상대 핸드 + 남은 보드 랜덤 대비 승률 (무승부 0.5)."""
    rng = rng or random
    used = set(hole) | set(board)
    rest = [c for c in range(52) if c not in used]
    need = 2 + (5 - len(board))
    hero = list(hole)
    total = 0.0
    for _ in range(samples):
        draw = rng.sample(rest, need)
        full_board = list(board) + draw[2:]
        a = evaluate(hero + full_board)
        b = evaluate(draw[:2] + full_board)
        total += 1.0 if a > b else 0.5 if a == b else 0.0
    return total / samples


def bucket(hole: tuple[int, int], board: tuple[int, ...], samples: int = EQUITY_SAMPLES,
           rng: random.Random | None = None) -> str:
    if not board:
        return preflop_class(hole)
    eq = equity(hole, board, samples, rng)
    return str(min(int(eq * POSTFLOP_BUCKETS), POSTFLOP_BUCKETS - 1))
