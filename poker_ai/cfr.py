"""외부 샘플링 MCCFR (Monte Carlo Counterfactual Regret Minimization).

AI가 자기 자신과 계속 대결하면서, 각 상황(정보 집합)마다
"그때 다른 액션을 했으면 얼마나 더 벌었을까"(후회값)를 쌓는다.
후회값이 큰 액션을 더 자주 고르도록 전략을 고치다 보면
평균 전략이 내쉬 균형(GTO)에 가까워진다.
"""
from __future__ import annotations

import gzip
import pickle
import random
from pathlib import Path

from .abstraction import EQUITY_SAMPLES, bucket_v
from .cards import new_deck
from .game import DEFAULT_STACK, State, new_hand


class InfoSetTable:
    """정보 집합별 후회값과 누적 전략."""

    def __init__(self):
        self.regret: dict[str, list[float]] = {}
        self.strategy_sum: dict[str, list[float]] = {}

    def current_strategy(self, key: str, n: int) -> list[float]:
        r = self.regret.get(key)
        if r is None:
            return [1.0 / n] * n
        pos = [x if x > 0 else 0.0 for x in r]
        s = sum(pos)
        return [x / s for x in pos] if s > 0 else [1.0 / n] * n

    def average_strategy(self, key: str, n: int) -> list[float]:
        ss = self.strategy_sum.get(key)
        if ss is None or sum(ss) <= 0:
            return self.current_strategy(key, n)
        t = sum(ss)
        return [x / t for x in ss]

    def __len__(self):
        return len(self.regret)


class Trainer:
    def __init__(self, stack: int = DEFAULT_STACK, equity_samples: int = EQUITY_SAMPLES,
                 seed: int | None = None, abstraction: int = 1):
        self.table = InfoSetTable()
        self.abstraction = abstraction  # 1 = 승률 10구간, 2 = 승률 20구간 × 드로우 4단계
        self.iterations = 0
        self.stack = stack
        self.equity_samples = equity_samples
        self.rng = random.Random(seed)
        self._bucket_cache: dict[tuple[int, int], str] = {}

    # ---- 정보 집합 ----
    def infoset_key(self, state: State) -> str:
        p, st = state.to_act, state.street
        ck = (p, st)
        b = self._bucket_cache.get(ck)
        if b is None:
            b = bucket_v(self.abstraction, state.hole[p], state.visible_board(), self.equity_samples, self.rng)
            self._bucket_cache[ck] = b
        return f"{b}|{state.history_key()}"

    # ---- 학습 ----
    def iterate(self):
        """한 번의 반복: 두 플레이어 각각에 대해 게임 트리를 한 번 탐색."""
        self.iterations += 1
        for p in (0, 1):
            deck = new_deck(self.rng)
            self._bucket_cache = {}
            self._traverse(new_hand(deck, self.stack), p)

    def _traverse(self, state: State, p: int) -> float:
        if state.is_terminal():
            return state.payoff(p)
        actions = state.legal_actions()
        n = len(actions)
        key = self.infoset_key(state)
        strat = self.table.current_strategy(key, n)

        if state.to_act == p:
            utils = [self._traverse(state.apply(a), p) for a in actions]
            node_util = sum(s * u for s, u in zip(strat, utils))
            r = self.table.regret.setdefault(key, [0.0] * n)
            for i in range(n):
                # Regret Matching+: 음수 후회값은 0으로 잘라 수렴을 빠르게
                r[i] = max(r[i] + utils[i] - node_util, 0.0)
            return node_util

        # 상대 차례: 현재 전략대로 하나만 샘플링하고, 평균 전략을 누적 (선형 가중)
        ss = self.table.strategy_sum.setdefault(key, [0.0] * n)
        w = self.iterations
        for i in range(n):
            ss[i] += w * strat[i]
        a = self.rng.choices(actions, weights=strat)[0]
        return self._traverse(state.apply(a), p)

    # ---- 저장/불러오기 ----
    def save(self, path: str | Path):
        path = Path(path)
        path.parent.mkdir(parents=True, exist_ok=True)
        tmp = path.with_suffix(path.suffix + ".tmp")
        with gzip.open(tmp, "wb") as f:
            pickle.dump({
                "iterations": self.iterations,
                "stack": self.stack,
                "equity_samples": self.equity_samples,
                "abstraction": self.abstraction,
                "regret": self.table.regret,
                "strategy_sum": self.table.strategy_sum,
            }, f, protocol=pickle.HIGHEST_PROTOCOL)
        tmp.replace(path)

    @classmethod
    def load(cls, path: str | Path, seed: int | None = None) -> "Trainer":
        """Python 학습 모델(.pkl.gz)과 Rust 학습 모델(.json.gz) 둘 다 읽는다."""
        if str(path).endswith(".json.gz"):
            import json
            with gzip.open(path, "rt", encoding="utf-8") as f:
                data = json.load(f)
        else:
            with gzip.open(path, "rb") as f:
                data = pickle.load(f)
        t = cls(stack=data["stack"], equity_samples=data["equity_samples"], seed=seed,
                abstraction=data.get("abstraction", 1))
        t.iterations = data["iterations"]
        t.table.regret = data["regret"]
        t.table.strategy_sum = data["strategy_sum"]
        return t


def default_model() -> str:
    """models/ 안에서 쓸 모델 고르기: Rust 모델이 있으면 그걸, 없으면 Python 모델."""
    for p in ("models/bot.json.gz", "models/bot.pkl.gz"):
        if Path(p).exists():
            return p
    return "models/bot.pkl.gz"


class Bot:
    """학습된 평균 전략으로 액션을 고르는 AI."""

    def __init__(self, trainer: Trainer, seed: int | None = None):
        self.trainer = trainer
        self.rng = random.Random(seed)
        self.hits = 0
        self.misses = 0

    def new_hand(self):
        self.trainer._bucket_cache = {}

    def strategy(self, state: State) -> tuple[list[str], list[float]]:
        actions = state.legal_actions()
        key = self.trainer.infoset_key(state)
        if key in self.trainer.table.strategy_sum:
            self.hits += 1
        else:
            self.misses += 1
        return actions, self.trainer.table.average_strategy(key, len(actions))

    def act(self, state: State) -> str:
        actions, probs = self.strategy(state)
        return self.rng.choices(actions, weights=probs)[0]
