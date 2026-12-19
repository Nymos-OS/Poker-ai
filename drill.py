"""6인 기준 연습 문제.

    python drill.py preflop      # 포지션별 오픈/BB 디펜스
    python drill.py flop         # 솔버로 푼 BTN vs BB 플랍 스팟
"""
import argparse
import random
import sys

if hasattr(sys.stdout, "reconfigure"):
    sys.stdout.reconfigure(encoding="utf-8")


def preflop(rng):
    from poker_ai.preflop import describe, explain, make_question
    n = correct = 0
    by_pos = {}
    print("프리플랍 연습 (q=종료)\n")
    while True:
        q = make_question(rng)
        print(describe(q))
        opts = "  ".join(f"[{k}] {v}" for k, v in q.options.items())
        s = input(f"{opts}\n선택: ").strip().lower()
        while s not in q.options and s != "q":
            s = input("보기 중에서 골라줘: ").strip().lower()
        if s == "q":
            break
        n += 1
        ok = s == q.answer
        correct += ok
        stat = by_pos.setdefault(q.position, [0, 0])
        stat[0] += ok
        stat[1] += 1
        print(("✅ 정답" if ok else f"❌ 차트는 {q.options[q.answer]}") + f"  ({correct}/{n})")
        for line in explain(q):
            print("   " + line)
        print()
    if n:
        print(f"\n정답률 {correct / n:.0%} ({correct}/{n})")
        print("포지션별: " + ", ".join(f"{p} {a}/{b}" for p, (a, b) in by_pos.items()))


def main():
    ap = argparse.ArgumentParser(description="6인 기준 연습 문제")
    ap.add_argument("mode", choices=["preflop", "flop"])
    ap.add_argument("--seed", type=int, default=None)
    args = ap.parse_args()
    rng = random.Random(args.seed)
    try:
        if args.mode == "preflop":
            preflop(rng)
        else:
            from poker_ai.flop_drill import run
            run(rng)
    except (KeyboardInterrupt, EOFError):
        print()


if __name__ == "__main__":
    main()
