"""연습 모드: AI와 두면서 내 선택마다 채점과 해설을 받는다.

    python practice.py            # 고른 뒤 피드백
    python practice.py --hint     # 고르기 전에 AI 추천도 보기
"""
import argparse
import json
import random
import time
from dataclasses import asdict
from pathlib import Path

from poker_ai.cards import new_deck, pretty, hand_name
from poker_ai.cfr import Bot, Trainer, default_model
from poker_ai.coach import MISTAKE, Decision, Session, action_word, analyze, explain, grade
from poker_ai.game import BIG_BLIND, STREET_NAMES, new_hand

KEYS = {"f": "f", "c": "c", "k": "c", "h": "h", "p": "p", "a": "a"}
MARK = {"좋음": "✅", "괜찮음": "🟡", "실수": "❌"}


def show(cards):
    return " ".join(pretty(c) for c in cards) or "-"


def main():
    ap = argparse.ArgumentParser(description="포커 연습 모드")
    ap.add_argument("--model", "-m", default=None)
    ap.add_argument("--hint", action="store_true", help="고르기 전에 AI 추천 보기")
    args = ap.parse_args()
    model = args.model or default_model()
    trainer = Trainer.load(model)
    coach_view = Bot(trainer)  # 내 자리에서 AI가 어떻게 할지 보는 용도
    opponent = Bot(trainer)
    rng = random.Random()
    session = Session()
    print(f"연습 모드 (AI 모델: {model}, 누적 {trainer.iterations:,}회 학습)")
    print("액션: f=폴드 c=체크/콜 h=하프팟 p=팟 a=올인, q=종료\n")
    total, hand_no = 0, 0
    try:
        while True:
            hand_no += 1
            me = hand_no % 2
            state = new_hand(new_deck(rng), trainer.stack)
            coach_view.new_hand()
            opponent.new_hand()
            print(f"===== 핸드 #{hand_no} | 당신은 {'버튼(SB)' if me == 0 else '빅 블라인드'} | 누적 {total:+}칩 =====")
            print(f"내 카드: {show(state.hole[me])}")
            street = -1
            while not state.is_terminal():
                if state.street != street:
                    street = state.street
                    if street > 0:
                        print(f"--- {STREET_NAMES[street]}: {show(state.visible_board())} | 팟 {state.pot}")
                acts = state.legal_actions()
                if state.to_act != me:
                    a = opponent.act(state)
                    print(f"AI: {action_word(state, a)}")
                    state = state.apply(a)
                    continue

                _, probs = coach_view.strategy(state)
                info = analyze(state.hole[me], state.visible_board())
                if args.hint:
                    for line in explain(state, info, acts, probs):
                        print("  💡 " + line)
                opts = "  ".join(f"[{a}] {action_word(state, a)}" for a in acts)
                while True:
                    s = input(f"팟 {state.pot}, 내 남은 칩 {state.remaining(me)}\n{opts}\n선택: ").strip().lower()
                    if s == "q":
                        raise KeyboardInterrupt
                    if KEYS.get(s) in acts:
                        a = KEYS[s]
                        break
                g = grade(acts, probs, a)
                print(f"\n{MARK[g.label]} {g.label} ({g.score}점) - 나: {action_word(state, a)} / AI 최선: {action_word(state, g.best_action)} {g.best_prob:.0%}")
                if not args.hint or g.label == MISTAKE:
                    for line in explain(state, info, acts, probs):
                        print("   " + line)
                print()
                situation = "체크 상황" if state.to_call() == 0 else f"{state.to_call()}칩 콜 상황"
                session.add(Decision(hand_no, STREET_NAMES[state.street], show(state.hole[me]),
                                     show(state.visible_board()), situation, action_word(state, a),
                                     action_word(state, g.best_action), g.label, g.score))
                state = state.apply(a)

            result = state.payoff(me)
            if state.folded < 0:
                print(f"보드: {show(state.board)}")
                print(f"AI 카드: {show(state.hole[1 - me])} ({hand_name(list(state.hole[1 - me]) + list(state.board))})")
                print(f"내 카드: {show(state.hole[me])} ({hand_name(list(state.hole[me]) + list(state.board))})")
            total += result
            print(f"결과: {result:+}칩\n")
    except (KeyboardInterrupt, EOFError):
        pass

    print("\n===== 연습 결과 =====")
    print(f"손익: {total:+}칩 ({total / BIG_BLIND:+.1f}BB, {hand_no - 1}핸드)")
    for line in session.summary():
        print(line)
    if session.decisions:
        Path("practice_logs").mkdir(exist_ok=True)
        p = Path("practice_logs") / time.strftime("%Y%m%d-%H%M%S.json")
        p.write_text(json.dumps([asdict(d) for d in session.decisions], ensure_ascii=False, indent=1), encoding="utf-8")
        print(f"기록 저장: {p}")


if __name__ == "__main__":
    main()
