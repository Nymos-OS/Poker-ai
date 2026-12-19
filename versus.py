"""두 모델끼리 대결: python versus.py 모델A 모델B --hands 6000"""
import argparse
import random

from poker_ai.cards import new_deck
from poker_ai.cfr import Bot, Trainer
from poker_ai.game import BIG_BLIND, new_hand


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("a")
    ap.add_argument("b")
    ap.add_argument("--hands", type=int, default=6000)
    ap.add_argument("--seed", type=int, default=3)
    args = ap.parse_args()
    a, b = Bot(Trainer.load(args.a), seed=1), Bot(Trainer.load(args.b), seed=2)
    rng = random.Random(args.seed)
    total = 0.0
    for h in range(args.hands):
        seat = h % 2
        s = new_hand(new_deck(rng))
        a.new_hand()
        b.new_hand()
        while not s.is_terminal():
            s = s.apply((a if s.to_act == seat else b).act(s))
        total += s.payoff(seat)
    print(f"{args.a} vs {args.b}: A 기준 {total / BIG_BLIND / args.hands * 100:+.1f} BB/100 ({args.hands}핸드)")


if __name__ == "__main__":
    main()
