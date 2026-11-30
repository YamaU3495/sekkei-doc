// 画像出力用ページのスクリプトを、1つのファイル（dist-render/render.js）にまとめる。
// sekkei.exe はビルド時にこのファイルを取り込むので、CLI単体で画像出力ができる。
import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

export default defineConfig({
  plugins: [react()],
  define: { "process.env.NODE_ENV": JSON.stringify("production") },
  build: {
    outDir: "dist-render",
    emptyOutDir: true,
    lib: {
      entry: "src/render-entry/main.tsx",
      formats: ["iife"],
      name: "SekkeiRender",
      fileName: () => "render.js",
    },
  },
});
