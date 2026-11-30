// シートの描画（読み取り専用）。表示範囲（view）に入るものだけを描く。
// アプリの表示（スクロールに合わせて view を動かす）と、画像出力（タイルごとに view を指定）で共通に使う。

import { CSSProperties, ReactNode } from "react";
import { colName } from "../doc/address";
import type { BorderSide, Image } from "../doc/types";
import { CELL_PAD, cellRect, fontCss, key, SheetLayout, TextBox, textBoxes } from "./layout";
import { parseAddr } from "../doc/address";

export interface View {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface SheetViewProps {
  layout: SheetLayout;
  view: View;
  /** 列名・行番号の見出しを付ける */
  headers?: boolean;
  /** 画像の src（JSONからの相対パス）を表示用のURLに変える */
  resolveSrc?: (src: string) => string;
  /** 計算済みの文字配置（省略時はここで計算） */
  boxes?: TextBox[];
}

export const HEADER_W = 40;
export const HEADER_H = 20;
const GRID_COLOR = "#D4D4D4";

const BORDER_W: Record<string, number> = { hair: 1, thin: 1, dashed: 1, dotted: 1, medium: 2, thick: 3, double: 3 };

function sideStyle(s: BorderSide) {
  return typeof s === "string" ? { style: s, color: "#000000" } : { style: s.style, color: s.color ?? "#000000" };
}

/** 罫線1本をSVGの線にする */
function borderLine(k: string, x1: number, y1: number, x2: number, y2: number, side: BorderSide): ReactNode {
  const { style, color } = sideStyle(side);
  const w = BORDER_W[style] ?? 1;
  const vertical = x1 === x2;
  // 1px の線はピクセルの中心に合わせる
  const off = w % 2 === 1 ? 0.5 : 0;
  const p = vertical ? { x1: x1 + off, x2: x2 + off, y1, y2 } : { x1, x2, y1: y1 + off, y2: y2 + off };
  if (style === "double") {
    const d = 1;
    const a = vertical ? { ...p, x1: p.x1 - d, x2: p.x2 - d } : { ...p, y1: p.y1 - d, y2: p.y2 - d };
    const b = vertical ? { ...p, x1: p.x1 + d, x2: p.x2 + d } : { ...p, y1: p.y1 + d, y2: p.y2 + d };
    return (
      <g key={k} stroke={color} strokeWidth={1}>
        <line {...a} />
        <line {...b} />
      </g>
    );
  }
  const dash = style === "dashed" ? "4 2" : style === "dotted" ? "1 1" : style === "hair" ? "1 1" : undefined;
  return <line key={k} {...p} stroke={color} strokeWidth={w} strokeDasharray={dash} opacity={style === "hair" ? 0.6 : 1} />;
}

function firstIndexAtOrAfter(arr: number[], v: number): number {
  // arr は昇順。arr[i+1] > v となる最初の i（＝ v を含む区間）
  let lo = 0;
  let hi = arr.length - 2;
  if (hi < 0) return 0;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (arr[mid + 1] <= v) lo = mid + 1;
    else hi = mid;
  }
  return lo;
}

export function SheetView({ layout: l, view, headers = false, resolveSrc = (s) => s, boxes }: SheetViewProps) {
  const ox = headers ? HEADER_W : 0;
  const oy = headers ? HEADER_H : 0;
  const vx1 = view.x + view.w;
  const vy1 = view.y + view.h;
  const sheetW = l.colX[l.nCols] ?? 0;
  const sheetH = l.rowY[l.nRows] ?? 0;
  const inView = (x: number, y: number, w: number, h: number) => x < vx1 && x + w > view.x && y < vy1 && y + h > view.y;

  const c0 = firstIndexAtOrAfter(l.colX, view.x);
  const c1 = Math.min(l.nCols - 1, firstIndexAtOrAfter(l.colX, vx1));
  const r0 = firstIndexAtOrAfter(l.rowY, view.y);
  const r1 = Math.min(l.nRows - 1, firstIndexAtOrAfter(l.rowY, vy1));

  // 1) 枠線（グリッド線）
  const grid: ReactNode[] = [];
  if (l.sheet.gridlines !== false) {
    for (let c = c0; c <= c1 + 1 && c <= l.nCols; c++)
      grid.push(<line key={`gc${c}`} x1={l.colX[c] + 0.5} x2={l.colX[c] + 0.5} y1={view.y} y2={Math.min(vy1, sheetH)} />);
    for (let r = r0; r <= r1 + 1 && r <= l.nRows; r++)
      grid.push(<line key={`gr${r}`} y1={l.rowY[r] + 0.5} y2={l.rowY[r] + 0.5} x1={view.x} x2={Math.min(vx1, sheetW)} />);
  }

  // 2) 背景（塗りつぶし）。結合範囲は枠線を隠すため白で塗る
  const fills: ReactNode[] = [];
  const borders: ReactNode[] = [];
  for (const ci of l.cells) {
    const k = key(ci.row, ci.col);
    if (l.covered.has(k) && !ci.style.border) continue;
    const rect = l.covered.has(k) ? { x: l.colX[ci.col], y: l.rowY[ci.row], w: l.colX[ci.col + 1] - l.colX[ci.col], h: l.rowY[ci.row + 1] - l.rowY[ci.row] } : cellRect(l, ci.row, ci.col);
    if (!inView(rect.x - 2, rect.y - 2, rect.w + 4, rect.h + 4)) continue;
    if (ci.style.bg && !l.covered.has(k)) fills.push(<rect key={`f${k}`} x={rect.x} y={rect.y} width={rect.w} height={rect.h} fill={ci.style.bg} />);
    let b = ci.style.border;
    // 結合で隠れるセルの罫線は、結合範囲の外周にあたる辺だけ描く（Excelと同じ）
    const m = l.coveredBy.get(k);
    if (b && m) {
      b = {
        t: ci.row === m.r0 ? b.t : undefined,
        b: ci.row === m.r1 ? b.b : undefined,
        l: ci.col === m.c0 ? b.l : undefined,
        r: ci.col === m.c1 ? b.r : undefined,
      };
    }
    if (b) {
      if (b.t) borders.push(borderLine(`bt${k}`, rect.x, rect.y, rect.x + rect.w + 1, rect.y, b.t));
      // 下・右の線は隣のセルの上・左の線と同じ位置に描き、境界を1本にする（Excelと同じ見え方）
      if (b.b) borders.push(borderLine(`bb${k}`, rect.x, rect.y + rect.h, rect.x + rect.w + 1, rect.y + rect.h, b.b));
      if (b.l) borders.push(borderLine(`bl${k}`, rect.x, rect.y, rect.x, rect.y + rect.h + 1, b.l));
      if (b.r) borders.push(borderLine(`br${k}`, rect.x + rect.w, rect.y, rect.x + rect.w, rect.y + rect.h + 1, b.r));
    }
  }
  if (l.sheet.gridlines !== false) {
    for (const m of l.merges) {
      const k = key(m.r0, m.c0);
      if (l.cellAt.get(k)?.style.bg) continue;
      const rect = cellRect(l, m.r0, m.c0);
      if (inView(rect.x, rect.y, rect.w, rect.h)) fills.unshift(<rect key={`m${k}`} x={rect.x + 1} y={rect.y + 1} width={rect.w - 1} height={rect.h - 1} fill="#FFFFFF" />);
    }
  }

  // 3) 文字
  const texts = (boxes ?? textBoxes(l)).filter((b) => inView(b.x, b.y, b.w, b.h)).map((b) => {
    const st = b.info.style;
    const deco = [st.u && "underline", st.strike && "line-through"].filter(Boolean).join(" ");
    const outer: CSSProperties = {
      position: "absolute",
      left: b.x - view.x,
      top: b.y - view.y,
      width: b.w,
      height: b.h,
      display: "flex",
      flexDirection: "column",
      justifyContent: b.valign === "top" ? "flex-start" : b.valign === "middle" ? "center" : "flex-end",
      overflow: "hidden",
      padding: `0 ${CELL_PAD}px`,
      boxSizing: "border-box",
      clipPath: b.clipL > 0 || b.clipR > 0 ? `inset(0 ${b.clipR}px 0 ${b.clipL}px)` : undefined,
    };
    const inner: CSSProperties = {
      font: fontCss(st),
      color: st.color ?? "#000000",
      textDecoration: deco || undefined,
      textAlign: b.align,
      whiteSpace: b.wrap ? "pre-wrap" : "pre",
      overflowWrap: b.wrap ? "anywhere" : undefined,
      // 游ゴシックの標準の行間（Excelの折り返し時の行の間隔とほぼ同じ）
      lineHeight: "normal",
      overflow: "hidden",
      maxHeight: "100%",
    };
    return (
      <div key={`t${b.info.addr}`} style={outer} data-addr={b.info.addr} className="sk-text">
        <div style={inner} className="sk-text-inner">
          {b.wrap ? b.info.text : b.info.text.replace(/\n/g, " ")}
        </div>
      </div>
    );
  });

  // 4) 画像
  const images = (l.sheet.images ?? []).map((im: Image, i) => {
    const p = parseAddr(im.anchor);
    if (!p || p.col >= l.nCols || p.row >= l.nRows) return null;
    const x = l.colX[p.col] + (im.dx ?? 0);
    const y = l.rowY[p.row] + (im.dy ?? 0);
    if (!inView(x, y, im.w, im.h)) return null;
    return (
      <img
        key={`img${i}`}
        src={resolveSrc(im.src)}
        data-image={i}
        draggable={false}
        style={{ position: "absolute", left: x - view.x, top: y - view.y, width: im.w, height: im.h }}
      />
    );
  });

  // 5) 見出し
  const colHeads: ReactNode[] = [];
  const rowHeads: ReactNode[] = [];
  if (headers) {
    for (let c = c0; c <= c1; c++) {
      const w = l.colX[c + 1] - l.colX[c];
      if (w <= 0) continue;
      colHeads.push(
        <div key={c} className="sk-head" style={{ left: ox + l.colX[c] - view.x, top: 0, width: w, height: HEADER_H }}>
          {w >= 12 ? colName(c) : ""}
        </div>,
      );
    }
    for (let r = r0; r <= r1; r++) {
      const h = l.rowY[r + 1] - l.rowY[r];
      if (h <= 0) continue;
      rowHeads.push(
        <div key={r} className="sk-head" style={{ left: 0, top: oy + l.rowY[r] - view.y, width: HEADER_W, height: h }}>
          {h >= 10 ? r + 1 : ""}
        </div>,
      );
    }
  }

  return (
    <div className="sk-sheet" style={{ position: "relative", width: view.w + ox, height: view.h + oy, overflow: "hidden", background: "#FFFFFF" }}>
      <div style={{ position: "absolute", left: ox, top: oy, width: view.w, height: view.h, overflow: "hidden" }}>
        <svg width={view.w} height={view.h} viewBox={`${view.x} ${view.y} ${view.w} ${view.h}`} style={{ position: "absolute", left: 0, top: 0 }}>
          <g stroke={GRID_COLOR} strokeWidth={1}>{grid}</g>
          <g>{fills}</g>
        </svg>
        {texts}
        <svg width={view.w} height={view.h} viewBox={`${view.x} ${view.y} ${view.w} ${view.h}`} style={{ position: "absolute", left: 0, top: 0, pointerEvents: "none" }}>
          {borders}
        </svg>
        {images}
      </div>
      {headers && (
        <>
          <div className="sk-head sk-corner" style={{ left: 0, top: 0, width: HEADER_W, height: HEADER_H }} />
          {colHeads}
          {rowHeads}
        </>
      )}
    </div>
  );
}

export const SHEET_CSS = `
.sk-head{position:absolute;box-sizing:border-box;background:#F3F3F3;border-right:1px solid #C8C8C8;border-bottom:1px solid #C8C8C8;
  color:#555;font:11px "Yu Gothic UI","Meiryo UI",sans-serif;display:flex;align-items:center;justify-content:center;overflow:hidden}
.sk-corner{z-index:1}
`;
