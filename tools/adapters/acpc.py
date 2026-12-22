#!/usr/bin/env python3
"""ACPC(연례 컴퓨터 포커 대회) 딜러 프로토콜 어댑터. 헤즈업 노리밋 (reverse blinds) 전용.

python3 tools/adapters/acpc.py <호스트> <포트> [--sb 50 --bb 100 --stack 20000]

딜러가 보내는 줄: MATCHSTATE:<자리>:<핸드번호>:<베팅>:<카드>
  자리 0 = BB(포스트플랍 먼저), 자리 1 = SB/버튼(프리플랍 먼저)
  베팅: c 체크/콜, f 폴드, rN = 이 핸드에 총 N까지 넣는 레이즈, / = 다음 스트리트
  카드: "AhKd|/2c3d4h/5s/6d" (자리 순서, 남의 카드는 빈칸)
답: 받은 줄 + ":" + 액션 (예 ":r600", ":c", ":f")
"""
import argparse
import os
import socket
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from engine import Engine  # noqa: E402


def parse(betting, sb, bb, stack):
    """베팅 문자열 → (우리 형식 액션 목록, 다음 차례 자리(버튼 기준 0/1, 끝났으면 None), 체크 가능 여부)."""
    acts = []
    committed = [sb, bb]  # [버튼, BB] 핸드 총 투입
    street_start = [0, 0]
    p = 0  # 프리플랍은 버튼부터
    streets = betting.split("/")
    folded = False
    for si, sstr in enumerate(streets):
        if si > 0:
            street_start = committed[:]
            p = 1  # 포스트플랍은 BB부터
        i = 0
        while i < len(sstr):
            c = sstr[i]
            o = 1 - p
            if c == "c":
                committed[p] = max(committed[p], committed[o])
                acts.append({"kind": "call", "to": 0})
                i += 1
            elif c == "f":
                acts.append({"kind": "fold", "to": 0})
                folded = True
                i += 1
            elif c == "r":
                j = i + 1
                while j < len(sstr) and sstr[j].isdigit():
                    j += 1
                total = int(sstr[i + 1 : j])
                committed[p] = total
                to = total - street_start[p]
                acts.append({"kind": "allin" if total >= stack else "raise", "to": float(to)})
                i = j
            else:
                raise ValueError(f"모르는 베팅 문자 {c!r}: {betting}")
            p = 1 - p
    # 엔진의 Real은 call/check를 금액으로 알아서 구분하므로 "call"로 보내도 된다
    if folded:
        return acts, None
    return acts, p


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("host")
    ap.add_argument("port", type=int)
    ap.add_argument("--sb", type=int, default=50)
    ap.add_argument("--bb", type=int, default=100)
    ap.add_argument("--stack", type=int, default=20000)
    ap.add_argument("--time-ms", type=int, default=7000, help="결정당 쓸 시간")
    ap.add_argument("--config")
    a = ap.parse_args()
    eng = Engine(config=a.config)
    sock = socket.create_connection((a.host, a.port))
    sock.sendall(b"VERSION:2.0.0\r\n")
    f = sock.makefile("r", newline="")
    for line in f:
        line = line.strip()
        if not line.startswith("MATCHSTATE:"):
            continue
        _, pos, hand_no, betting, cards = line.split(":", 4)
        pos = int(pos)
        me = 0 if pos == 1 else 1  # 자리 1 = 버튼
        holes, *boards = cards.split("/")
        hole = holes.split("|")[pos]
        board = "".join(boards)
        acts, to_act = parse(betting, a.sb, a.bb, a.stack)
        n_street = betting.count("/")
        # 스트리트가 막 끝났는데 다음 카드가 아직 안 왔거나, 핸드가 끝났으면 넘어간다
        if to_act is None or to_act != me or len(boards) < n_street:
            continue
        req = {
            "hole": hole, "board": board, "sb": a.sb, "bb": a.bb,
            "stacks": [a.stack, a.stack], "me": me, "actions": acts,
            "hand_id": f"acpc{hand_no}", "time_ms": a.time_ms,
        }
        try:
            r = eng.decide(req)
        except Exception as e:
            print("엔진 오류:", e, file=sys.stderr)
            r = {"kind": "call"}
        k = r.get("kind")
        if k == "fold":
            act = "f"
        elif k in ("raise", "allin"):
            # 엔진은 이번 스트리트 총액, ACPC는 핸드 총액
            base = start_commit("/".join(betting.split("/")[:-1]), a.sb, a.bb, a.stack)[me] if n_street > 0 else 0
            total = int(round(base + r["to"])) if k == "raise" else a.stack
            act = f"r{min(total, a.stack)}"
        else:
            act = "c"
        sock.sendall(f"{line}:{act}\r\n".encode())


def start_commit(betting, sb, bb, stack):
    """betting 끝 시점의 두 자리 총 투입 (버튼, BB). 스트리트가 끝난 상태라 두 값이 같다."""
    committed = [sb, bb]
    p = 0
    for si, sstr in enumerate(betting.split("/")):
        if si > 0:
            p = 1
        i = 0
        while i < len(sstr):
            c = sstr[i]
            if c == "c":
                committed[p] = max(committed)
                i += 1
            elif c == "r":
                j = i + 1
                while j < len(sstr) and sstr[j].isdigit():
                    j += 1
                committed[p] = int(sstr[i + 1 : j])
                i = j
            else:
                i += 1
            p = 1 - p
    return committed


if __name__ == "__main__":
    main()
