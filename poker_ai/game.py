"""1:1 노리밋 텍사스 홀덤 게임 규칙.

- 플레이어 0 = 버튼(스몰 블라인드), 플레이어 1 = 빅 블라인드
- 프리플랍은 버튼이 먼저, 플랍부터는 빅 블라인드가 먼저 액션
- 베팅 크기는 학습 가능한 크기로 추상화: 폴드/체크·콜/하프팟/팟/올인
"""
from __future__ import annotations

from dataclasses import dataclass, field, replace

from .cards import evaluate

SMALL_BLIND = 1
BIG_BLIND = 2
DEFAULT_STACK = 200  # 100BB

FOLD, CALL, HALF, POT, ALLIN = "f", "c", "h", "p", "a"
ACTION_NAMES = {FOLD: "폴드", CALL: "체크/콜", HALF: "하프팟 베팅", POT: "팟 베팅", ALLIN: "올인"}
RAISE_FRACTIONS = {HALF: 0.5, POT: 1.0}
MAX_RAISES = (3, 2, 2, 2)  # 스트리트별 최대 레이즈 수 (이후엔 폴드/콜/올인만)
STREET_NAMES = ("프리플랍", "플랍", "턴", "리버")
BOARD_SIZE = (0, 3, 4, 5)


@dataclass(frozen=True)
class State:
    hole: tuple[tuple[int, int], tuple[int, int]]
    board: tuple[int, ...]  # 리버까지 5장 미리 뽑아둠 (보이는 건 BOARD_SIZE[street]장)
    stack: int = DEFAULT_STACK
    street: int = 0
    committed: tuple[int, int] = (SMALL_BLIND, BIG_BLIND)  # 이번 핸드 총 투입액
    street_bet: tuple[int, int] = (SMALL_BLIND, BIG_BLIND)  # 이번 스트리트 투입액
    to_act: int = 0
    acted: int = 0  # 이번 스트리트에서 액션한 횟수
    raises: int = 0
    last_raise: int = BIG_BLIND
    folded: int = -1
    history: tuple[str, ...] = ("",)  # 스트리트별 액션 문자열

    # ---- 조회 ----
    @property
    def pot(self) -> int:
        return self.committed[0] + self.committed[1]

    def visible_board(self) -> tuple[int, ...]:
        return self.board[: BOARD_SIZE[min(self.street, 3)]]

    def remaining(self, p: int) -> int:
        return self.stack - self.committed[p]

    def to_call(self) -> int:
        p = self.to_act
        return self.street_bet[1 - p] - self.street_bet[p]

    def is_terminal(self) -> bool:
        return self.folded >= 0 or self.street >= 4

    def history_key(self) -> str:
        return "/".join(self.history)

    # ---- 액션 ----
    def raise_to(self, action: str) -> int:
        """해당 액션의 이번 스트리트 목표 베팅액 (street_bet 기준)."""
        p = self.to_act
        opp_bet = self.street_bet[1 - p]
        max_to = self.street_bet[p] + self.remaining(p)
        if action == ALLIN:
            return max_to
        call = self.to_call()
        size = int(round(RAISE_FRACTIONS[action] * (self.pot + call)))
        size = max(size, self.last_raise, BIG_BLIND)
        return min(opp_bet + size, max_to)

    def legal_actions(self) -> list[str]:
        if self.is_terminal():
            return []
        p = self.to_act
        acts = []
        if self.to_call() > 0:
            acts.append(FOLD)
        acts.append(CALL)
        # 상대가 이미 올인이면 레이즈 불가
        if self.remaining(1 - p) == 0 or self.remaining(p) <= self.to_call():
            return acts
        max_to = self.street_bet[p] + self.remaining(p)
        seen = set()
        if self.raises < MAX_RAISES[self.street]:
            for a in (HALF, POT):
                t = self.raise_to(a)
                if t < max_to and t not in seen:
                    seen.add(t)
                    acts.append(a)
        acts.append(ALLIN)
        return acts

    def apply(self, action: str) -> "State":
        assert action in self.legal_actions(), f"불가능한 액션 {action}"
        p = self.to_act
        hist = self.history[:-1] + (self.history[-1] + action,)
        if action == FOLD:
            return replace(self, folded=p, history=hist)

        committed = list(self.committed)
        street_bet = list(self.street_bet)
        raises, last_raise = self.raises, self.last_raise
        if action == CALL:
            amt = min(self.to_call(), self.remaining(p))
        else:
            target = self.raise_to(action)
            amt = target - street_bet[p]
            inc = target - street_bet[1 - p]
            if inc > 0:
                last_raise = max(last_raise, inc)
                raises += 1
        committed[p] += amt
        street_bet[p] += amt
        s = replace(
            self, committed=tuple(committed), street_bet=tuple(street_bet),
            to_act=1 - p, acted=self.acted + 1, raises=raises,
            last_raise=last_raise, history=hist,
        )
        bets_equal = street_bet[0] == street_bet[1]
        someone_allin = s.remaining(0) == 0 or s.remaining(1) == 0
        if (action == CALL and s.acted >= 2 and bets_equal) or (
            action == CALL and someone_allin
        ):
            return s._next_street(all_in=someone_allin)
        return s

    def _next_street(self, all_in: bool) -> "State":
        if all_in or self.street == 3:
            return replace(self, street=4)
        return replace(
            self, street=self.street + 1, street_bet=(0, 0), to_act=1,
            acted=0, raises=0, last_raise=BIG_BLIND, history=self.history + ("",),
        )

    # ---- 결과 ----
    def payoff(self, p: int) -> float:
        """플레이어 p의 이번 핸드 손익 (칩)."""
        assert self.is_terminal()
        if self.folded >= 0:
            return -self.committed[p] if self.folded == p else self.committed[1 - p]
        s0 = evaluate(list(self.hole[0]) + list(self.board))
        s1 = evaluate(list(self.hole[1]) + list(self.board))
        if s0 == s1:
            return 0.0
        winner = 0 if s0 > s1 else 1
        return self.committed[1 - p] if winner == p else -self.committed[p]


def new_hand(deck: list[int], stack: int = DEFAULT_STACK) -> State:
    return State(
        hole=((deck[0], deck[1]), (deck[2], deck[3])),
        board=tuple(deck[4:9]),
        stack=stack,
    )
