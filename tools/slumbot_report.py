#!/usr/bin/env python3
"""Slumbot 대결 기록 분석. 올인 뒤 남은 카드 운을 빼서(올인 승률로 계산) 오차를 줄인 결과도 보여준다.

python3 tools/slumbot_report.py /tmp/slumbot.jsonl
"""
import itertools
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from poker_ai.cards import evaluate, parse  # noqa: E402

BB, STACK = 100, 20000


def committed(action):
    """액션 문자열 끝 시점 [버튼, BB] 투입액과 올인 여부, 마지막 액션이 끝난 스트리트 수"""
    c = [50, 100]
    street_start = [0, 0]
    p = 0
    for si, s in enumerate(action.split("/")):
        if si > 0:
            street_start = c[:]
            p = 1
        i = 0
        while i < len(s):
            ch = s[i]
            if ch == "c":
                c[p] = max(c)
                i += 1
            elif ch in "kf":
                i += 1
            elif ch == "b":
                j = i + 1
                while j < len(s) and s[j].isdigit():
                    j += 1
                c[p] = street_start[p] + int(s[i + 1 : j])
                i = j
            p = 1 - p
    return c


def allin_equity(h0, h1, board):
    """h0이 이길 확률 (남은 보드 전부 나열)"""
    used = set(h0 + h1 + board)
    deck = [x for x in range(52) if x not in used]
    need = 5 - len(board)
    win = tot = 0
    for extra in itertools.combinations(deck, need):
        b = board + list(extra)
        a, c = evaluate(h0 + b), evaluate(h1 + b)
        win += 1 if a > c else 0.5 if a == c else 0
        tot += 1
    return win / tot


def main():
    path = sys.argv[1] if len(sys.argv) > 1 else "/tmp/slumbot.jsonl"
    rows = [json.loads(l) for l in open(path)]
    first = {}
    for r in rows:
        if "info" in r and r["hand"] not in first:
            first[r["hand"]] = r
    res = []
    for r in rows:
        if "winnings" not in r:
            continue
        w = r["winnings"] or 0
        adj = w
        end = r.get("end") or ""
        f = first.get(r["hand"])
        bot = r.get("bot_hole")
        if f and bot and not end.endswith("f"):
            c = committed(end)
            if max(c) >= STACK and min(c) >= STACK:
                # 올인. 우리 마지막 결정 때 보드(= 올인된 스트리트)를 기준으로 승률 계산
                me = [parse(x) for x in f["hole"]]
                op = [parse(x) for x in bot]
                last = [x for x in rows if x.get("hand") == r["hand"] and "board" in x and x["board"]]
                board = [parse(x) for x in (last[-1]["board"] if last else [])]
                if len(board) < 5:
                    eq = allin_equity(me, op, board)
                    adj = (2 * eq - 1) * STACK
        res.append((w, adj))
    n = len(res)
    if n == 0:
        print("기록 없음")
        return
    for name, k in (("실제 결과", 0), ("올인 운 뺀 결과", 1)):
        xs = [x[k] / BB * 100 for x in res]  # 100판당 BB
        m = sum(xs) / n
        sd = (sum((x - m) ** 2 for x in xs) / max(1, n - 1) / n) ** 0.5
        print(f"{name}: {m:+.1f} BB/100 (95% ±{1.96 * sd:.1f}), {n}판")


if __name__ == "__main__":
    main()
