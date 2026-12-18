"""학습된 모델 실력 확인: python evaluate.py --hands 5000"""
import argparse

from poker_ai.baselines import CallingStation, FoldBot, RandomBot
from poker_ai.cfr import Trainer, default_model
from poker_ai.evaluate import play_match


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--model", "-m", default=None, help="기본: models/bot.json.gz(Rust) 또는 models/bot.pkl.gz")
    ap.add_argument("--hands", type=int, default=5000)
    args = ap.parse_args()
    args.model = args.model or default_model()
    trainer = Trainer.load(args.model, seed=0)
    print(f"모델: {args.model} (누적 {trainer.iterations:,}회 학습)")
    for name, opp in [("랜덤 봇", RandomBot(1)), ("콜만 하는 봇", CallingStation()), ("폴드만 하는 봇", FoldBot())]:
        r = play_match(trainer, opp, hands=args.hands, seed=42)
        print(f"  vs {name}: {r['bb_per_100']:+8.1f} BB/100핸드  (학습된 상황 적중률 {r['coverage']:.0%})")


if __name__ == "__main__":
    main()
