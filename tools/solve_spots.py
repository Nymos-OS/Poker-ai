"""플랍 연습용 스팟을 솔버로 미리 풀어 spots/solutions/ 에 저장.

    python tools/solve_spots.py                 # 아직 안 푼 플랍만
    python tools/solve_spots.py --iters 300     # 반복 수 조절
"""
import argparse
import gzip
import json
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CHART = json.loads((ROOT / "poker_ai/data/preflop_6max.json").read_text(encoding="utf-8"))
EXE = ROOT / "solver/target/release/gto-solver"

# 보드 성격이 다양하게: 하이카드 건조, 연결 투톤, 페어, 모노톤, 낮은 보드
FLOPS = {
    "Ks7d2c": "K 하이 건조한 보드",
    "As8d3c": "A 하이 건조한 보드",
    "Th9h7c": "연결되고 투톤인 젖은 보드",
    "8s8d4c": "페어 보드",
    "Qh6h2h": "모노톤 보드",
    "5c4d2s": "낮고 연결된 보드",
    "Jd8c3s": "J 하이 중간 보드",
    "9s8c6d": "중간 카드 연결 보드",
    "KdQs4h": "브로드웨이 두 장 보드",
    "Ac7c4d": "A 하이 투톤 보드",
    "KsKd6c": "높은 페어 보드",
    "9h5c2s": "낮고 건조한 보드",
    "AdQh6c": "A Q 하이 보드",
    "7c6c3d": "낮고 연결된 투톤 보드",
    "QsJc9d": "높고 연결된 보드",
    "3s3c9d": "낮은 페어 보드",
}

SPOT = {
    "name": "BTN vs BB 싱글 레이즈드 팟",
    "oop": "BB",
    "ip": "BTN",
    "oop_range": CHART["bb_vs_btn"]["call"],
    "ip_range": CHART["open"]["BTN"],
    "pot": 5.5,
    "stack": 97.5,
    "sizes": [
        {"bet": [0.33, 0.75], "raise": [0.6]},
        {"bet": [0.75], "raise": [0.6]},
        {"bet": [0.75], "raise": [0.6]},
    ],
    "max_raises": 2,
}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--iters", type=int, default=200)
    ap.add_argument("--check", type=int, default=20, help="착취도 확인 간격 (반복)")
    ap.add_argument("--target", type=float, default=1.0, help="착취도 목표 (팟 대비 %%)")
    ap.add_argument("--only", nargs="*", help="이 플랍만")
    ap.add_argument("--force", action="store_true", help="이미 푼 것도 다시 풀기")
    args = ap.parse_args()
    out_dir = ROOT / "spots/solutions"
    out_dir.mkdir(parents=True, exist_ok=True)
    exe = EXE.with_suffix(".exe") if sys.platform == "win32" else EXE
    for flop, desc in FLOPS.items():
        if args.only and flop not in args.only:
            continue
        out = out_dir / f"btn_bb_srp_{flop}.json.gz"
        if out.exists() and not args.force:
            print(f"{flop}: 이미 있음, 건너뜀")
            continue
        cfg = dict(SPOT, board=flop, max_iterations=args.iters, target_exploitability=args.target, dump_depth=4,
                   compress=True, check_every=args.check)
        cfg = {k: v for k, v in cfg.items() if k not in ("name", "oop", "ip")}
        with tempfile.TemporaryDirectory() as td:
            cp, rp = Path(td) / "c.json", Path(td) / "r.json"
            cp.write_text(json.dumps(cfg), encoding="utf-8")
            print(f"{flop} ({desc}) 푸는 중...", flush=True)
            subprocess.run([str(exe), str(cp), str(rp)], check=True)
            res = json.loads(rp.read_text(encoding="utf-8"))
        res["spot"] = {k: SPOT[k] for k in ("name", "oop", "ip", "pot", "stack")}
        res["description"] = desc
        with gzip.open(out, "wt", encoding="utf-8") as f:
            json.dump(res, f, ensure_ascii=False)
        print(f"  저장: {out.name} (착취도 {res['exploitability_pct_pot']:.2f}% 팟)")


if __name__ == "__main__":
    main()
