// テンプレート（templates/*.json）を生成する。
//   node tools/gen-templates.mjs
// 方眼紙：1列 20px × 40列（A〜AN、幅 800px ≒ A4縦）、1行 20px。

import { writeFileSync, mkdirSync } from "node:fs";

const colName = (c) => {
  let s = "";
  let n = c + 1;
  while (n > 0) {
    const m = (n - 1) % 26;
    s = String.fromCharCode(65 + m) + s;
    n = Math.floor((n - 1) / 26);
  }
  return s;
};
const A = (r, c) => `${colName(c)}${r}`; // r は 1 始まり、c は 0 始まり

const BORDER = { t: "thin", b: "thin", l: "thin", r: "thin" };
const STYLES = [
  {}, // 0: 書式なし
  { b: true, size: 16, align: "center", valign: "middle" }, // 1: 題名
  { b: true, bg: "#DDEBF7", align: "center", valign: "middle", border: BORDER }, // 2: 見出し・ラベル
  { valign: "middle", border: BORDER }, // 3: 入力欄
  { valign: "top", wrap: true, border: BORDER }, // 4: 複数行の入力欄
  { b: true, bg: "#BDD7EE", valign: "middle", border: BORDER }, // 5: 区切りの見出し
  { valign: "middle", align: "center", border: BORDER }, // 6: 中央寄せの入力欄
];

class SheetBuilder {
  constructor(name) {
    this.sheet = { name, colWidth: 20, rowHeight: 20, gridlines: false, rowHeights: {}, styles: STYLES, cells: {}, merges: [] };
  }
  /** 範囲（r, c0〜c1、行は r〜r2）を結合し、左上に値と書式を置く。結合の書式（背景・罫線）は左上に書くだけで範囲全体に効く */
  box(r, c0, c1, v, s, r2 = r) {
    this.sheet.cells[A(r, c0)] = v === undefined || v === "" ? { s } : { v, s };
    if (c1 > c0 || r2 > r) this.sheet.merges.push(`${A(r, c0)}:${A(r2, c1)}`);
  }
  title(text) {
    this.box(1, 0, 39, text, 1);
    this.sheet.rowHeights["1"] = 32;
  }
  /** 表：cols = [[見出し, 開始列, 終了列, 書式]]、rows 行ぶんの空欄 */
  table(r, cols, rows) {
    for (const [h, c0, c1] of cols) this.box(r, c0, c1, h, 2);
    for (let i = 1; i <= rows; i++) for (const [, c0, c1, s] of cols) this.box(r + i, c0, c1, "", s ?? 3);
  }
}

// ラベルと値の組を2列で並べる文書情報
function docInfo(b, r, pairs) {
  pairs.forEach(([l1, l2], i) => {
    b.box(r + i, 0, 5, l1, 2);
    b.box(r + i, 6, 19, "", 3);
    if (l2) {
      b.box(r + i, 20, 25, l2, 2);
      b.box(r + i, 26, 39, "", 3);
    }
  });
}

function history(b, r, rows = 5) {
  b.box(r, 0, 39, "変更履歴", 5);
  b.table(r + 1, [["版", 0, 2, 6], ["日付", 3, 7, 6], ["内容", 8, 30], ["担当", 31, 39]], rows);
}

const doc = (meta, sheets) => ({ format: "sekkei-doc/1", meta, review: { status: "未確認" }, sheets });

// ---- 画面設計書 ----
{
  const cover = new SheetBuilder("表紙");
  cover.title("画面設計書");
  docInfo(cover, 3, [["システム名", "作成者"], ["画面ID", "作成日"], ["画面名", "更新者"], ["版", "更新日"]]);
  cover.box(8, 0, 39, "概要", 5);
  cover.box(9, 0, 39, "", 4, 13);
  history(cover, 15);

  const image = new SheetBuilder("画面イメージ");
  image.title("画面イメージ");
  image.box(3, 0, 39, "", 3, 32);

  const items = new SheetBuilder("画面項目");
  items.title("画面項目定義");
  items.table(3, [["No", 0, 1, 6], ["項目名", 2, 9], ["種別", 10, 13], ["桁数", 14, 15, 6], ["必須", 16, 17, 6], ["初期値", 18, 22], ["備考", 23, 39]], 20);

  const events = new SheetBuilder("イベント");
  events.title("イベント定義");
  events.table(3, [["No", 0, 1, 6], ["イベント", 2, 9], ["対象項目", 10, 15], ["処理内容", 16, 39, 4]], 15);

  write("画面設計書", doc({ 画面ID: "", 画面名: "", システム名: "", 作成者: "" }, [cover.sheet, image.sheet, items.sheet, events.sheet]));
}

// ---- テーブル定義書 ----
{
  const cover = new SheetBuilder("表紙");
  cover.title("テーブル定義書");
  docInfo(cover, 3, [["システム名", "作成者"], ["テーブルID", "作成日"], ["論理名", "更新者"], ["物理名", "更新日"]]);
  cover.box(8, 0, 39, "概要", 5);
  cover.box(9, 0, 39, "", 4, 11);
  history(cover, 13);

  const cols = new SheetBuilder("カラム");
  cols.title("カラム定義");
  cols.table(3, [["No", 0, 1, 6], ["論理名", 2, 8], ["物理名", 9, 15], ["型", 16, 19], ["長さ", 20, 22, 6], ["PK", 23, 24, 6], ["NULL", 25, 27, 6], ["既定値", 28, 31], ["備考", 32, 39]], 30);

  const idx = new SheetBuilder("インデックス");
  idx.title("インデックス定義");
  idx.table(3, [["No", 0, 1, 6], ["インデックス名", 2, 13], ["カラム", 14, 29], ["一意", 30, 31, 6], ["備考", 32, 39]], 10);

  write("テーブル定義書", doc({ テーブルID: "", 論理名: "", 物理名: "", システム名: "", 作成者: "" }, [cover.sheet, cols.sheet, idx.sheet]));
}

function write(name, d) {
  mkdirSync("templates", { recursive: true });
  writeFileSync(`templates/${name}.json`, JSON.stringify(d, null, 1) + "\n");
  console.log(`templates/${name}.json`);
}
