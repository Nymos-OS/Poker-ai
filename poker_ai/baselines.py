"""실력 비교용 단순 봇들."""
import random

from .game import CALL, FOLD, State


class RandomBot:
    def __init__(self, seed=None):
        self.rng = random.Random(seed)

    def new_hand(self):
        pass

    def act(self, state: State) -> str:
        return self.rng.choice(state.legal_actions())


class CallingStation:
    """절대 폴드 안 하고 체크/콜만 하는 봇."""

    def new_hand(self):
        pass

    def act(self, state: State) -> str:
        return CALL


class FoldBot:
    def new_hand(self):
        pass

    def act(self, state: State) -> str:
        acts = state.legal_actions()
        return FOLD if FOLD in acts else CALL
