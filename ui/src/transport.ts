// Veien til motoren: Tauri-kommandoer i appen, HTTP mot testserveren i nettleseren
// (crates/skolecas-api/examples/e2e_server.rs).
import { Channel, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { ENGINE_PANIC, FILE_COMMANDS, type Command } from "./generated/contract";
import type { EngineError, SurfaceKind } from "./generated/dto";
import { errorText, t } from "./i18n";
import { carriedThroughQueues, serial } from "./queue";

export const inApp = "__TAURI_INTERNALS__" in window;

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
const posts = serial();

/** Motorens svar på en kommando som fikk panic (crates/skolecas-api/src/guard.rs). */

/** Kallet ble stoppet av en feil i motoren. Den har ryddet opp og tar imot nye kommandoer. */
export class EngineCrashed {
  toString() {
    return t("engine.crashed");
  }
}

/** Motoren avviste kallet. `String()` gir teksten på valgt språk. */
export class EngineFailure {
  readonly error: EngineError;

  constructor(error: EngineError) {
    this.error = error;
  }
  toString() {
    return errorText(this.error);
  }
}

const isEngineError = (error: unknown): error is EngineError =>
  typeof error === "object" && error !== null && "code" in error && "message" in error;

/**
 * Teksten eleven ser for en avvist handling, på valgt språk. Motorens feil kommer som
 * [`EngineFailure`] eller [`EngineCrashed`]; skallet og nettet kan gi `Error` eller tekst. Alt annet
 * får den generelle meldingen, så eleven aldri ser «[object Object]» (E26).
 */
export function reasonText(reason: unknown): string {
  if (reason instanceof EngineFailure || reason instanceof EngineCrashed) return reason.toString();
  if (isEngineError(reason)) return errorText(reason);
  if (reason instanceof Error) return reason.message;
  if (typeof reason === "string") return reason;
  return t("engine.crashed");
}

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

function post<T>(command: Command, args: object): Promise<T> {
  // Argumentene leses nå, ikke når køen kommer til dem.
  const body = JSON.stringify({ command, args });
  const done = track();
  const reply = posts(() => send<T>(body));
  void reply.then(done, done);
  return reply;
}

// Flaten et kall gjelder. Hver motorkommando får den med som `surface`, så motoren kjører den på den
// flaten uansett hvilken som er valgt der nå (`rpc::call`). Valget (`set_surface`) styrer bare hva
// `ui_snapshot` viser og hvor bevegelser ender; ingen kommando skal avhenge av det.
let surfaceSource: () => SurfaceKind = () => "plane";
/** `get` gir flaten som vises; kall uten annen beskjed gjelder den. Settes av `state.ts`. */
export const onSurfaceSource = (get: () => SurfaceKind) => void (surfaceSource = get);

let pinned: SurfaceKind | undefined;
/** Flaten et kall gjelder nå: den `onSurface` har satt, ellers den som vises. */
export const currentSurface = (): SurfaceKind => pinned ?? surfaceSource();

/**
 * Kjør `work` slik at motorkommandoene den sender først (før første `await`), gjelder `surface`.
 * Køene i `queue.ts` gjør dette selv med flaten som gjaldt da oppgaven ble lagt inn, så en sending
 * som venter, ikke havner på en flate brukeren har gått videre til.
 */
export function onSurface<T>(surface: SurfaceKind, work: () => T): T {
  const before = pinned;
  pinned = surface;
  try {
    return work();
  } finally {
    pinned = before;
  }
}

// Oppgaven et kall er sendt fra, på samme måte som flaten: hver kommando får den med som `task`, og
// motoren avviser kallet hvis en annen oppgave er valgt da det kommer fram (`rpc::check_task`). Et
// kall som ligger i kø eller er underveis når oppgaven byttes, treffer da ikke den nye.
let taskSource: () => number = () => 0;
/** `get` gir id-en til oppgaven som vises (0 før den er kjent). Settes av `state.ts`. */
export const onTaskSource = (get: () => number) => void (taskSource = get);

let pinnedTask: number | undefined;
const currentTask = (): number => pinnedTask ?? taskSource();

function onTask<T>(task: number, work: () => T): T {
  const before = pinnedTask;
  pinnedTask = task;
  try {
    return work();
  } finally {
    pinnedTask = before;
  }
}

carriedThroughQueues(() => {
  const surface = currentSurface();
  const task = currentTask();
  return (work) => onSurface(surface, () => onTask(task, work));
});

/** Oppgaven kallet er sendt fra, når den er kjent. */
function withTask(args: object): object {
  const task = currentTask();
  if (Array.isArray(args) || task === 0 || "task" in args) return args;
  return { ...args, task };
}

/** `set_surface` har selv et argument som heter `surface`; filkommandoene gjelder hele dokumentet. */
function onItsSurface(command: Command, args: object): object {
  if (command === "set_surface" || Array.isArray(args) || "surface" in args) return withTask(args);
  return withTask({ ...args, surface: currentSurface() });
}

export function call<T>(command: Command, args: object = {}): Promise<T> {
  // Skallets egne kommandoer (`SHELL_COMMANDS`) går ikke til motoren.
  if (inApp && (command === "close_window" || command === "check_before_closing"))
    return reported(invoke<T>(command, args as Record<string, unknown>));
  if (inApp && FILE_COMMANDS.includes(command))
    return reported(invoke<T>("file", { command, args: withTask(args) }));
  const sent = onItsSurface(command, args);
  if (!inApp) return post<T>(command, sent);
  // Motorkommandoer køes i skallet og kjøres på en egen tråd; svaret kommer på kanalen.
  return new Promise<T>((resolve, reject) => {
    const reply = new Channel<{ ok?: T; error?: EngineError }>();
    reply.onmessage = (m) => (m.error != null ? reject(engineError(m.error)) : resolve(m.ok as T));
    invoke("engine", { command, args: sent, reply }).catch(reject);
  });
}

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
  const stop = listen<T>(event, (e) => handler(e.payload)).catch((reason: unknown) => {
    hostFailed(reason);
    return undefined;
  });
  return () => void stop.then((unlisten) => unlisten?.());
}

/** Skriv en feil til skallets logg (stderr). I nettleseren finnes ingen. */
export function logError(reason: unknown) {
  if (!inApp) return;
  const text =
    reason instanceof Error ? `${reason.message}\n${reason.stack ?? ""}` : String(reason);
  void invoke("log_frontend_error", { text }).catch(() => undefined);
}

/** Skaler hele grensesnittet. */
export function setZoom(factor: number) {
  if (inApp) void invoke("set_zoom", { factor }).catch(() => undefined);
  else document.documentElement.style.zoom = factor === 1 ? "" : String(factor);
}

/** Åpne en lenke fra Om-visningen i nettleseren. Skallet åpner bare adressene i NOTICE, og ingen
 * under eksamen. Utenfor appen er lenken en vanlig lenke, så dette kalles bare i appen. */
export const openNoticeLink = (url: string): Promise<void> =>
  invoke<void>("open_notice_link", { url });

/** Vis systemets utskriftsdialog. */
export const printPage = (): Promise<void> =>
  inApp ? invoke<void>("print_page") : Promise.resolve(window.print());
