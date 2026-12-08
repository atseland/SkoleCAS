import { reportStartup } from "./crash";
import { render } from "solid-js/web";
import "./design/fonts";
import "./design/tokens.css";
import "./design/components.css";
import "katex/dist/katex.min.css";
import "./styles.css";
import App from "./App";

try {
  render(() => <App />, document.getElementById("root")!);
} catch (e) {
  reportStartup(e);
}

// Selvtestmodus (SKOLECAS_SELFTEST=1): bare da svarer skallet, og da lastes ui/src/selftest.
if ("__TAURI_INTERNALS__" in window) void import("@tauri-apps/api/core").then(({ invoke }) => invoke("selftest_config")).then(() => import("./selftest/run"), () => undefined);
