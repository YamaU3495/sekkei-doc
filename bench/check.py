"""比較測定の採点：レビュー指摘6件が正しく反映されたかを、xlsx / 設計書JSON の両方で調べる。

使い方: python bench/check.py <SCR-001_ログイン.xlsx または .json>
結果をJSONで標準出力に出す。
"""

import json
import re
import sys
from pathlib import Path

ITEM_ORDER = ["ユーザーID", "パスワード", "ワンタイムパスワード", "ログイン状態を保持", "ログイン", "パスワードを忘れた方"]
HEADERS = ["No", "項目名", "種別", "桁数", "必須", "初期値", "備考"]


def col_index(name: str) -> int:
    n = 0
    for ch in name:
        n = n * 26 + ord(ch) - 64
    return n


def parse_addr(a: str):
    m = re.fullmatch(r"([A-Z]+)(\d+)", a)
    return (int(m.group(2)), col_index(m.group(1))) if m else None


class Grid:
    """シート1枚分：(行, 列) → {"v", "strike", "color", "bg"}。行・列は1始まり"""

    def __init__(self):
        self.cells = {}

    def find(self, pred):
        return sorted(k for k, c in self.cells.items() if c["v"] not in (None, "") and pred(norm(c["v"])))

    def get(self, r, c):
        return self.cells.get((r, c), {"v": None, "strike": False, "color": None, "bg": None})


def norm(v):
    if v is None:
        return ""
    if isinstance(v, float) and v.is_integer():
        v = int(v)
    if hasattr(v, "strftime"):
        return v.strftime("%Y-%m-%d")
    return str(v).strip()


def load_xlsx(path):
    import openpyxl

    wb = openpyxl.load_workbook(path)
    sheets = {}
    for ws in wb.worksheets:
        g = Grid()
        for row in ws.iter_rows():
            for c in row:
                color = None
                try:
                    if c.font and c.font.color is not None and c.font.color.type == "rgb":
                        color = c.font.color.rgb[-6:]
                except Exception:
                    pass
                bg = None
                try:
                    if c.fill and c.fill.fill_type == "solid" and c.fill.fgColor.type == "rgb":
                        bg = c.fill.fgColor.rgb[-6:]
                except Exception:
                    pass
                if c.value is not None or color or bg or (c.font and c.font.strike):
                    g.cells[(c.row, c.column)] = {"v": c.value, "strike": bool(c.font and c.font.strike), "color": color, "bg": bg}
        sheets[ws.title] = g
    return sheets


def load_json(path):
    doc = json.loads(Path(path).read_text(encoding="utf-8-sig"))
    sheets = {}
    for sh in doc["sheets"]:
        styles = sh.get("styles", [])
        g = Grid()
        for a, cell in sh.get("cells", {}).items():
            p = parse_addr(a)
            if not p:
                continue
            v, s = (cell.get("v"), cell.get("s")) if isinstance(cell, dict) else (cell, None)
            st = styles[s] if s is not None and s < len(styles) else {}
            g.cells[p] = {
                "v": v,
                "strike": bool(st.get("strike")),
                "color": (st.get("color") or "").lstrip("#").upper() or None,
                "bg": (st.get("bg") or "").lstrip("#").upper() or None,
            }
        sheets[sh["name"]] = g
    return sheets


def is_red(hex6):
    if not hex6:
        return False
    r, g, b = int(hex6[0:2], 16), int(hex6[2:4], 16), int(hex6[4:6], 16)
    return r >= 0xC0 and g <= 0x40 and b <= 0x40


def num(v):
    try:
        return float(norm(v))
    except ValueError:
        return None


def check(path):
    sheets = load_xlsx(path) if path.suffix.lower() == ".xlsx" else load_json(path)
    items = []

    def item(i, ok, detail=""):
        items.append({"id": i, "ok": bool(ok), "detail": detail})

    items_sheet = sheets.get("画面項目")
    cover = sheets.get("表紙")
    if not items_sheet or not cover:
        return {"file": str(path), "score": 0, "items": [], "error": "シート「画面項目」「表紙」が見つかりません"}

    # 画面項目の表：見出し行と列の位置
    hdr = items_sheet.find(lambda v: v == "項目名")
    hrow = hdr[0][0] if hdr else None
    cols = {}
    if hrow:
        for (r, c), cell in items_sheet.cells.items():
            if r == hrow and norm(cell["v"]) in HEADERS:
                cols[norm(cell["v"])] = c
    rows = {}
    if hrow and "項目名" in cols:
        for (r, c), cell in items_sheet.cells.items():
            if c == cols["項目名"] and r > hrow and norm(cell["v"]):
                rows[norm(cell["v"])] = r

    def at(name, col):
        r = rows.get(name)
        return items_sheet.get(r, cols[col]) if r and col in cols else {"v": None, "strike": False, "color": None, "bg": None}

    # 1. パスワードの桁数
    item(1, num(at("パスワード", "桁数")["v"]) == 128, f"桁数={norm(at('パスワード', '桁数')['v'])}")

    # 2. ログイン状態を保持：取り消し線＋赤字＋備考
    name_cell = at("ログイン状態を保持", "項目名")
    note = norm(at("ログイン状態を保持", "備考")["v"])
    item(2, name_cell["strike"] and is_red(name_cell["color"]) and "廃止" in note,
         f"取り消し線={name_cell['strike']} 色={name_cell['color']} 備考={note}")

    # 3. ワンタイムパスワードの行と No の連番
    otp_ok = False
    detail = "行がありません"
    if "ワンタイムパスワード" in rows and "パスワード" in rows:
        data_rows = sorted(r for r in rows.values())
        below = data_rows.index(rows["パスワード"]) + 1
        is_next = below < len(data_rows) and data_rows[below] == rows["ワンタイムパスワード"]
        kind = norm(at("ワンタイムパスワード", "種別")["v"])
        digits = num(at("ワンタイムパスワード", "桁数")["v"])
        req = norm(at("ワンタイムパスワード", "必須")["v"])
        remark = norm(at("ワンタイムパスワード", "備考")["v"])
        nos = [num(items_sheet.get(r, cols["No"])["v"]) for r in data_rows] if "No" in cols else []
        seq = nos == [float(i) for i in range(1, len(data_rows) + 1)]
        otp_ok = is_next and kind == "テキスト" and digits == 6 and req == "○" and "SMS" in remark and seq
        detail = f"直下={is_next} 種別={kind} 桁数={digits} 必須={req} 備考={remark} No連番={seq}({nos})"
    item(3, otp_ok, detail)

    # 4. 概要の誤字
    summary = cover.find(lambda v: "ユーザーIDとパスワード" in v)
    text = norm(cover.get(*summary[0])["v"]) if summary else ""
    item(4, text.count("認証") >= 2 and "認識" not in text, text.replace("\n", "⏎"))

    # 5. 変更履歴に 1.1 の行
    ok5 = False
    found = ""
    for (r, c) in cover.find(lambda v: v in ("1.1",)):
        row_vals = [norm(cell["v"]) for (rr, _), cell in cover.cells.items() if rr == r]
        joined = " ".join(row_vals)
        found = joined
        if "2026-12-01" in joined.replace("/", "-") and "レビュー指摘対応" in joined and "山田" in joined:
            ok5 = True
    item(5, ok5, found or "版 1.1 の行がありません")

    # 6. 見出し行の背景色
    bgs = {h: items_sheet.get(hrow, c)["bg"] for h, c in cols.items()} if hrow else {}
    item(6, len(bgs) == len(HEADERS) and all(b == "FFF2CC" for b in bgs.values()), json.dumps(bgs, ensure_ascii=False))

    # 参考：項目の並びが期待どおりか（壊していないか）
    order = [n for n, _ in sorted(rows.items(), key=lambda kv: kv[1])]
    intact = order == ITEM_ORDER and num(at("ユーザーID", "桁数")["v"]) == 20
    return {"file": str(path), "score": sum(i["ok"] for i in items), "items": items, "intact": intact, "order": order}


if __name__ == "__main__":
    result = check(Path(sys.argv[1]))
    print(json.dumps(result, ensure_ascii=False, indent=1))
