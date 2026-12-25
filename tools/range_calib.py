#!/usr/bin/env python3
"""쇼다운에서 상대의 실제 패가 엔진이 추정한 상대 레인지에서 얼마나 그럴듯했는지.

python3 tools/range_calib.py /tmp/slumloop_3.jsonl [...]
(각 기록 옆의 .ranges 파일을 같이 읽는다)

값 = 실제 패 비중 / 레인지 평균 비중. 1 근처면 평범, 0.1 아래면 '거의 없다고 본 패'.
모델이 맞다면 이 값들의 평균은 대략 1보다 크고, 0.1 아래 비율은 작아야 한다.
"""
import json
import sys


def key(a, b):
    return {a + b, b + a}


def main():
    rows = []
    for path in sys.argv[1:]:
        ranges = {}
        try:
            for l in open(path + ".ranges"):
                r = json.loads(l)
                ranges[(r["hand"], r["street"])] = dict(r["opp"])
        except FileNotFoundError:
            continue
        for l in open(path):
            e = json.loads(l)
            if "winnings" not in e or not e.get("bot_hole"):
                continue
            h = e["bot_hole"]
            for street in (2, 3):
                rg = ranges.get((e["hand"], street))
                if not rg:
                    continue
                w = next((rg[k] for k in key(h[0], h[1]) if k in rg), 0.0)
                tot = sum(rg.values())
                mean = tot / len(rg)
                rows.append((street, w / mean if mean > 0 else 0))
    for street in (2, 3):
        xs = [x for s, x in rows if s == street]
        if not xs:
            continue
        low = sum(1 for x in xs if x < 0.1) / len(xs)
        zero = sum(1 for x in xs if x == 0) / len(xs)
        print(f"{['', '', '턴', '리버'][street]}: {len(xs)}판, 평균 {sum(xs)/len(xs):.2f}, 0.1 미만 {low:.0%}, 레인지에 아예 없음 {zero:.0%}")


if __name__ == "__main__":
    main()
