// Feil som ellers ville gitt et tomt vindu: vis dem, og send dem til skallet (stderr).
// Importeres FØRST i index.tsx.
import { invoke } from "@tauri-apps/api/core";

function report(kind: string, detail: unknown) {
  const text = `${kind}: ${detail instanceof Error ? `${detail.message}\n${detail.stack ?? ""}` : String(detail)}`;
  if ("__TAURI_INTERNALS__" in window) void invoke("log_frontend_error", { text }).catch(() => undefined);
  console.error(text);
  const root = document.getElementById("root");
  if (root && root.childElementCount === 0) {
    const box = document.createElement("pre");
    box.setAttribute("role", "alert");
    box.style.cssText = "margin:2rem;padding:1rem;white-space:pre-wrap;font:13px ui-monospace,monospace;color:#b00020;background:#fff3f3;border:1px solid #b00020;border-radius:8px";
    box.textContent = `SkoleCAS kunne ikke starte grensesnittet.\n\n${text}`;
    root.append(box);
  }
}

window.addEventListener("error", (e) => report("Feil", e.error ?? e.message));
window.addEventListener("unhandledrejection", (e) => report("Avvist løfte", e.reason));

export function reportStartup(error: unknown) {
  report("Oppstart", error);
}
