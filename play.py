"""학습된 AI와 터미널에서 1:1 대결: python play.py"""
import argparse
import random

from poker_ai.cards import hand_name, new_deck, pretty
from poker_ai.cfr import Bot, Trainer, default_model
from poker_ai.game import ACTION_NAMES, ALLIN, BIG_BLIND, CALL, STREET_NAMES, new_hand

KEYS = {"f": "f", "c": "c", "k": "c", "h": "h", "p": "p", "a": "a"}


def show_cards(cards):
    return " ".join(pretty(c) for c in cards) or "-"


def describe(state, action):
    if action == CALL:
        return "체크" if state.to_call() == 0 else f"콜 ({state.to_call()})"
    if action in ("h", "p", ALLIN):
        return f"{ACTION_NAMES[action]} (→ {state.raise_to(action)})"
    return ACTION_NAMES[action]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--model", "-m", default=None, help="기본: models/bot.json.gz(Rust) 또는 models/bot.pkl.gz")
    ap.add_argument("--show-ai", action="store_true", help="AI의 액션 확률도 보여주기 (공부용)")
    args = ap.parse_args()
    args.model = args.model or default_model()

    trainer = Trainer.load(args.model)
    bot = Bot(trainer)
    rng = random.Random()
    print(f"AI 불러옴 (누적 {trainer.iterations:,}회 학습). 블라인드 1/2, 스택 {trainer.stack}칩\n")
    total, hand_no = 0, 0
    while True:
        hand_no += 1
        me = hand_no % 2  # 번갈아 버튼
        state = new_hand(new_deck(rng), trainer.stack)
        bot.new_hand()
        print(f"===== 핸드 #{hand_no} | 당신은 {'버튼(SB)' if me == 0 else '빅 블라인드'} | 누적 {total:+}칩 =====")
        print(f"내 카드: {show_cards(state.hole[me])}")
        street = -1
        while not state.is_terminal():
            if state.street != street:
                street = state.street
                if street > 0:
                    print(f"--- {STREET_NAMES[street]}: {show_cards(state.visible_board())} | 팟 {state.pot}")
            acts = state.legal_actions()
            if state.to_act == me:
                opts = "  ".join(f"[{a}] {describe(state, a)}" for a in acts)
                while True:
                    s = input(f"팟 {state.pot}, 내 남은 칩 {state.remaining(me)} → {opts}\n선택 (q=종료): ").strip().lower()
                    if s == "q":
                        print(f"\n최종 결과: {total:+}칩 ({total / BIG_BLIND:+.1f}BB, {hand_no - 1}핸드)")
                        return
                    if KEYS.get(s) in acts:
                        a = KEYS[s]
                        break
                print(f"나: {describe(state, a)}")
            else:
                if args.show_ai:
                    a_list, probs = bot.strategy(state)
                    print("  (AI 생각: " + ", ".join(f"{x}={p:.0%}" for x, p in zip(a_list, probs)) + ")")
                a = bot.act(state)
                print(f"AI: {describe(state, a)}")
            state = state.apply(a)

        result = state.payoff(me)
        if state.folded < 0:
            print(f"보드: {show_cards(state.board)}")
            print(f"AI 카드: {show_cards(state.hole[1 - me])} ({hand_name(list(state.hole[1 - me]) + list(state.board))})")
            print(f"내 카드: {show_cards(state.hole[me])} ({hand_name(list(state.hole[me]) + list(state.board))})")
        total += result
        print(f"결과: {result:+}칩\n")


if __name__ == "__main__":
    main()
