"""레인지 문자열 파서 (Rust solver/src/range.rs 와 같은 문법).

예: "AA,QQ+,AKs,ATs+,A5s-A2s,22-55,AQo:0.5,KQ"
"""
from __future__ import annotations

from .cards import RANKS


def _cls(r1: int, r2: int, kind: str) -> list[str]:
    a, b = RANKS[r1], RANKS[r2]
    if r1 == r2:
        return [a + b]
    if kind == "s":
        return [a + b + "s"]
    if kind == "o":
        return [a + b + "o"]
    return [a + b + "s", a + b + "o"]


def _parse(t: str):
    a, b = RANKS.index(t[0].upper()), RANKS.index(t[1].upper())
    k = t[2].lower() if len(t) > 2 else ""
    return max(a, b), min(a, b), k


def parse_classes(text: str) -> dict[str, float]:
    """레인지를 {핸드 종류: 비중} 으로. (예: {'AKs': 1.0, 'AQo': 0.5})"""
    out: dict[str, float] = {}
    for raw in text.split(","):
        raw = raw.strip()
        if not raw:
            continue
        tok, _, w = raw.partition(":")
        w = float(w) if w else 1.0
        names: list[str] = []
        if tok.endswith("+"):
            r1, r2, k = _parse(tok[:-1])
            if r1 == r2:
                for r in range(r1, 13):
                    names += _cls(r, r, "")
            else:
                for r in range(r2, r1):
                    names += _cls(r1, r, k)
        elif "-" in tok:
            lo, hi = tok.split("-")
            a1, a2, k = _parse(lo)
            b1, b2, _ = _parse(hi)
            if a1 == a2:
                for r in range(min(a1, b1), max(a1, b1) + 1):
                    names += _cls(r, r, "")
            else:
                for r in range(min(a2, b2), max(a2, b2) + 1):
                    names += _cls(a1, r, k)
        else:
            r1, r2, k = _parse(tok)
            names += _cls(r1, r2, k)
        for n in names:
            out[n] = w
    return out


def class_combos(name: str) -> int:
    return 6 if len(name) == 2 else 4 if name.endswith("s") else 12


def range_percent(classes: dict[str, float]) -> float:
    return sum(class_combos(n) * w for n, w in classes.items()) / 1326


ALL_CLASSES = sorted({c for r1 in range(13) for r2 in range(r1 + 1) for c in _cls(r1, r2, "")},
                     key=lambda x: (-RANKS.index(x[0]), -RANKS.index(x[1]), x[2:] if len(x) > 2 else ""))
