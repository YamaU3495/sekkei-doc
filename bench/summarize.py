"""比較測定の結果（bench/results/*.jsonl）を表にまとめ、同じ名前の .md に書き出す。
使い方: python bench/summarize.py bench/results/<run>.jsonl
"""

import json
import statistics
import sys
from pathlib import Path

LABEL = {"com": "Excel（COM）", "python": "Excel（Python / openpyxl）", "json": "本ツール（設計書JSON）"}


def med(xs):
    xs = [x for x in xs if x is not None]
    return statistics.median(xs) if xs else None


def fmt(x, nd=1):
    return "-" if x is None else f"{x:,.{nd}f}"


def main(path: Path):
    recs = [json.loads(l) for l in path.read_text(encoding="utf-8-sig").splitlines() if l.strip()]
    conds = [c for c in ["com", "python", "json"] if any(r["condition"] == c for r in recs)]
    lines = [f"# 比較測定の結果（{recs[0]['run'] if recs else ''}）", "",
             "モデル：Claude Sonnet・effort medium。各値は中央値（かっこ内は最小〜最大）。", "",
             "| 方式 | 回数 | 所要時間（秒） | ターン数 | 出力トークン | 費用（USD） | 正しく直せた指摘 | 壊れなし |",
             "|---|---|---|---|---|---|---|---|"]
    for c in conds:
        rs = [r for r in recs if r["condition"] == c]
        wall = [r["wall_s"] for r in rs]
        turns = [r.get("num_turns") for r in rs]
        out = [r.get("output_tokens") for r in rs]
        cost = [r.get("cost_usd") for r in rs]
        score = [r.get("score") for r in rs]
        intact = sum(1 for r in rs if r.get("intact"))
        rng = lambda xs, nd=1: f"（{fmt(min(x for x in xs if x is not None), nd)}〜{fmt(max(x for x in xs if x is not None), nd)}）" if any(x is not None for x in xs) else ""
        lines.append(
            f"| {LABEL[c]} | {len(rs)} | {fmt(med(wall))} {rng(wall)} | {fmt(med(turns), 0)} | {fmt(med(out), 0)} | {fmt(med(cost), 3)} | "
            f"{fmt(med(score), 1)} / 6 {rng(score, 0)} | {intact} / {len(rs)} |"
        )
    lines += ["", "## 各回の内訳", "", "| 方式 | 回 | 所要時間（秒） | ターン数 | 正解 | 落とした指摘 |", "|---|---|---|---|---|---|"]
    for r in recs:
        missed = [str(i["id"]) for i in (r.get("items") or []) if not i["ok"]]
        lines.append(f"| {LABEL[r['condition']]} | {r['rep']} | {r['wall_s']} | {r.get('num_turns')} | {r.get('score')} / 6 | {', '.join(missed) or 'なし'} |")
    out_md = path.with_suffix(".md")
    out_md.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print("\n".join(lines))
    print(f"\n書き出しました: {out_md}")


if __name__ == "__main__":
    main(Path(sys.argv[1]))
