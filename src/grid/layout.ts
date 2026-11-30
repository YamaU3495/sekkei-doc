// シートの配置計算：列・行の座標、結合、使われている範囲、文字のはみ出し。
// アプリの表示と、画像出力（render.html）の両方で使う。

import { addrName, colName, parseAddr, parseCol, parseRange, Range } from "../doc/address";
import { Cell, cellStyleIndex, cellText, cellValue, DEFAULT_COL_WIDTH, DEFAULT_ROW_HEIGHT, Sheet, Style } from "../doc/types";

export interface CellInfo {
  row: number;
  col: number;
  addr: string;
  cell: Cell;
  text: string;
  style: Style;
  isNumber: boolean;
}

export interface SheetLayout {
  sheet: Sheet;
  nRows: number;
  nCols: number;
  /** 列の左端のx座標（長さ nCols+1） */
  colX: number[];
  /** 行の上端のy座標（長さ nRows+1） */
  rowY: number[];
  merges: Range[];
  /** 結合の左上 "r,c" → 結合範囲 */
  mergeAt: Map<string, Range>;
  /** 結合で隠れるセル "r,c" */
  covered: Set<string>;
  /** 隠れるセル "r,c" → 属する結合範囲 */
  coveredBy: Map<string, Range>;
  /** 値か書式のあるセル */
  cells: CellInfo[];
  cellAt: Map<string, CellInfo>;
}

export const key = (r: number, c: number) => `${r},${c}`;

export function styleOf(sheet: Sheet, c: Cell | undefined): Style {
  const i = cellStyleIndex(c);
  return (i !== undefined && sheet.styles?.[i]) || {};
}

/** シートの配置を計算する。minRows/minCols で最低限の大きさを指定できる */
export function computeLayout(sheet: Sheet, minRows = 0, minCols = 0): SheetLayout {
  const cells: CellInfo[] = [];
  const cellAt = new Map<string, CellInfo>();
  let maxR = -1;
  let maxC = -1;
  for (const [a, cell] of Object.entries(sheet.cells ?? {})) {
    const p = parseAddr(a);
    if (!p) continue;
    const v = cellValue(cell);
    const info: CellInfo = {
      row: p.row,
      col: p.col,
      addr: a,
      cell,
      text: cellText(cell),
      style: styleOf(sheet, cell),
      isNumber: typeof v === "number",
    };
    cells.push(info);
    cellAt.set(key(p.row, p.col), info);
    maxR = Math.max(maxR, p.row);
    maxC = Math.max(maxC, p.col);
  }
  const merges: Range[] = [];
  const mergeAt = new Map<string, Range>();
  const covered = new Set<string>();
  const coveredBy = new Map<string, Range>();
  for (const m of sheet.merges ?? []) {
    const r = parseRange(m);
    if (!r || (r.r0 === r.r1 && r.c0 === r.c1)) continue;
    merges.push(r);
    mergeAt.set(key(r.r0, r.c0), r);
    for (let rr = r.r0; rr <= r.r1; rr++)
      for (let cc = r.c0; cc <= r.c1; cc++)
        if (rr !== r.r0 || cc !== r.c0) {
          covered.add(key(rr, cc));
          coveredBy.set(key(rr, cc), r);
        }
    maxR = Math.max(maxR, r.r1);
    maxC = Math.max(maxC, r.c1);
  }

  // 画像の右下まで含めるため、まず暫定の座標で計算する
  const hiddenC = new Set((sheet.hiddenCols ?? []).map((c) => parseCol(c)).filter((c): c is number => c !== undefined));
  const hiddenR = new Set((sheet.hiddenRows ?? []).map((r) => r - 1));
  const colW = (c: number) => (hiddenC.has(c) ? 0 : (sheet.colWidths?.[colName(c)] ?? sheet.colWidth ?? DEFAULT_COL_WIDTH));
  const rowH = (r: number) => (hiddenR.has(r) ? 0 : (sheet.rowHeights?.[String(r + 1)] ?? sheet.rowHeight ?? DEFAULT_ROW_HEIGHT));
  for (const im of sheet.images ?? []) {
    const p = parseAddr(im.anchor);
    if (!p) continue;
    let x = (im.dx ?? 0) + im.w;
    let c = p.col;
    while (x > colW(c) && c < 16383) x -= colW(c++);
    let y = (im.dy ?? 0) + im.h;
    let r = p.row;
    while (y > rowH(r) && r < 1048575) y -= rowH(r++);
    maxR = Math.max(maxR, r);
    maxC = Math.max(maxC, c);
  }

  const nRows = Math.max(maxR + 1, minRows);
  const nCols = Math.max(maxC + 1, minCols);
  const colX = [0];
  for (let c = 0; c < nCols; c++) colX.push(colX[c] + colW(c));
  const rowY = [0];
  for (let r = 0; r < nRows; r++) rowY.push(rowY[r] + rowH(r));
  return { sheet, nRows, nCols, colX, rowY, merges, mergeAt, covered, coveredBy, cells, cellAt };
}

/** 列の幅・行の高さ（計算済みの範囲外も扱える） */
export function colWidth(l: SheetLayout, c: number): number {
  if (c < l.nCols) return l.colX[c + 1] - l.colX[c];
  const s = l.sheet;
  if ((s.hiddenCols ?? []).includes(colName(c))) return 0;
  return s.colWidths?.[colName(c)] ?? s.colWidth ?? DEFAULT_COL_WIDTH;
}

/** セル（結合の場合は結合範囲）の矩形 */
export function cellRect(l: SheetLayout, row: number, col: number) {
  const m = l.mergeAt.get(key(row, col));
  const r1 = m ? m.r1 : row;
  const c1 = m ? m.c1 : col;
  return { x: l.colX[col], y: l.rowY[row], w: l.colX[c1 + 1] - l.colX[col], h: l.rowY[r1 + 1] - l.rowY[row], r1, c1 };
}

/** 文字の大きさ（px）。Excelの既定は 11pt */
export function fontPx(st: Style): number {
  return ((st.size ?? 11) * 96) / 72;
}

export const DEFAULT_FONT = `"Yu Gothic", "游ゴシック", "Meiryo", sans-serif`;

export function fontCss(st: Style): string {
  return `${st.i ? "italic " : ""}${st.b ? "bold " : ""}${fontPx(st)}px ${st.font ? `"${st.font}", ` : ""}${DEFAULT_FONT}`;
}

/** セルの左右の余白（Excelに合わせて 2〜3px） */
export const CELL_PAD = 3;

let measureCtx: CanvasRenderingContext2D | null = null;
export function measureText(text: string, st: Style): number {
  measureCtx ??= document.createElement("canvas").getContext("2d");
  if (!measureCtx) return text.length * fontPx(st);
  measureCtx.font = fontCss(st);
  return measureCtx.measureText(text).width;
}

/** 文字の配置。Excelと同じく、折り返さない文字は空いている隣のセルへはみ出して表示する */
export interface TextBox {
  info: CellInfo;
  /** 文字を表示する範囲（はみ出し込み） */
  x: number;
  y: number;
  w: number;
  h: number;
  align: "left" | "center" | "right";
  valign: "top" | "middle" | "bottom";
  wrap: boolean;
  /** 左右で切る幅（px）。中央揃えの文字が、値のある隣のセル側ではみ出せないときに使う */
  clipL: number;
  clipR: number;
}

export function textBoxes(l: SheetLayout): TextBox[] {
  const out: TextBox[] = [];
  const blocks = (r: number, c: number) => {
    const k = key(r, c);
    const ci = l.cellAt.get(k);
    return (ci !== undefined && ci.text !== "") || l.mergeAt.has(k) || l.covered.has(k);
  };
  for (const info of l.cells) {
    if (info.text === "" || l.covered.has(key(info.row, info.col))) continue;
    const st = info.style;
    const rect = cellRect(l, info.row, info.col);
    const align = st.align ?? (info.isNumber ? "right" : "left");
    const valign = st.valign ?? "bottom";
    const wrap = st.wrap ?? false;
    let x = rect.x;
    let w = rect.w;
    let clipL = 0;
    let clipR = 0;
    const merged = l.mergeAt.has(key(info.row, info.col));
    if (!wrap && !merged && !info.isNumber) {
      const need = measureText(info.text.replace(/\n/g, " "), st) + CELL_PAD * 2;
      if (need > w) {
        let extra = need - w;
        const spillRight = (budget: number) => {
          let c = info.col + 1;
          let add = 0;
          while (add < budget && c < l.nCols + 200 && !blocks(info.row, c)) add += colWidth(l, c++);
          return add;
        };
        const spillLeft = (budget: number) => {
          let c = info.col - 1;
          let add = 0;
          while (add < budget && c >= 0 && !blocks(info.row, c)) add += colWidth(l, c--);
          return add;
        };
        if (align === "left") w += spillRight(extra);
        else if (align === "right") {
          const add = spillLeft(extra);
          x -= add;
          w += add;
        } else {
          // Excelと同じく、文字はセルの中央に置いたまま左右へはみ出す。値のある隣のセル側は切る
          const half = extra / 2;
          const r = Math.min(half, spillRight(half));
          const lft = Math.min(half, spillLeft(half));
          x -= half;
          w += half * 2;
          clipL = half - lft;
          clipR = half - r;
        }
      }
    }
    out.push({ info, x, y: rect.y, w, h: rect.h, align, valign, wrap, clipL, clipR });
  }
  return out;
}

export function usedRangeName(l: SheetLayout): string {
  if (l.nRows === 0 || l.nCols === 0) return "";
  return `A1:${addrName(l.nRows - 1, l.nCols - 1)}`;
}
