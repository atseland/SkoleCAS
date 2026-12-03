// Veien til motoren: Tauri-kommandoer i appen, HTTP mot testserveren i nettleseren
// (crates/skolecas-api/examples/e2e_server.rs).
import { Channel, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export const inApp = "__TAURI_INTERNALS__" in window;

/** Kommandoer som kan vise en filvelger. */
const FILE_COMMANDS = [
  // --- animation export ---
  "anim_save",
  // --- custom tools ---
  "customtool_export",
  "customtool_import",
  "save",
  "open",
  // --- settings/export/exam ---
  "export_svg",
  "export_png",
  "export_markdown",
  "export_csv",
  "exam_save_log",
  // --- dynamics ---
  "export_protocol",
  // --- sheet ---
  "sheet_import_csv",
  "sheet_export_csv",
];

async function post<T>(command: string, args: object): Promise<T> {
  const response = await fetch("/rpc", {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ command, args }),
  });
  if (!response.ok) throw new Error(`HTTP ${response.status}`);
  const reply = (await response.json()) as { ok?: T; error?: string };
  if (reply.error !== undefined) throw reply.error;
  return reply.ok as T;
}

export function call<T>(command: string, args: object = {}): Promise<T> {
  if (!inApp) return post<T>(command, args);
  if (command === "close_window") return invoke<T>(command, args as Record<string, unknown>);
  if (FILE_COMMANDS.includes(command)) return invoke<T>("file", { command, args });
  // Motorkommandoer køes i skallet og kjøres på en egen tråd; svaret kommer på kanalen.
  return new Promise<T>((resolve, reject) => {
    const reply = new Channel<{ ok?: T; error?: string }>();
    reply.onmessage = (m) => (m.error != null ? reject(m.error) : resolve(m.ok as T));
    invoke("engine", { command, args, reply }).catch(reject);
  });
}

/** Hendelser fra skallet. I nettleseren kommer de som DOM-hendelsen `skolecas:<navn>`. */
export function onHost<T>(event: "close-requested" | "menu", handler: (payload: T) => void) {
  if (!inApp) {
    const forward = (e: Event) => handler((e as CustomEvent<T>).detail);
    window.addEventListener(`skolecas:${event}`, forward);
    return () => window.removeEventListener(`skolecas:${event}`, forward);
  }
  const stop = listen<T>(event, (e) => handler(e.payload)).catch(() => undefined);
  return () => void stop.then((unlisten) => unlisten?.());
}

// --- settings/export/exam ---
/** Skaler hele grensesnittet. */
export function setZoom(factor: number) {
  if (inApp) void invoke("set_zoom", { factor }).catch(() => undefined);
  else document.documentElement.style.zoom = factor === 1 ? "" : String(factor);
}

/** Vis systemets utskriftsdialog. */
export const printPage = (): Promise<void> =>
  inApp ? invoke<void>("print_page") : Promise.resolve(window.print());
// --- /settings/export/exam ---
