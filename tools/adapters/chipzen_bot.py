"""Chipzen(chipzen.ai) 원격 봇 어댑터. 공식 SDK(pip install chipzen-bot)의 Bot을 감싼다.

실행 (토큰과 bot_id는 chipzen.toml 또는 인자로):
  chipzen run-external tools/adapters/chipzen_bot.py
또는
  python3 tools/adapters/chipzen_bot.py --bot-id <uuid> --token cz_extbot_...

헤즈업 노리밋만 엔진으로 친다. 3명 이상 테이블이면 체크/폴드만 한다.
"""
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from engine import Engine  # noqa: E402

from chipzen import Action, Bot  # noqa: E402

_ENGINE = None


def engine():
    global _ENGINE
    if _ENGINE is None:
        _ENGINE = Engine(config=os.environ.get("POKER_BOT_CONFIG"))
    return _ENGINE


class GtoBot(Bot):
    def __init__(self):
        super().__init__()
        self.cfg = {}
        self.timeout_ms = 5000
        self.hand_stacks = None
        self.dealer = None
        self.match_id = str(time.time())

    def on_match_start(self, match_info):
        self.cfg = match_info.get("game_config", {}) or {}
        self.timeout_ms = int(match_info.get("turn_timeout_ms") or 5000)
        self.match_id = str(match_info.get("match_id", self.match_id))

    def on_round_start(self, message):
        st = message.get("state", {}) or {}
        self.hand_stacks = st.get("stacks")
        self.dealer = st.get("dealer_seat")
        super().on_round_start(message)

    def decide(self, state):
        valid = set(state.valid_actions)
        safe = Action.check() if "check" in valid else Action.fold()
        n_players = len(state.opponent_stacks) + 1
        if n_players != 2 or self.hand_stacks is None:
            return safe
        me_seat = state.your_seat
        opp_seat = [s for s in range(len(self.hand_stacks)) if s != me_seat and self.hand_stacks[s] > 0]
        if len(opp_seat) != 1:
            return safe
        opp = opp_seat[0]
        dealer = self.dealer if self.dealer is not None else state.dealer_seat
        me = 0 if me_seat == dealer else 1
        btn, bb_seat = (me_seat, opp) if me == 0 else (opp, me_seat)
        acts = []
        for a in state.action_history:
            k = a["action"]
            if k.startswith("post_"):
                continue
            if k == "raise":
                acts.append({"kind": "raise", "to": float(a["amount"])})
            elif k in ("fold", "check", "call"):
                acts.append({"kind": k, "to": 0.0})
        req = {
            "hole": "".join(str(c) for c in state.hole_cards),
            "board": "".join(str(c) for c in state.board),
            "sb": float(self.cfg.get("small_blind", 1)),
            "bb": float(self.cfg.get("big_blind", 2)),
            "stacks": [float(self.hand_stacks[btn]), float(self.hand_stacks[bb_seat])],
            "me": me,
            "actions": acts,
            "hand_id": f"{self.match_id}_{state.hand_number}",
            # 네트워크와 SDK 지연을 빼고 쓴다
            "time_ms": max(500, self.timeout_ms - 1500),
        }
        try:
            r = engine().decide(req)
        except Exception as e:  # 엔진이 죽어도 패를 버리지 않게
            print("엔진 오류:", e, file=sys.stderr)
            return safe
        k = r.get("kind")
        if k == "fold":
            return safe if "check" in valid else Action.fold()
        if k == "check":
            return Action.check() if "check" in valid else Action.call()
        if k == "call":
            return Action.call() if "call" in valid else Action.check()
        if k in ("raise", "allin"):
            if "raise" not in valid:
                return Action.call() if "call" in valid else Action.check()
            if k == "allin":
                return Action.all_in()
            lo = min(state.min_raise, state.max_raise)
            amt = int(round(max(lo, min(state.max_raise, r.get("to", lo)))))
            return Action.raise_to(amt)
        return safe


if __name__ == "__main__":
    import argparse
    import asyncio

    from chipzen import run_external_bot

    ap = argparse.ArgumentParser()
    ap.add_argument("--bot-id", required=True)
    ap.add_argument("--token", default=os.environ.get("CHIPZEN_TOKEN"))
    a = ap.parse_args()
    asyncio.run(run_external_bot(GtoBot, bot_id=a.bot_id, env="prod", token=a.token))
