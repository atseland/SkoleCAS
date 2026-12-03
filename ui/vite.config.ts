import { defineConfig } from "vite";
import solid from "vite-plugin-solid";

export default defineConfig({
  plugins: [solid()],
  clearScreen: false,
  // Porten må stemme med devUrl i src-tauri/tauri.conf.json.
  server: { port: 1420, strictPort: true },
});
