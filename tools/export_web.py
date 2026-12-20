"""웹사이트용 데이터 만들기: spots/solutions/*.json.gz + 프리플랍 차트 → web/data/*.json"""
import gzip
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


MIN_REACH = 0.03  # 레인지의 3% 미만만 도착하는 노드는 연습/스터디에서 뺀다


def walk(node, reach, out):
    """reach = [OOP {핸드: 비중}, IP {핸드: 비중}]. 노드마다 (노드, 그때의 reach) 모으기"""
    out.append((node, reach))
    p = 0 if node["player"] == "OOP" else 1
    for child in node["children"]:
        # 덤프에는 액션 노드인 자식만 있어서 순서가 액션 순서와 다를 수 있다
        ai = node["actions"].index(child["path"][-1])
        nr = [reach[0], reach[1]]
        nr[p] = {h["hand"]: h["weight"] * h["strategy"][ai] for h in node["hands"]}
        walk(child, nr, out)


def export_node(node, reach, init):
    p = 0 if node["player"] == "OOP" else 1
    n = {k: node[k] for k in ("path", "player", "pot", "actions")}
    n["summary"] = [round(x, 4) for x in node["summary"]]
    n["hands"] = [[h["hand"], round(h["weight"], 4), h["strategy"], h.get("ev", [])] for h in node["hands"]]
    n["opp"] = [[k, round(v, 4)] for k, v in reach[1 - p].items() if v > 1e-4]
    n["reach"] = round(sum(reach[0].values()) / init[0] * sum(reach[1].values()) / init[1], 4)
    return n


def main():
    import sys
    src = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "spots/solutions"
    dst = Path(sys.argv[2]) if len(sys.argv) > 2 else ROOT / "web/data"
    spots = []
    for p in sorted(src.glob("*.json.gz")):
        with gzip.open(p, "rt", encoding="utf-8") as f:
            d = json.load(f)
        root = d["tree"]
        # 처음 레인지: 루트(OOP) 핸드 비중, IP는 체크 노드 핸드 비중
        init = [{h["hand"]: h["weight"] for h in root["hands"]},
                {h["hand"]: h["weight"] for h in root["children"][0]["hands"]}]
        tot = [sum(init[0].values()), sum(init[1].values())]
        found = []
        walk(root, init, found)
        nodes = []
        for node, reach in found:
            # 이 노드에 올 확률 (두 사람 레인지가 남은 비율의 곱)
            share = sum(reach[0].values()) / tot[0] * sum(reach[1].values()) / tot[1]
            if share < MIN_REACH:
                continue
            nodes.append(export_node(node, reach, tot))
        spots.append({
            "board": d["board"].replace(" ", ""),
            "desc": d["description"],
            "name": d["spot"]["name"],
            "oop": d["spot"]["oop"],
            "ip": d["spot"]["ip"],
            "pot": d["spot"]["pot"],
            "stack": d["spot"]["stack"],
            "expl": round(d["exploitability_pct_pot"], 2),
            "nodes": nodes,
        })
    # solve_spots.py 의 보드 순서대로
    sys.path.insert(0, str(ROOT / "tools"))
    from solve_spots import FLOPS
    order = {b: i for i, b in enumerate(FLOPS)}
    spots.sort(key=lambda s: order.get(s["board"], 999))
    (dst / "spots.json").write_text(json.dumps(spots, ensure_ascii=False, separators=(",", ":")), encoding="utf-8")
    chart = json.loads((ROOT / "poker_ai/data/preflop_6max.json").read_text(encoding="utf-8"))
    eq = json.loads((ROOT / "poker_ai/data/preflop_equity.json").read_text(encoding="utf-8"))
    (dst / "preflop.json").write_text(json.dumps({"chart": chart, "equity": eq}, ensure_ascii=False), encoding="utf-8")
    print("spots", len(spots), (dst / "spots.json").stat().st_size // 1024, "KB")


if __name__ == "__main__":
    main()
