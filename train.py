"""AI 학습 스크립트.

예시:
    python train.py --iterations 100000            # 학습 (models/bot.pkl.gz 에 저장)
    python train.py --iterations 100000            # 다시 실행하면 이어서 학습
    python train.py --iterations 50000 --fresh     # 처음부터 새로 학습
Ctrl+C로 멈춰도 그때까지 학습한 내용이 저장된다.
"""
import argparse
import time
from pathlib import Path

from poker_ai.cfr import Trainer
from poker_ai.evaluate import play_match
from poker_ai.baselines import CallingStation


def main():
    ap = argparse.ArgumentParser(description="포커 AI 학습 (MCCFR)")
    ap.add_argument("--iterations", "-n", type=int, default=20000, help="이번에 돌릴 반복 횟수")
    ap.add_argument("--model", "-m", default="models/bot.pkl.gz", help="모델 파일 경로")
    ap.add_argument("--fresh", action="store_true", help="기존 모델 무시하고 처음부터")
    ap.add_argument("--save-every", type=int, default=5000, help="N회마다 중간 저장")
    ap.add_argument("--eval-every", type=int, default=0, help="N회마다 기준 봇과 대결해 실력 확인 (0=끔)")
    ap.add_argument("--equity-samples", type=int, default=60, help="승률 추정 샘플 수 (높을수록 정확, 느림)")
    ap.add_argument("--seed", type=int, default=None)
    args = ap.parse_args()

    path = Path(args.model)
    if path.exists() and not args.fresh:
        trainer = Trainer.load(path, seed=args.seed)
        print(f"기존 모델 불러옴: {path} (누적 {trainer.iterations:,}회, 상황 {len(trainer.table):,}개)")
    else:
        trainer = Trainer(equity_samples=args.equity_samples, seed=args.seed)
        print("새 모델로 학습 시작")

    start, t0 = trainer.iterations, time.time()
    target = start + args.iterations
    try:
        while trainer.iterations < target:
            trainer.iterate()
            done = trainer.iterations - start
            if done % 500 == 0 or trainer.iterations == target:
                speed = done / max(time.time() - t0, 1e-9)
                left = (target - trainer.iterations) / max(speed, 1e-9)
                print(f"\r{trainer.iterations:,}/{target:,}회 | {speed:,.0f}회/초 | "
                      f"상황 {len(trainer.table):,}개 | 남은 시간 {left / 60:,.1f}분", end="", flush=True)
            if args.save_every and done % args.save_every == 0:
                trainer.save(path)
            if args.eval_every and done % args.eval_every == 0:
                r = play_match(trainer, CallingStation(), hands=2000, seed=0)
                print(f"\n  [평가] 콜만 하는 봇 상대로 {r['bb_per_100']:+.1f} BB/100핸드")
    except KeyboardInterrupt:
        print("\n중단됨, 저장 중...")
    trainer.save(path)
    print(f"\n저장 완료: {path} (누적 {trainer.iterations:,}회)")


if __name__ == "__main__":
    main()
