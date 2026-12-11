import { defineConfig, searchForWorkspaceRoot } from "vite";
import solid from "@solidjs/vite-plugin";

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
  server: {
    port: 1420,
    strictPort: true,
    headers: isolation,
    // «Om SkoleCAS» leser NOTICE, LICENSE og lisensene fra repo-rota (se AboutDialog.tsx). Første
    // oppføring er Vites standard, som `allow` ellers erstatter.
    fs: {
      allow: [
        searchForWorkspaceRoot(process.cwd()),
        "../NOTICE",
        "../LICENSE",
        "../docs/lisenser-skrifter.md",
        "../docs/lisenser-python.md",
        "../docs/lisenser",
      ],
    },
  },
  preview: { headers: isolation },
  worker: { format: "es" },
});
