"""연습 모드 코치: 내 선택을 AI(GTO 근사) 전략과 비교해 채점하고, 한국어로 해설한다."""
from __future__ import annotations

import json
import random
from dataclasses import dataclass, field
from pathlib import Path

from .abstraction import equity
from .cards import HAND_NAMES, evaluate, hand_category, rank, suit
from .game import ALLIN, CALL, FOLD, HALF, POT, STREET_NAMES, State

_PREFLOP = json.loads((Path(__file__).parent / "data" / "preflop_equity.json").read_text(encoding="utf-8"))
_PREFLOP_ORDER = list(_PREFLOP)  # 강한 순서


def action_word(state: State, action: str) -> str:
    if action == FOLD:
        return "폴드"
    if action == CALL:
        return "체크" if state.to_call() == 0 else f"콜 {state.to_call()}"
    target = state.raise_to(action)
    verb = "베팅" if state.to_call() == 0 and state.street > 0 else "레이즈"
    if action == ALLIN:
        return f"올인(→{target})"
    return f"{'하프팟' if action == HALF else '팟'} {verb}(→{target})"


# ------------------------------------------------------------------ 채점

GOOD, MIXED, MISTAKE = "좋음", "괜찮음", "실수"


@dataclass
class Grade:
    label: str
    score: int  # 0~100
    chosen_prob: float
    best_action: str
    best_prob: float


def grade(actions: list[str], probs: list[float], chosen: str) -> Grade:
    """AI가 그 액션을 고르는 확률로 판정.
    - 좋음: AI가 가장 자주 하는 선택이거나 35% 이상 고르는 선택
    - 괜찮음: AI도 10% 이상 섞어 쓰는 선택
    - 실수: AI가 거의 안 하는 선택
    점수 = 내 선택 확률 / 최선 선택 확률 × 100
    """
    i = actions.index(chosen)
    p = probs[i]
    b = max(range(len(actions)), key=lambda k: probs[k])
    best = probs[b]
    if p >= 0.35 or p >= best * 0.8:
        label = GOOD
    elif p >= 0.10:
        label = MIXED
    else:
        label = MISTAKE
    return Grade(label, round(100 * p / best) if best > 0 else 0, p, actions[b], best)


# ------------------------------------------------------------------ 핸드 분석

@dataclass
class HandInfo:
    street: int
    made: str  # 현재 족보
    equity: float  # 랜덤 상대 대비 승률
    preflop_rank: int | None = None  # 169개 중 순위 (1=AA)
    outs: int = 0  # 스트레이트/플러시가 되는 카드 수
    draws: list[str] = field(default_factory=list)


def analyze(hole: tuple[int, int], board: tuple[int, ...], rng: random.Random | None = None) -> HandInfo:
    from .abstraction import preflop_class
    street = {0: 0, 3: 1, 4: 2, 5: 3}[len(board)]
    if not board:
        cls = preflop_class(hole)
        return HandInfo(0, cls, _PREFLOP[cls], _PREFLOP_ORDER.index(cls) + 1)
    cards = list(hole) + list(board)
    cat = hand_category(evaluate(cards))
    info = HandInfo(street, HAND_NAMES[cat], equity(hole, board, 400, rng))
    if street < 3 and cat < 4:
        used = set(cards)
        flush_outs = straight_outs = 0
        for c in range(52):
            if c in used:
                continue
            nc = hand_category(evaluate(cards + [c]))
            if nc in (5, 8):
                flush_outs += 1
            elif nc == 4:
                straight_outs += 1
        if flush_outs:
            info.draws.append(f"플러시 드로우({flush_outs}장)")
        if straight_outs >= 8:
            info.draws.append(f"양방 스트레이트 드로우({straight_outs}장)")
        elif straight_outs:
            info.draws.append(f"거트샷({straight_outs}장)")
        info.outs = flush_outs + straight_outs
    return info


def strength_word(eq: float) -> str:
    if eq >= 0.80:
        return "아주 강한"
    if eq >= 0.65:
        return "강한"
    if eq >= 0.50:
        return "중간 정도"
    if eq >= 0.35:
        return "약한"
    return "아주 약한"


# ------------------------------------------------------------------ 해설

def explain(state: State, info: HandInfo, actions: list[str], probs: list[float]) -> list[str]:
    """AI 전략이 왜 그런지 규칙 기반으로 한국어 설명."""
    lines = []
    call = state.to_call()
    pot = state.pot
    top = sorted(zip(actions, probs), key=lambda x: -x[1])
    best_a, best_p = top[0]
    aggressive = sum(p for a, p in zip(actions, probs) if a in (HALF, POT, ALLIN))
    passive = sum(p for a, p in zip(actions, probs) if a == CALL)
    fold = sum(p for a, p in zip(actions, probs) if a == FOLD)

    if info.street == 0:
        lines.append(f"{info.made}는 169가지 시작 핸드 중 {info.preflop_rank}번째로 강해 (랜덤 상대 승률 {info.equity:.0%}).")
    else:
        d = (", " + ", ".join(info.draws)) if info.draws else ""
        lines.append(f"지금 {info.made}{d}. 랜덤 상대 기준 승률은 {info.equity:.0%}로 {strength_word(info.equity)} 핸드야.")

    if call > 0:
        need = call / (pot + call)
        lines.append(f"콜하려면 {call}칩을 내고 {pot + call}칩을 노리는 거라, 승률이 {need:.0%} 이상이면 이득이야 (팟 오즈).")
        if info.street > 0:
            lines.append("단, 상대가 베팅한 핸드들은 랜덤보다 강하니까 실제 승률은 위 숫자보다 낮다고 봐야 해.")
        if fold >= 0.6:
            lines.append("AI는 여기서 대부분 포기해. 상대 베팅 범위를 이기기엔 핸드가 부족하다고 보는 거야.")
        elif aggressive >= 0.5 and info.street == 0 and state.pot == 3:
            lines.append("AI는 버튼에서 레이즈로 시작해. " + ("평균보다 강한 핸드라 팟을 키우고 주도권을 잡는 거야." if info.equity >= 0.5
                         else "약한 핸드라도 레이즈하면 상대가 블라인드를 포기하는 경우가 많아서 이득이야."))
        elif aggressive >= 0.5:
            lines.append("AI는 여기서 다시 키워. " + ("강한 핸드로 팟을 키워 가치를 뽑는 거야." if info.equity >= 0.65
                         else "드로우나 블러프로 상대를 접게 만들 기회로 보는 거야."))
        elif passive >= 0.5:
            lines.append("AI는 주로 콜해. 포기하기엔 아깝고, 키우기엔 상대의 강한 핸드에 막히기 쉬운 핸드야.")
    else:
        if aggressive >= 0.6:
            if info.equity >= 0.65:
                lines.append("AI는 대부분 베팅해. 강한 핸드라 약한 핸드한테서 칩을 받아내려는 밸류 베팅이야.")
            elif info.outs >= 8:
                lines.append("AI는 대부분 베팅해. 지금은 약해도 드로우가 많아서, 상대가 접으면 바로 이기고 콜 받아도 역전 기회가 있는 세미블러프야.")
            else:
                lines.append("AI는 대부분 베팅해. 이 상황에선 블러프도 섞어야 상대가 내 베팅을 쉽게 못 읽어.")
        elif passive >= 0.6:
            if info.equity >= 0.5:
                lines.append("AI는 주로 체크해. 쇼다운까지 갈 가치는 있지만, 베팅하면 더 강한 핸드만 콜해서 손해라고 보는 거야.")
            else:
                lines.append("AI는 주로 체크해. 블러프할 만한 근거가 약하고, 공짜로 다음 카드를 보는 게 낫다고 보는 거야.")
        else:
            lines.append("AI는 체크와 베팅을 섞어. 같은 핸드로 다르게 플레이해야 상대가 패턴을 못 읽어.")

    mix = ", ".join(f"{action_word(state, a)} {p:.0%}" for a, p in top if p >= 0.05)
    lines.append(f"AI 전략: {mix}")
    return lines


# ------------------------------------------------------------------ 기록

@dataclass
class Decision:
    hand_no: int
    street: str
    hole: str
    board: str
    situation: str
    chosen: str
    best: str
    grade: str
    score: int


@dataclass
class Session:
    decisions: list[Decision] = field(default_factory=list)

    def add(self, d: Decision):
        self.decisions.append(d)

    def summary(self) -> list[str]:
        if not self.decisions:
            return ["아직 판단한 게 없어."]
        n = len(self.decisions)
        avg = sum(d.score for d in self.decisions) / n
        cnt = {g: sum(1 for d in self.decisions if d.grade == g) for g in (GOOD, MIXED, MISTAKE)}
        out = [f"판단 {n}번 | 평균 점수 {avg:.0f}점 | 좋음 {cnt[GOOD]} · 괜찮음 {cnt[MIXED]} · 실수 {cnt[MISTAKE]}"]
        by_street = {}
        for d in self.decisions:
            by_street.setdefault(d.street, []).append(d.score)
        out.append("스트리트별 평균: " + ", ".join(f"{s} {sum(v) / len(v):.0f}점" for s, v in by_street.items()))
        mistakes = [d for d in self.decisions if d.grade == MISTAKE]
        if mistakes:
            out.append("실수한 판단:")
            for d in mistakes[:10]:
                out.append(f"  #{d.hand_no} {d.street} {d.hole} [{d.board}] {d.situation}: {d.chosen} → AI는 {d.best}")
        return out
