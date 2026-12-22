"""모든 사이트 어댑터가 같이 쓰는 엔진 연결부.

poker-bot 프로그램(Rust)을 하나 띄워 두고 한 줄 JSON으로 묻고 답을 받는다.
요청 형식 (칩 단위, 사이트 그대로):
  hole "AsKd", board "Qh7c2d", sb, bb, stacks [버튼, BB] (핸드 시작 때), me (0 = 버튼, 1 = BB),
  actions [{kind: fold|check|call|raise|allin, to: 이번 스트리트 총 베팅액}], hand_id, time_ms
"""
import json
import os
import subprocess
import threading

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))


class Engine:
    def __init__(self, bot=None, blueprint=None, config=None):
        bot = bot or os.path.join(ROOT, "solver/target/release/poker-bot")
        blueprint = blueprint or os.environ.get("POKER_BLUEPRINT") or os.path.join(ROOT, "models/blueprint.json.gz")
        cmd = [bot, "--blueprint", blueprint] + (["--config", config] if config else [])
        self.p = subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1)
        self.lock = threading.Lock()

    def decide(self, req):
        with self.lock:
            self.p.stdin.write(json.dumps(req) + "\n")
            self.p.stdin.flush()
            line = self.p.stdout.readline()
        if not line:
            raise RuntimeError("엔진이 종료됨")
        return json.loads(line)

    def close(self):
        try:
            self.p.stdin.close()
            self.p.wait(timeout=5)
        except Exception:
            self.p.kill()
