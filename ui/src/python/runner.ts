// Hovedtrådens side av Python-kjøringen. Rammeverksfri: grensesnittet lytter på hendelsene og
// kaller run(), answer() og stop().
import {
  DATA_BYTES,
  type FigureData,
  type FigureLayout,
  type FigureDescription,
  type FromWorker,
  type PyError,
  type SharedBuffers,
  Slot,
  type ToWorker,
  type UserFile,
  type WrittenFile,
} from "./protocol";
import { sharedMemory } from "./shared";

export type {
  FigureData,
  FigureDescription,
  FigureLayout,
  PyError,
  UserFile,
  WrittenFile,
} from "./protocol";

export type RunnerState = "starting" | "ready" | "running" | "waiting" | "failed";

export interface RunnerEvents {
  state(state: RunnerState): void;
  output(stream: "stdout" | "stderr", text: string): void;
  figure(
    png: Blob,
    width: number,
    height: number,
    description: FigureDescription | null,
    data: FigureData | null,
    /** Aksene og seriene slik matplotlib har dem, til «Lettlest»; `null` for figurer som vises som originalen. */
    layout: FigureLayout | null,
    /** Hvor show() ble kalt: linjen (0 når den ikke er kjent) og fila (tom for hovedprogrammet). */
    origin: { line: number; file: string },
  ): void;
  /** En porsjon tegnekommandoer fra turtle, som JSON. */
  turtle(ops: string): void;
  /** Koden venter på en linje fra eleven (input()). Svar med answer(). */
  input(): void;
  /** Pakker kjøringen venter på før koden kjøres; tom liste når ventingen er over. */
  loading(packages: string[]): void;
  /** Pakkene som er lastet (bakgrunnslastingen og kjøringene legger til). */
  packages(loaded: string[]): void;
  /** Hvor langt workeren har kommet under oppstarten (feilsøking). */
  debug(text: string): void;
}

export interface RunResult {
  interrupted: boolean;
  /** Linjen som kjørte da eleven trykket Stopp, når den er kjent. */
  stoppedAt: number | null;
  error: PyError | null;
  /** Filer programmet lagde eller endret (tom når kjøringen ble avbrutt utenfra). */
  files: WrittenFile[];
}

/** Hvor lenge Stopp venter på at Python avbryter selv før workeren startes på nytt. */
const HARD_STOP_MS = 2000;
/** Hvor ofte avbruddet skrives på nytt mens Stopp venter. */
const REASSERT_MS = 100;

export class PythonRunner {
  private worker: Worker | null = null;
  private shared: SharedBuffers | null = null;
  private nextId = 1;
  private pending: { id: number; done: (result: RunResult) => void } | null = null;
  private ready: Promise<void> | null = null;
  private hardStop: ReturnType<typeof setTimeout> | undefined;
  private reassert: ReturnType<typeof setInterval> | undefined;
  private currentState: RunnerState = "starting";
  /** Python-versjonen, når workeren er klar. */
  python = "";
  /** Pakkene kjøringen som pågår, venter på. Stopp trenger ikke avbryte Python da, bare glemme koden. */
  private waitingForPackages = false;

  private readonly baseUrl: string;
  private readonly events: Partial<RunnerEvents>;

  constructor(baseUrl: string, events: Partial<RunnerEvents> = {}) {
    this.baseUrl = baseUrl;
    this.events = events;
  }

  /** input() og Stopp uten omstart virker (vinduet kan dele minne med workeren). */
  get canShareMemory() {
    return this.shared !== null;
  }

  get state() {
    return this.currentState;
  }

  private setState(state: RunnerState) {
    this.currentState = state;
    this.events.state?.(state);
  }

  /** Start Python. Trygg å kalle flere ganger. */
  start(): Promise<void> {
    if (this.ready) return this.ready;
    this.setState("starting");
    const control = sharedMemory(8);
    const data = sharedMemory(DATA_BYTES);
    const interrupt = sharedMemory(4);
    this.shared = control && data && interrupt ? { control, data, interrupt } : null;
    const worker = new Worker(new URL("./worker.ts", import.meta.url), { type: "module" });
    this.worker = worker;
    this.ready = new Promise<void>((resolve, reject) => {
      worker.onmessage = (event: MessageEvent<FromWorker>) => {
        const message = event.data;
        if (message.type === "ready") {
          this.python = message.python;
          this.setState("ready");
          resolve();
        } else if (message.type === "debug") {
          this.events.debug?.(message.text);
        } else if (message.type === "packages") {
          this.events.packages?.(message.loaded);
        } else if (message.type === "fatal") {
          this.setState("failed");
          reject(new Error(message.message));
        } else this.receive(message);
      };
      worker.onerror = (event) => {
        this.setState("failed");
        reject(new Error(event.message));
      };
    });
    this.send({ type: "init", baseUrl: this.baseUrl, shared: this.shared });
    return this.ready;
  }

  private send(message: ToWorker) {
    this.worker?.postMessage(message);
  }

  private receive(message: FromWorker) {
    if (!("id" in message) || message.id !== this.pending?.id) return; // Fra en stoppet kjøring.
    switch (message.type) {
      case "output":
        this.events.output?.(message.stream, message.text);
        break;
      case "turtle":
        this.events.turtle?.(message.ops);
        break;
      case "figure":
        this.events.figure?.(
          new Blob([message.png as Uint8Array<ArrayBuffer>], { type: "image/png" }),
          message.width,
          message.height,
          message.description,
          message.data,
          message.layout,
          { line: message.line, file: message.file },
        );
        break;
      case "loading":
        this.waitingForPackages = message.packages.length > 0;
        this.events.loading?.(message.packages);
        break;
      case "input":
        this.setState("waiting");
        this.events.input?.();
        break;
      case "done":
        this.finish({
          interrupted: message.interrupted,
          stoppedAt: message.stoppedAt,
          error: message.error,
          files: message.files,
        });
        break;
    }
  }

  private finish(result: RunResult) {
    clearTimeout(this.hardStop);
    clearInterval(this.reassert);
    const pending = this.pending;
    this.pending = null;
    this.waitingForPackages = false;
    if (this.currentState !== "starting" && this.currentState !== "failed") this.setState("ready");
    pending?.done(result);
  }

  /** Kjør koden. Én kjøring om gangen; et nytt kall mens noe kjører, avvises. */
  /** Kjør `code` som hovedprogram, med elevens andre filer (moduler og data) i arbeidsmappen. */
  async run(code: string, files: UserFile[] = []): Promise<RunResult> {
    if (this.pending) throw new Error("run() called while a run is pending");
    const id = this.nextId++;
    const result = new Promise<RunResult>((done) => (this.pending = { id, done }));
    await this.start();
    if (!this.isPending(id)) return result; // Stoppet mens Python startet.
    this.setState("running");
    this.send({ type: "run", id, code, files });
    return result;
  }

  private isPending(id: number) {
    return this.pending?.id === id;
  }

  /** Svar på input(). */
  answer(line: string) {
    if (!this.shared || this.currentState !== "waiting") return;
    const bytes = new TextEncoder().encode(line).slice(0, DATA_BYTES);
    new Uint8Array(this.shared.data).set(bytes);
    const control = new Int32Array(this.shared.control);
    Atomics.store(control, 1, bytes.length);
    Atomics.store(control, 0, Slot.Answered);
    Atomics.notify(control, 0);
    this.setState("running");
  }

  /** Stopp kjøringen. Python avbrytes med KeyboardInterrupt; svarer den ikke, startes den på nytt. */
  stop() {
    if (!this.pending) return;
    if (this.currentState === "starting") {
      // Koden er ikke sendt ennå: bare glem den, og la Python laste ferdig.
      this.finish({ interrupted: true, stoppedAt: null, error: null, files: [] });
      return;
    }
    if (this.waitingForPackages) {
      // Koden kjører ikke ennå, så det er ikke noe å avbryte: la lastingen gå ferdig i bakgrunnen og
      // si til workeren at koden ikke skal kjøres.
      this.send({ type: "cancel", id: this.pending.id });
      this.events.loading?.([]);
      this.finish({ interrupted: true, stoppedAt: null, error: null, files: [] });
      return;
    }
    if (this.shared) {
      const interrupt = new Int32Array(this.shared.interrupt);
      Atomics.store(interrupt, 0, 2); // SIGINT
      // Pyodide leser og nuller bufferet uten atomiske operasjoner, så et signal som kommer midt
      // imellom, går tapt. Skriv det på nytt til kjøringen er ferdig (målt: 4 av 15 tapt i WebKit).
      clearInterval(this.reassert);
      this.reassert = setInterval(() => {
        if (Atomics.load(interrupt, 0) === 0) Atomics.store(interrupt, 0, 2);
      }, REASSERT_MS);
      const control = new Int32Array(this.shared.control);
      if (Atomics.load(control, 0) === Slot.Waiting) {
        Atomics.store(control, 0, Slot.Cancelled);
        Atomics.notify(control, 0);
      }
      this.hardStop = setTimeout(() => this.restart(), HARD_STOP_MS);
    } else this.restart();
  }

  /** Avslutt workeren og start en ny. Brukes når Python ikke kan avbrytes. */
  private restart() {
    this.worker?.terminate();
    this.worker = null;
    this.ready = null;
    this.finish({ interrupted: true, stoppedAt: null, error: null, files: [] });
    void this.start().catch(() => {});
  }

  dispose() {
    clearTimeout(this.hardStop);
    clearInterval(this.reassert);
    this.worker?.terminate();
    this.worker = null;
    this.ready = null;
  }
}
