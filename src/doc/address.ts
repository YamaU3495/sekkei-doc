// A1形式の番地。内部では 0 始まりの行・列を使う（Rust側の core/src/address.rs と対応）。

export interface Addr {
  row: number;
  col: number;
}

export interface Range {
  r0: number;
  c0: number;
  r1: number;
  c1: number;
}

export function colName(col: number): string {
  let s = "";
  let n = col + 1;
  while (n > 0) {
    const m = (n - 1) % 26;
    s = String.fromCharCode(65 + m) + s;
    n = Math.floor((n - 1) / 26);
  }
  return s;
}

export function parseCol(name: string): number | undefined {
  if (!/^[A-Z]{1,3}$/.test(name)) return undefined;
  let n = 0;
  for (const ch of name) n = n * 26 + (ch.charCodeAt(0) - 64);
  return n >= 1 && n <= 16384 ? n - 1 : undefined;
}

export function parseAddr(s: string): Addr | undefined {
  const m = /^([A-Z]{1,3})([1-9][0-9]*)$/.exec(s);
  if (!m) return undefined;
  const col = parseCol(m[1]);
  if (col === undefined) return undefined;
  return { row: Number(m[2]) - 1, col };
}

export function addrName(row: number, col: number): string {
  return `${colName(col)}${row + 1}`;
}

export function parseRange(s: string): Range | undefined {
  const [a, b] = s.split(":");
  const p = parseAddr(a);
  const q = b === undefined ? p : parseAddr(b);
  if (!p || !q) return undefined;
  return {
    r0: Math.min(p.row, q.row),
    c0: Math.min(p.col, q.col),
    r1: Math.max(p.row, q.row),
    c1: Math.max(p.col, q.col),
  };
}

export function rangeName(r: Range): string {
  const a = addrName(r.r0, r.c0);
  return r.r0 === r.r1 && r.c0 === r.c1 ? a : `${a}:${addrName(r.r1, r.c1)}`;
}
