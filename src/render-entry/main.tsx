// 画像出力用のページ（sekkei render が、ヘッドレスのEdgeで開く）。
// CLI が window.__SEKKEI__ に設計書と指示を入れてから、このスクリプトを読み込む。
//   mode "check" : 描画せずに配置を計算し、見た目チェックの結果とシートの大きさを <pre id="sekkei-result"> に書く
//   mode "tile"  : 指定した範囲（view）を描画する。CLI がその状態をスクリーンショットに撮る

import { createRoot } from "react-dom/client";
import type { Doc } from "../doc/types";
import { computeLayout, textBoxes } from "../grid/layout";
import { checkLayout } from "../grid/layoutCheck";
import { SHEET_CSS, SheetView, View } from "../grid/SheetView";

interface Job {
  doc: Doc;
  sheet: string;
  mode: "check" | "tile";
  view?: View;
  headers?: boolean;
  /** JSONファイルのあるフォルダの file:/// URL（末尾は /） */
  baseUrl: string;
}

declare global {
  interface Window {
    __SEKKEI__: Job;
  }
}

function writeResult(obj: unknown) {
  const pre = document.createElement("pre");
  pre.id = "sekkei-result";
  pre.textContent = JSON.stringify(obj);
  document.body.appendChild(pre);
}

function run() {
  const job = window.__SEKKEI__;
  const sheet = job.doc.sheets.find((s) => s.name === job.sheet);
  if (!sheet) {
    writeResult({ error: `シート「${job.sheet}」がありません` });
    return;
  }
  const layout = computeLayout(sheet);
  const width = layout.colX[layout.nCols] ?? 0;
  const height = layout.rowY[layout.nRows] ?? 0;

  if (job.mode === "check") {
    const issues = checkLayout(layout, textBoxes(layout));
    writeResult({ sheet: sheet.name, width, height, colX: layout.colX, rowY: layout.rowY, issues });
    return;
  }

  const style = document.createElement("style");
  style.textContent = `html,body{margin:0;padding:0;background:#fff;overflow:hidden}${SHEET_CSS}`;
  document.head.appendChild(style);
  const el = document.createElement("div");
  document.body.appendChild(el);
  const view = job.view ?? { x: 0, y: 0, w: width, h: height };
  const resolve = (src: string) => job.baseUrl + src.split("/").map(encodeURIComponent).join("/");
  createRoot(el).render(<SheetView layout={layout} view={view} headers={job.headers ?? true} resolveSrc={resolve} />);
}

if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", run);
else run();
