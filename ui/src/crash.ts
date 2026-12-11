// Feil som ellers ville gitt et tomt vindu: vis dem, og send dem til skallet (stderr).
// Importeres FØRST i index.tsx.
import { invoke } from "@tauri-apps/api/core";

// Står her og ikke i ordlistene: det er kanskje nettopp de som ikke lot seg laste.
const FAILED: Record<string, string> = {
  nb: "SkoleCAS kunne ikke starte grensesnittet.",
  nn: "SkoleCAS kunne ikkje starte grensesnittet.",
  en: "SkoleCAS could not start the user interface.",
};

function startupFailed() {
  try {
    return FAILED[localStorage.getItem("skolecas.language") ?? "nb"] ?? FAILED.nb;
  } catch {
    return FAILED.nb;
  }
}

function report(kind: string, detail: unknown) {
  const text = `${kind}: ${detail instanceof Error ? `${detail.message}\n${detail.stack ?? ""}` : String(detail)}`;
  if ("__TAURI_INTERNALS__" in window)
    void invoke("log_frontend_error", { text }).catch(() => undefined);
  console.error(text);
  const root = document.getElementById("root");
  if (root && root.childElementCount === 0) {
    const box = document.createElement("pre");
    box.setAttribute("role", "alert");
    box.style.cssText =
      "margin:2rem;padding:1rem;white-space:pre-wrap;font:13px ui-monospace,monospace;color:#0d2044;background:#fcf0da;border:2px solid #9a5a00;border-radius:8px";
    box.textContent = `${startupFailed()}\n\n${text}`;
    root.append(box);
  }
}

window.addEventListener("error", (e) => report("error", e.error ?? e.message));
window.addEventListener("unhandledrejection", (e) => report("unhandledrejection", e.reason));

export function reportStartup(error: unknown) {
  report("startup", error);
}
