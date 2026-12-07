import { defineConfig } from "vite";
import solid from "vite-plugin-solid";

// Python-delappen bruker delt minne (input() og Stopp), som krever at siden er
// cross-origin-isolert. Appen (tauri.conf.json) og e2e-testserveren sender de samme headerne.
const isolation = {
  "Cross-Origin-Opener-Policy": "same-origin",
  "Cross-Origin-Embedder-Policy": "require-corp",
};

export default defineConfig({
  plugins: [solid()],
  clearScreen: false,
  // Porten må stemme med devUrl i src-tauri/tauri.conf.json.
  server: { port: 1420, strictPort: true, headers: isolation },
  preview: { headers: isolation },
  worker: { format: "es" },
});
