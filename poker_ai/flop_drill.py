"""플랍 연습: 솔버로 미리 푼 BTN vs BB 스팟에서 내 선택을 솔버 정답과 비교."""
from __future__ import annotations

import gzip
import json
import random
from pathlib import Path

from .cards import parse, pretty
from .coach import GOOD, MISTAKE, MIXED, analyze, strength_word

SOL_DIR = Path(__file__).resolve().parent.parent / "spots" / "solutions"
MARK = {GOOD: "✅", MIXED: "🟡", MISTAKE: "❌"}


def load_spots() -> list[dict]:
    spots = []
    for p in sorted(SOL_DIR.glob("*.json.gz")):
        with gzip.open(p, "rt", encoding="utf-8") as f:
            spots.append(json.load(f))
    return spots


def decision_nodes(tree: dict) -> list[dict]:
    """연습에 쓸 노드: BB 첫 액션, BB 체크 후 BTN, BB 체크-BTN 베팅 후 BB"""
    out = [tree]
    for c in tree["children"]:
        if c["path"] == ["체크"]:
            out.append(c)
            for g in c["children"]:
                if g["path"][-1].startswith("베팅"):
                    out.append(g)
    return out


def cards_of(hand: str):
    return parse(hand[:2]), parse(hand[2:])


def show_hand(hand: str) -> str:
    return " ".join(pretty(c) for c in cards_of(hand))


def line_text(path: list[str], oop: str, ip: str) -> str:
    if not path:
        return "플랍이 깔렸고 네가 먼저 액션해."
    who = [oop, ip]
    return "지금까지: " + " → ".join(f"{who[i % 2]} {a}" for i, a in enumerate(path))


def grade_solver(probs: list[float], i: int):
    p, best = probs[i], max(probs)
    if p >= 0.35 or p >= best * 0.8:
        label = GOOD
    elif p >= 0.10:
        label = MIXED
    else:
        label = MISTAKE
    return label, round(100 * p / best) if best else 0


def run(rng: random.Random):
    spots = load_spots()
    if not spots:
        print("풀어둔 스팟이 없어. 먼저 python tools/solve_spots.py 를 실행해줘.")
        return
    print(f"플랍 연습: 솔버로 푼 스팟 {len(spots)}개 (q=종료)\n")
    n = total = 0
    mistakes = []
    while True:
        spot = rng.choice(spots)
        meta = spot["spot"]
        nodes = decision_nodes(spot["tree"])
        # BB가 먼저 베팅하는 경우는 거의 없어서(대부분 체크) 적게 출제
        node = rng.choices(nodes, weights=[0.15] + [1.0] * (len(nodes) - 1))[0]
        hands = node["hands"]
        h = rng.choices(hands, weights=[x["weight"] for x in hands])[0]
        me = meta["oop"] if node["player"] == "OOP" else meta["ip"]
        board = tuple(parse(spot["board"].replace(" ", "")[i:i + 2]) for i in range(0, 6, 2))
        print(f"[{meta['name']}] 너는 {me} | 보드 {' '.join(pretty(c) for c in board)} ({spot['description']}) | 팟 {node['pot']:.1f}BB")
        print(line_text(node["path"], meta["oop"], meta["ip"]))
        print(f"내 핸드: {show_hand(h['hand'])}")
        opts = "  ".join(f"[{i + 1}] {a}" for i, a in enumerate(node["actions"]))
        s = input(f"{opts}\n선택: ").strip().lower()
        while s != "q" and not (s.isdigit() and 1 <= int(s) <= len(node["actions"])):
            s = input("번호로 골라줘: ").strip().lower()
        if s == "q":
            break
        i = int(s) - 1
        probs = h["strategy"]
        label, score = grade_solver(probs, i)
        n += 1
        total += score
        best = max(range(len(probs)), key=lambda k: probs[k])
        print(f"\n{MARK[label]} {label} ({score}점) - 나: {node['actions'][i]} / 솔버 최선: {node['actions'][best]} {probs[best]:.0%}")
        info = analyze(cards_of(h["hand"]), board, rng)
        d = (", " + ", ".join(info.draws)) if info.draws else ""
        print(f"   내 핸드: {info.made}{d}. 랜덤 상대 승률 {info.equity:.0%} ({strength_word(info.equity)} 편)")
        print("   이 핸드의 솔버 전략: " + ", ".join(f"{a} {p:.0%}" for a, p in zip(node["actions"], probs) if p >= 0.03))
        print(f"   {me} 레인지 전체로는: " + ", ".join(f"{a} {p:.0%}" for a, p in zip(node["actions"], node["summary"]) if p >= 0.02))
        # 같은 종류(다른 무늬) 핸드는 어떻게 하는지
        same = [x for x in hands if x["hand"][0] + x["hand"][2] == h["hand"][0] + h["hand"][2] and x["hand"] != h["hand"]]
        if same:
            print("   비슷한 핸드: " + " / ".join(
                f"{show_hand(x['hand'])} {node['actions'][max(range(len(x['strategy'])), key=lambda k: x['strategy'][k])]}"
                f" {max(x['strategy']):.0%}" for x in same[:4]))
        if label == MISTAKE:
            mistakes.append(f"{spot['board']} {me} {h['hand']} {line_text(node['path'], meta['oop'], meta['ip'])}: "
                            f"{node['actions'][i]} → 솔버 {node['actions'][best]}")
        print()
    if n:
        print(f"\n평균 {total / n:.0f}점 ({n}문제)")
        if mistakes:
            print("실수:")
            for m in mistakes[:10]:
                print("  " + m)
