#!/usr/bin/env python3
"""Slumbot(무료 헤즈업 노리밋 AI, slumbot.com)과 우리 봇을 대결시킨다.

python3 tools/slumbot.py --hands 100 [--config bot.json] [--log /tmp/slumbot.jsonl]

Slumbot 규칙: 블라인드 50/100, 스택 20000 (200BB), 매 핸드 스택 리셋.
액션 문자열: k 체크, c 콜, f 폴드, bN = 이번 스트리트 총 N까지 베팅, / = 다음 스트리트.
client_pos 1 = 버튼(SB), 0 = BB.
"""
import argparse, json, subprocess, sys, time, urllib.request

HOST = "https://slumbot.com"
SB, BB, STACK = 50, 100, 20000


def post(path, body, tries=5):
    data = json.dumps(body).encode()
    for i in range(tries):
        try:
            req = urllib.request.Request(HOST + path, data=data, headers={"Content-Type": "application/json"})
            with urllib.request.urlopen(req, timeout=60) as r:
                return json.loads(r.read())
        except Exception as e:  # 네트워크 오류는 잠깐 쉬고 다시
            if i == tries - 1:
                raise
            time.sleep(2 * (i + 1))


def parse(action):
    """Slumbot 액션 문자열 → 우리 형식 액션 목록. 앞 사람부터 순서대로 (프리플랍은 버튼부터)."""
    acts = []
    street_bet = [SB, BB]  # [버튼, BB] 프리플랍
    remaining = [STACK - SB, STACK - BB]
    p = 0  # 0 = 버튼
    i = 0
    while i < len(action):
        c = action[i]
        if c == "/":
            street_bet = [0, 0]
            p = 1  # 포스트플랍은 BB부터
            i += 1
            continue
        o = 1 - p
        if c == "k":
            acts.append({"kind": "check", "to": 0})
            i += 1
        elif c == "c":
            amt = street_bet[o] - street_bet[p]
            remaining[p] -= amt
            street_bet[p] = street_bet[o]
            acts.append({"kind": "call", "to": 0})
            i += 1
        elif c == "f":
            acts.append({"kind": "fold", "to": 0})
            i += 1
        elif c == "b":
            j = i + 1
            while j < len(action) and action[j].isdigit():
                j += 1
            to = int(action[i + 1 : j])
            remaining[p] -= to - street_bet[p]
            street_bet[p] = to
            acts.append({"kind": "allin" if remaining[p] <= 0 else "raise", "to": to})
            i = j
        else:
            raise ValueError(f"모르는 액션 문자: {c} in {action}")
        p = 1 - p
    return acts


def to_incr(reply, legal_check):
    k = reply["kind"]
    if k == "fold":
        return "k" if legal_check else "f"
    if k == "check":
        return "k" if legal_check else "c"
    if k == "call":
        return "c" if not legal_check else "k"
    return "b%d" % round(reply["to"])


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--hands", type=int, default=100)
    ap.add_argument("--config")
    ap.add_argument("--blueprint", default="models/blueprint.json.gz")
    ap.add_argument("--bot", default="solver/target/release/poker-bot")
    ap.add_argument("--log", default="/tmp/slumbot.jsonl")
    ap.add_argument("--token")
    a = ap.parse_args()
    # 진단용: 엔진이 추정한 상대 레인지를 기록과 같은 이름 + .ranges 에 남긴다
    import os
    os.environ.setdefault("BOT_RANGE_LOG", a.log + ".ranges")
    cmd = [a.bot, "--blueprint", a.blueprint] + (["--config", a.config] if a.config else [])
    bot = subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1)
    token = a.token
    total = 0.0
    sq = 0.0
    log = open(a.log, "a")
    t0 = time.time()
    for h in range(a.hands):
        r = post("/api/new_hand", {"token": token} if token else {})
        token = r.get("token", token)
        hand_id = f"s{int(t0)}_{h}"
        while True:
            if "error_msg" in r:
                print("Slumbot 오류:", r["error_msg"], file=sys.stderr)
                break
            if r.get("winnings") is not None:
                break
            action = r["action"]
            me = 0 if r["client_pos"] == 1 else 1
            acts = parse(action)
            req = {
                "hole": "".join(r["hole_cards"]),
                "board": "".join(r.get("board", [])),
                "sb": SB, "bb": BB, "stacks": [STACK, STACK], "me": me,
                "actions": acts, "hand_id": hand_id,
            }
            bot.stdin.write(json.dumps(req) + "\n")
            reply = json.loads(bot.stdout.readline())
            if reply["kind"] == "error":
                print("봇 오류:", reply["info"], req, file=sys.stderr)
            # 체크 가능한지: 프리플랍은 버튼이 림프한 뒤의 BB만, 포스트플랍은 이번 스트리트에 베팅이 없을 때
            street = action.split("/")[-1]
            legal_check = (street == "c" and me == 1) if "/" not in action else ("b" not in street)
            incr = to_incr(reply, legal_check)
            r2 = post("/api/act", {"token": token, "incr": incr})
            if "error_msg" in r2:
                # 금액 문제면 콜/체크로 다시
                print("액션 거부:", incr, r2["error_msg"], action, file=sys.stderr)
                r2 = post("/api/act", {"token": token, "incr": "k" if legal_check else "c"})
            token = r2.get("token", token)
            log.write(json.dumps({"hand": hand_id, "action": action, "hole": r["hole_cards"], "board": r.get("board"), "incr": incr, "info": reply.get("info", "")}, ensure_ascii=False) + "\n")
            r = r2
        w = r.get("winnings", 0) or 0
        total += w
        sq += w * w
        log.write(json.dumps({"hand": hand_id, "end": r.get("action"), "winnings": w, "bot_hole": r.get("bot_hole_cards")}) + "\n")
        log.flush()
        n = h + 1
        mean = total / n
        sd = ((sq / n - mean * mean) / n) ** 0.5 if n > 1 else 0
        if n % 10 == 0 or n == a.hands:
            print(f"{n}판 | {mean / BB * 100:+.1f} BB/100 (±{1.96 * sd / BB * 100:.0f}) | {time.time() - t0:.0f}초", flush=True)


if __name__ == "__main__":
    main()
