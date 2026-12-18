"""학습된 AI와 다른 봇의 대결로 실력을 측정."""
from __future__ import annotations

import random

from .cards import new_deck
from .cfr import Bot, Trainer
from .game import BIG_BLIND, new_hand


def play_match(trainer: Trainer, opponent, hands: int = 2000, seed: int | None = None) -> dict:
    """포지션을 번갈아 가며 hands판 대결. AI 기준 BB/100 반환."""
    rng = random.Random(seed)
    bot = Bot(trainer, seed=rng.randrange(1 << 30))
    total = 0.0
    for h in range(hands):
        ai_seat = h % 2
        state = new_hand(new_deck(rng), trainer.stack)
        bot.new_hand()
        opponent.new_hand()
        while not state.is_terminal():
            player = bot if state.to_act == ai_seat else opponent
            state = state.apply(player.act(state))
        total += state.payoff(ai_seat)
    seen = bot.hits + bot.misses
    return {
        "hands": hands,
        "chips": total,
        "bb_per_100": total / BIG_BLIND / hands * 100,
        "coverage": bot.hits / seen if seen else 0.0,
    }
