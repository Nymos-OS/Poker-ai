"""6인 프리플랍 연습: 포지션과 핸드가 주어지면 레이즈/콜/폴드를 고르고 차트와 비교."""
from __future__ import annotations

import json
import random
from dataclasses import dataclass
from pathlib import Path

from .ranges import ALL_CLASSES, parse_classes, range_percent

_DATA = json.loads((Path(__file__).parent / "data" / "preflop_6max.json").read_text(encoding="utf-8"))
_EQ = json.loads((Path(__file__).parent / "data" / "preflop_equity.json").read_text(encoding="utf-8"))
STRENGTH_ORDER = list(_EQ)  # 랜덤 상대 승률 순

POSITIONS = ["UTG", "HJ", "CO", "BTN", "SB"]
POS_KO = {"UTG": "UTG(얼리)", "HJ": "하이잭", "CO": "컷오프", "BTN": "버튼", "SB": "스몰 블라인드", "BB": "빅 블라인드"}
BEHIND = {"UTG": 5, "HJ": 4, "CO": 3, "BTN": 2, "SB": 1}

OPEN = {p: parse_classes(r) for p, r in _DATA["open"].items()}
BB_3BET = parse_classes(_DATA["bb_vs_btn"]["3bet"])
BB_CALL = parse_classes(_DATA["bb_vs_btn"]["call"])


@dataclass
class Question:
    kind: str  # "open" 또는 "bb_vs_btn"
    position: str
    hand: str  # 'AKs' 같은 종류
    options: dict[str, str]  # 키 → 이름
    answer: str  # 정답 키


def _answer(kind: str, pos: str, hand: str) -> str:
    if kind == "open":
        return "r" if hand in OPEN[pos] else "f"
    if hand in BB_3BET:
        return "3"
    return "c" if hand in BB_CALL else "f"


def _boundary_pool(members: set[str], width: int = 12) -> list[str]:
    """레인지 경계 근처 핸드들 (헷갈리는 핸드 위주로 연습)"""
    idx = [i for i, h in enumerate(STRENGTH_ORDER) if h in members]
    edge = max(idx) if idx else 0
    lo, hi = max(0, edge - width * 3), min(len(STRENGTH_ORDER), edge + width * 3)
    pool = STRENGTH_ORDER[lo:hi]
    # 승률 순서와 실제 차트가 다른 핸드(수딧 커넥터 등)도 섞기
    pool += [h for h in ALL_CLASSES if (h in members) != (STRENGTH_ORDER.index(h) <= edge)]
    return pool


def make_question(rng: random.Random, kind: str | None = None) -> Question:
    kind = kind or rng.choice(["open"] * 5 + ["bb_vs_btn"] * 2)
    if kind == "open":
        pos = rng.choice(POSITIONS)
        members = set(OPEN[pos])
        opts = {"r": "레이즈 2.5BB", "f": "폴드"}
    else:
        pos = "BB"
        members = set(BB_3BET) | set(BB_CALL)
        opts = {"3": "3벳 (11BB)", "c": "콜", "f": "폴드"}
    pool = _boundary_pool(members) if rng.random() < 0.7 else ALL_CLASSES
    hand = rng.choice(pool)
    return Question(kind, pos, hand, opts, _answer(kind, pos, hand))


def describe(q: Question) -> str:
    if q.kind == "open":
        return f"{POS_KO[q.position]}, 앞에서 다 폴드. 내 핸드 {q.hand}"
    return f"{POS_KO['BB']}, 버튼이 2.5BB 오픈하고 스몰 블라인드는 폴드. 내 핸드 {q.hand}"


def explain(q: Question) -> list[str]:
    rank = STRENGTH_ORDER.index(q.hand) + 1
    lines = [f"{q.hand}는 169가지 시작 핸드 중 승률 기준 {rank}번째야 (랜덤 상대 승률 {_EQ[q.hand]:.0%})."]
    if q.kind == "open":
        r = OPEN[q.position]
        lines.append(f"{POS_KO[q.position]} 오픈 레인지는 전체 핸드의 {range_percent(r):.0%}야. "
                     f"뒤에 {BEHIND[q.position]}명이 남아 있어서" +
                     (" 더 강한 핸드를 만날 확률이 높으니 좁게 연다." if BEHIND[q.position] >= 4
                      else " 블라인드를 뺏을 기회가 커서 넓게 연다."))
        weakest = [h for h in reversed(STRENGTH_ORDER) if h in r][:4]
        lines.append("이 포지션에서 여는 가장 약한 쪽 핸드: " + ", ".join(weakest))
        if q.answer == "r" and rank > 85:
            lines.append("승률은 낮아도 수딧/커넥터라 플랍에서 강한 핸드(플러시, 스트레이트)가 될 수 있어서 연다.")
        if q.answer == "f" and rank <= 60:
            lines.append("승률은 괜찮아 보여도 오프수딧이라 플랍 이후 플레이하기 어렵고, 더 좋은 같은 카드에 지배당하기 쉬워.")
    else:
        lines.append("콜하려면 1.5BB를 더 내고 5.5BB를 노리는 거라, 21% 이상 이기면 이득이야 (팟 오즈). "
                     "그래서 BB는 아주 넓게 디펜스해.")
        lines.append(f"3벳 레인지 {range_percent(BB_3BET):.0%}, 콜 레인지 {range_percent(BB_CALL):.0%}.")
        if q.answer == "3":
            lines.append("강한 핸드로 팟을 키우거나(밸류), A5s 같은 블러프로 상대를 접게 만드는 3벳이야.")
        elif q.answer == "f":
            lines.append("팟 오즈가 좋아도 이 핸드는 버튼 레인지 상대로 플랍 이후에 이기기 어려워서 포기해.")
    return lines
