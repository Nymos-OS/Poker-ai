"""웹사이트용 데이터 만들기: spots/solutions/*.json.gz + 프리플랍 차트 → web/data/*.json"""
import gzip
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def strip(node):
    return {k: node[k] for k in ("path", "player", "pot", "actions", "summary")}


def weighted(hands, pick=None):
    """[[hand, weight]], pick = 액션 인덱스면 그 액션 확률로 가중"""
    out = []
    for h in hands:
        w = h["weight"] * (h["strategy"][pick] if pick is not None else 1.0)
        if w > 1e-4:
            out.append([h["hand"], round(w, 4)])
    return out


def main():
    spots = []
    for p in sorted((ROOT / "spots/solutions").glob("*.json.gz")):
        with gzip.open(p, "rt", encoding="utf-8") as f:
            d = json.load(f)
        root = d["tree"]
        check = next(c for c in root["children"] if c["path"] == ["체크"])
        ci = root["actions"].index("체크")
        nodes = []
        # BB 첫 액션: 상대(BTN)는 처음 레인지 그대로 → 체크 노드의 IP 핸드 비중
        n = strip(root)
        n["hands"] = [[h["hand"], h["weight"], h["strategy"]] for h in root["hands"]]
        n["opp"] = weighted(check["hands"])
        nodes.append(n)
        # BB 체크 후 BTN
        n = strip(check)
        n["hands"] = [[h["hand"], h["weight"], h["strategy"]] for h in check["hands"]]
        n["opp"] = weighted(root["hands"], ci)
        nodes.append(n)
        # BB 체크 → BTN 베팅 후 BB
        for bi, g in enumerate(check["children"]):
            if g["path"][-1].startswith("베팅"):
                n = strip(g)
                n["hands"] = [[h["hand"], h["weight"], h["strategy"]] for h in g["hands"]]
                n["opp"] = weighted(check["hands"], check["actions"].index(g["path"][-1]))
                nodes.append(n)
        spots.append({
            "board": d["board"].replace(" ", ""),
            "desc": d["description"],
            "name": d["spot"]["name"],
            "oop": d["spot"]["oop"],
            "ip": d["spot"]["ip"],
            "expl": round(d["exploitability_pct_pot"], 2),
            "nodes": nodes,
        })
    (ROOT / "web/data/spots.json").write_text(json.dumps(spots, ensure_ascii=False, separators=(",", ":")), encoding="utf-8")
    chart = json.loads((ROOT / "poker_ai/data/preflop_6max.json").read_text(encoding="utf-8"))
    eq = json.loads((ROOT / "poker_ai/data/preflop_equity.json").read_text(encoding="utf-8"))
    (ROOT / "web/data/preflop.json").write_text(json.dumps({"chart": chart, "equity": eq}, ensure_ascii=False), encoding="utf-8")
    print("spots", len(spots), (ROOT / "web/data/spots.json").stat().st_size // 1024, "KB")


if __name__ == "__main__":
    main()
