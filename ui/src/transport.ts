// Veien til motoren: Tauri-kommandoer i appen, HTTP mot testserveren i nettleseren
// (crates/skolecas-api/examples/e2e_server.rs).
import { Channel, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { errorText, t, type EngineError } from "./i18n";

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

// --- e2e ---
// Grunnlaget for `window.__skolecasIdle()`, som nettlesertestene venter på: antall kall og
// utsatte sendinger som er underveis, og hvor mange som noen gang er startet.
let busy = 0;
let started = 0;

/** Merk at noe er underveis, til den returnerte funksjonen kalles. */
export function track(): () => void {
  busy++;
  started++;
  let done = false;
  return () => {
    if (!done) busy--;
    done = true;
  };
}

if (!inApp) {
  const frame = () => new Promise((done) => requestAnimationFrame(done));
  /** Ferdig når ingenting er underveis, og ingenting nytt starter mens skjermen tegnes. */
  const idle = async () => {
    for (;;) {
      const before = started;
      await new Promise((done) => setTimeout(done));
      await frame();
      await frame();
      if (busy === 0 && started === before) return;
    }
  };
  Object.assign(window, { __skolecasIdle: idle });
}

/** Appen utfører kommandoene i den rekkefølgen de sendes. Testserveren tar hver forbindelse for
 * seg, så her sendes neste kommando først når den forrige er besvart. */
let previous: Promise<unknown> = Promise.resolve();
// --- /e2e ---

// --- skall ---
/** Motorens svar på en kommando som fikk panic (crates/skolecas-api/src/guard.rs). */
const ENGINE_PANIC = "enginePanic";

/** Kallet ble stoppet av en feil i motoren. Den har ryddet opp og tar imot nye kommandoer. */
export class EngineCrashed {
  toString() {
    return t("engine.crashed");
  }
}

/** Motoren avviste kallet. `String()` gir teksten på valgt språk. */
export class EngineFailure {
  constructor(readonly error: EngineError) {}
  toString() {
    return errorText(this.error);
  }
}

const isEngineError = (error: unknown): error is EngineError =>
  typeof error === "object" && error !== null && "code" in error && "message" in error;

let crashed = () => {};
/** `handler` kalles hver gang motoren har måttet stoppe en kommando. */
export const onEngineCrash = (handler: () => void) => void (crashed = handler);

/** Skallets egne feil er tekst; motorens er koder. */
function engineError(error: unknown): unknown {
  if (!isEngineError(error)) return error;
  if (error.code !== ENGINE_PANIC) return new EngineFailure(error);
  crashed();
  return new EngineCrashed();
}

const reported = <T>(reply: Promise<T>) =>
  reply.catch((error: unknown) => Promise.reject(engineError(error)));
// --- /skall ---

async function send<T>(body: string): Promise<T> {
  const response = await fetch("/rpc", {
    method: "POST",
    headers: { "content-type": "application/json" },
    body,
  });
  if (!response.ok) throw new Error(`HTTP ${response.status}`);
  const reply = (await response.json()) as { ok?: T; error?: EngineError };
  if (reply.error !== undefined) throw engineError(reply.error);
  return reply.ok as T;
}

function post<T>(command: string, args: object): Promise<T> {
  // Argumentene leses nå, ikke når køen kommer til dem.
  const body = JSON.stringify({ command, args });
  const done = track();
  const reply = previous.then(() => send<T>(body));
  previous = reply.catch(() => undefined).then(done);
  return reply;
}

export function call<T>(command: string, args: object = {}): Promise<T> {
  if (!inApp) return post<T>(command, args);
  if (command === "close_window")
    return reported(invoke<T>(command, args as Record<string, unknown>));
  if (FILE_COMMANDS.includes(command)) return reported(invoke<T>("file", { command, args }));
  // Motorkommandoer køes i skallet og kjøres på en egen tråd; svaret kommer på kanalen.
  return new Promise<T>((resolve, reject) => {
    const reply = new Channel<{ ok?: T; error?: EngineError }>();
    reply.onmessage = (m) => (m.error != null ? reject(engineError(m.error)) : resolve(m.ok as T));
    invoke("engine", { command, args, reply }).catch(reject);
  });
}

// --- flyt ---
let hostFailed = (reason: unknown) => console.error(reason);
/** `handler` kalles hvis grensesnittet ikke får abonnert på en hendelse fra skallet. */
export const onHostFailure = (handler: (reason: unknown) => void) => void (hostFailed = handler);

/** Hendelser fra skallet. I nettleseren kommer de som DOM-hendelsen `skolecas:<navn>`. */
export function onHost<T>(event: "close-requested" | "menu", handler: (payload: T) => void) {
  if (!inApp) {
    const forward = (e: Event) => handler((e as CustomEvent<T>).detail);
    window.addEventListener(`skolecas:${event}`, forward);
    return () => window.removeEventListener(`skolecas:${event}`, forward);
  }
  // Uten abonnementet kommer f.eks. aldri spørsmålet ved lukking; det må brukeren få vite.
  const stop = listen<T>(event, (e) => handler(e.payload)).catch((reason) => void hostFailed(reason));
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
