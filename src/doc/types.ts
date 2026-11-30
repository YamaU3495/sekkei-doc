// 設計書JSON（sekkei-doc/1）の型。Rust側の core/src/format.rs と対応する。

export type Scalar = string | number | boolean | null;

export interface Doc {
  format: string;
  meta?: Record<string, Scalar>;
  review?: Review;
  sheets: Sheet[];
}

export interface Review {
  status?: "未確認" | "確認中" | "確認済";
  /** キーは「シート名!番地」、値は理由 */
  unsure?: Record<string, string>;
  /** シート名 → 番地 → 値 */
  baseline?: Record<string, Record<string, Scalar>>;
}

export interface Sheet {
  name: string;
  colWidth?: number;
  rowHeight?: number;
  colWidths?: Record<string, number>;
  rowHeights?: Record<string, number>;
  hiddenCols?: string[];
  hiddenRows?: number[];
  gridlines?: boolean;
  cells?: Record<string, Cell>;
  styles?: Style[];
  merges?: string[];
  images?: Image[];
}

export type Cell = Scalar | { v?: Scalar; s?: number };

export type BorderStyle = "thin" | "medium" | "thick" | "dashed" | "dotted" | "double" | "hair";
export type BorderSide = BorderStyle | { style: BorderStyle; color?: string };

export interface Style {
  b?: boolean;
  i?: boolean;
  u?: boolean;
  strike?: boolean;
  color?: string;
  bg?: string;
  size?: number;
  font?: string;
  align?: "left" | "center" | "right";
  valign?: "top" | "middle" | "bottom";
  wrap?: boolean;
  border?: { t?: BorderSide; b?: BorderSide; l?: BorderSide; r?: BorderSide };
}

export interface Image {
  src: string;
  anchor: string;
  dx?: number;
  dy?: number;
  w: number;
  h: number;
}

export const DEFAULT_COL_WIDTH = 64;
export const DEFAULT_ROW_HEIGHT = 20;

export function cellValue(c: Cell | undefined): Scalar | undefined {
  if (c === undefined) return undefined;
  if (c !== null && typeof c === "object") return c.v;
  return c;
}

export function cellStyleIndex(c: Cell | undefined): number | undefined {
  return c !== null && typeof c === "object" ? c.s : undefined;
}

export function cellText(c: Cell | undefined): string {
  const v = cellValue(c);
  return v === undefined || v === null ? "" : String(v);
}
