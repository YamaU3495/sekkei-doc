// 見た目チェック：描画した結果から、崩れていそうな箇所を番地付きで返す。
// - 文字がセル（はみ出し込み）に収まらず切れている
// - 折り返した文字が行の高さに収まらない
// - 画像が文字や別の画像と重なっている

import { parseAddr } from "../doc/address";
import { CELL_PAD, fontCss, measureText, SheetLayout, TextBox } from "./layout";

export interface LayoutIssue {
  level: "warning";
  code: string;
  at: string;
  message: string;
}

const px = (n: number) => `${Math.round(n)}px`;

let measureDiv: HTMLDivElement | null = null;
function wrappedHeight(text: string, width: number, font: string): number {
  if (!measureDiv) {
    measureDiv = document.createElement("div");
    Object.assign(measureDiv.style, {
      position: "absolute",
      left: "-99999px",
      top: "0",
      whiteSpace: "pre-wrap",
      overflowWrap: "anywhere",
      lineHeight: "normal",
      visibility: "hidden",
    });
    document.body.appendChild(measureDiv);
  }
  measureDiv.style.width = `${Math.max(1, width)}px`;
  measureDiv.style.font = font;
  measureDiv.textContent = text;
  return measureDiv.scrollHeight;
}

export function checkLayout(l: SheetLayout, boxes: TextBox[]): LayoutIssue[] {
  const issues: LayoutIssue[] = [];
  for (const b of boxes) {
    if (b.w <= 0 || b.h <= 0) continue; // 非表示の行・列
    const st = b.info.style;
    if (!b.wrap && b.info.text.includes("\n")) {
      issues.push({
        level: "warning",
        code: "newline-without-wrap",
        at: b.info.addr,
        message: "改行を含んでいますが、書式が折り返しなし（wrap なし）のため1行で表示されます。wrap: true の書式にしてください",
      });
    }
    if (!b.wrap) {
      const need = measureText(b.info.text.replace(/\n/g, " "), st) + CELL_PAD * 2;
      const shown = b.w - b.clipL - b.clipR;
      if (need > b.w + 0.5 || b.clipL + b.clipR > 0.5) {
        issues.push({
          level: "warning",
          code: b.info.isNumber ? "number-too-wide" : "text-clipped",
          at: b.info.addr,
          message: b.info.isNumber
            ? `数値が列幅に収まりません（Excelでは ### と表示されます。必要な幅 ${px(need)} / 幅 ${px(b.w)}）`
            : `文字が途中で切れています（必要な幅 ${px(need)} / 表示できる幅 ${px(Math.min(shown, b.w))}）。列を広げる・結合する・折り返す・隣のセルを空ける、のいずれかで直してください`,
        });
      }
      // 文字そのものの高さ（行間を除く）が行に収まるか。Excelは1行なら行間を詰めて表示する
      const lineH = ((st.size ?? 11) * 96) / 72 * 1.25;
      if (lineH > b.h + 1) {
        issues.push({ level: "warning", code: "text-too-tall", at: b.info.addr, message: `文字の高さ（${px(lineH)}）が行の高さ（${px(b.h)}）より大きく、上下が切れます` });
      }
    } else {
      const need = wrappedHeight(b.info.text, b.w - CELL_PAD * 2, fontCss(st));
      if (need > b.h + 1) {
        issues.push({
          level: "warning",
          code: "wrap-overflow",
          at: b.info.addr,
          message: `折り返した文字が高さに収まりません（必要な高さ ${px(need)} / 高さ ${px(b.h)}）。行を高くするか、縦に結合してください`,
        });
      }
    }
  }

  // 画像の重なり
  const rects = (l.sheet.images ?? []).map((im, i) => {
    const p = parseAddr(im.anchor);
    if (!p || p.col >= l.nCols || p.row >= l.nRows) return null;
    return { i, src: im.src, x: l.colX[p.col] + (im.dx ?? 0), y: l.rowY[p.row] + (im.dy ?? 0), w: im.w, h: im.h };
  });
  const hit = (a: { x: number; y: number; w: number; h: number }, b: { x: number; y: number; w: number; h: number }) =>
    a.x < b.x + b.w - 1 && b.x < a.x + a.w - 1 && a.y < b.y + b.h - 1 && b.y < a.y + a.h - 1;
  rects.forEach((a, i) => {
    if (!a) return;
    for (const b of boxes) {
      const textW = Math.min(b.w, measureText(b.info.text, b.info.style) + CELL_PAD * 2);
      const tx = b.align === "right" ? b.x + b.w - textW : b.align === "center" ? b.x + (b.w - textW) / 2 : b.x;
      if (hit(a, { x: tx, y: b.y, w: textW, h: b.h })) {
        issues.push({ level: "warning", code: "image-over-text", at: b.info.addr, message: `画像 images[${i}]（${a.src}）が文字「${b.info.text.slice(0, 20)}」に重なっています` });
      }
    }
    rects.slice(i + 1).forEach((c) => {
      if (c && hit(a, c)) issues.push({ level: "warning", code: "image-overlap", at: `images[${i}]`, message: `画像 images[${i}] と images[${c.i}] が重なっています` });
    });
  });
  return issues;
}
