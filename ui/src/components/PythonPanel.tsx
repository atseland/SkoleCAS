// Python-delappen: to kort med en delelinje mellom. Editoren (programmet, kode og bunnlinje) til
// venstre, resultatet (Kjør, status, Tøm og utskrift) til høyre. Panelet vises av Workspace; hver
// oppgave har ett program, og det og filvelgerne går gjennom ../python/store.ts.
//
// Tastatur: Ctrl/⌘+Enter og Shift+Enter kjører, Ctrl/⌘+. stopper, F6 og Shift+F6 bytter mellom
// editor, kjørestripe og resultat, Alt+F8 går til feillinjen, F8 til neste merknad fra sanntidssjekken.
import "../styles/python.css";
import { createMemo, createSignal, createUniqueId, onSettled, Show } from "solid-js";
import { t } from "../i18n";
import { PythonRunner, type FigureData, type WrittenFile } from "../python/runner";
import { onPendingEdits } from "../documentScope";
import {
  checkBeforeClosing,
  copyImage,
  exportFile,
  loadPython,
  MAIN_FILE,
  openFile,
  pythonRejected,
  pythonSaved,
  savePython,
  saveBytes,
} from "../python/store";
import { dismissNotice, warnUser } from "../toast";
import { logError, reasonText } from "../transport";
import { createAnnouncer } from "../python/announcer";
import { createConsole } from "../python/consoleModel";
import { figureText } from "../python/figureText";
import PythonConsole, { seconds } from "./PythonConsole";
import type { ImageSource } from "./PythonFigureActions";
import PythonSendDialog from "./PythonSendDialog";
import PythonViewMenu from "./PythonViewMenu";
import PythonFileMenu from "./PythonFileMenu";
import PythonEditor, { type EditorDocument, type EditorHandle } from "./PythonEditor";
import { errorAnnouncement } from "./PythonErrorCard";
import PythonRunStrip, { type Phase } from "./PythonRunStrip";
import PythonSplitter from "./PythonSplitter";
import { settings } from "./pythonSettings";
import { sheetImage } from "../python/sheetImage";
import { TurtleScene } from "../python/turtleScene";

/** Pyodide og pakkene ligger ved siden av appen (se scripts/fetch-pyodide.mjs). */
const PYODIDE_URL = new URL("pyodide/", document.baseURI).href;
/** Etter så lenge vises brukt tid, og etter LONG_RUN_S et rolig hint om Stopp. */
const SHOW_TIME_S = 2;
const LONG_RUN_S = 30;

const baseName = (file: string) => file.replace(/\.py$/i, "");

/** Det Arkiv-menyen kan be panelet om (koples til menyen i en senere bølge). «Ny» er dokumentets. */
export interface PanelCommands {
  open(): Promise<void>;
  save(): void;
}

export default function PythonPanel(props: { ref?: (commands: PanelCommands) => void }) {
  const [phase, setPhase] = createSignal<Phase>("preparing");
  const [queued, setQueued] = createSignal(false);
  const [loading, setLoading] = createSignal<string[] | null>(null);
  /** Pakkene Python har lastet (bakgrunnen og kjøringene); testene og feilsøking leser dem. */
  const [packages, setPackages] = createSignal<string[]>([]);
  /** Figuren eleven vil sende til grafikk, mens dialogen er åpen. */
  const [sending, setSending] = createSignal<{ n: number; data: FigureData } | null>(null);
  const [elapsed, setElapsed] = createSignal(0);
  /** Feillinjen fra forrige kjøring i programmet. */
  const [errorAt, setErrorAt] = createSignal<{ line: number; word: string | null } | null>(null);
  const [waitingFor, setWaitingFor] = createSignal<string | null>(null);
  const [stale, setStale] = createSignal(false);
  const [ranOnce, setRanOnce] = createSignal(false);
  /** Navnet programmet har i dokumentet; en åpnet fil beholder ikke sitt eget navn. */
  const fileName = () => MAIN_FILE;
  /** Programmet er hentet fra dokumentet; editoren vises først da. */
  const [loaded, setLoaded] = createSignal(false);
  const [saved, setSaved] = createSignal(false);
  /** Rust har avvist programmet: utkastet står her, men er ikke lagret i dokumentet. */
  const [rejected, setRejected] = createSignal(false);
  /** Markørens plass i fila som vises, til bunnlinjen. */
  const [position, setPosition] = createSignal({ line: 1, column: 1 });
  const [editorFocused, setEditorFocused] = createSignal(false);
  /** Resultatet har hele bredden (dobbeltklikk på delelinjen); editoren er skjult. */
  const [full, setFull] = createSignal(false);
  /** Sekunder kjøringen brukte, og linjen Stopp falt på, til statuschipet. */
  const [finishedIn, setFinishedIn] = createSignal(0);
  const [stoppedAt, setStoppedAt] = createSignal<number | null>(null);
  /** Antall fullførte kjøringer; testene venter på at tallet øker. */
  const [runs, setRuns] = createSignal(0);
  const announcer = createAnnouncer(settings.verbosity);
  const output = createConsole();

  let editor: EditorHandle | undefined;
  let consoleBox: HTMLDivElement | undefined;
  let strip: HTMLDivElement | undefined;
  let root!: HTMLDivElement;
  let saveTimer: ReturnType<typeof setTimeout> | undefined;
  let pendingCode: string | null = null;
  /** Meldingen om avvist lagring som står framme, så den kan trekkes når lagringen går gjennom. */
  let rejectionNotice: (() => string) | undefined;
  /** Programmet slik det er lagret; teksten i editoren er nyere når eleven har skrevet. */
  let mainCode = t("python.example");
  const codeSide = createUniqueId();
  let clock: ReturnType<typeof setInterval> | undefined;
  let figures = 0;
  let lines = 0;
  let answered = false;
  /** Turtle-tegningen i kjøringen som pågår, hvis programmet tegner. */
  let scene: TurtleScene | undefined;

  const runner = new PythonRunner(PYODIDE_URL, {
    state(next) {
      if (next === "running") {
        setQueued(false);
        setPhase("running");
      } else if (next === "waiting") setWaitingFor(output.lastLine());
      else if (next === "starting" && !queued()) setPhase("preparing");
      else if (next === "ready" && phase() === "preparing" && !queued()) setPhase("ready");
      else if (next === "failed") setPhase("failed");
    },
    output(stream, text) {
      setLoading(null);
      lines += (text.match(/\n/g) ?? []).length;
      output.push({ kind: stream, text });
      announcer.output(text);
    },
    turtle(ops) {
      if (!scene) {
        scene = new TurtleScene();
        output.push({ kind: "turtle", scene, n: ++figures });
      }
      scene.add(ops);
    },
    figure(png, width, height, description, data, layout, origin) {
      const n = ++figures;
      output.push({
        kind: "figure",
        url: URL.createObjectURL(png),
        png,
        width,
        height,
        n,
        alt: figureText(n, description),
        data,
        layout,
        description,
        ...origin,
      });
    },
    loading(waiting) {
      setLoading(waiting.length > 0 ? waiting : null);
      // Skjermleseren får det samme som statuslinjen viser.
      if (waiting.length > 0)
        announcer.say(t("python.phase.loading", { packages: waiting.join(", ") }));
    },
    packages: setPackages,
  });

  onSettled(() => {
    // Det eleven skriver her, sendes litt senere; lukking skal vente på det.
    checkBeforeClosing();
    runner.start().catch(() => setPhase("failed"));
    void loadPython().then((program) => {
      if (program !== null) mainCode = program;
      setLoaded(true);
      // Et utkast Rust avviste før panelet ble bygd opp igjen, sendes på nytt så feilen vises.
      if (pythonRejected()) void persist();
    });
    window.addEventListener("pagehide", flushSaves);
    // Lagre, åpne og lukke venter på det eleven har skrevet.
    const stopWaiting = onPendingEdits(() => {
      flushSaves();
      return pythonSaved();
    });
    return () => {
      stopWaiting();
      flushSaves();
      window.removeEventListener("pagehide", flushSaves);
      runner.dispose();
      clearInterval(clock);
    };
  });

  const busy = () => queued() || phase() === "running" || phase() === "waiting";

  /** Tilstanden chipet viser: venter programmet på et svar, er det egen tilstand. */
  const shownPhase = (): Phase =>
    queued() ? "preparing" : waitingFor() !== null ? "waiting" : phase();

  function status() {
    if (waitingFor() !== null) return t("python.phase.waiting");
    switch (phase()) {
      case "preparing":
        return queued() ? t("python.phase.queued") : t("python.phase.preparing");
      case "running": {
        const packages = loading();
        if (packages) return t("python.phase.loading", { packages: packages.join(", ") });
        return elapsed() >= SHOW_TIME_S
          ? t("python.phase.runningFor", { seconds: elapsed() })
          : t("python.phase.running");
      }
      case "done":
        return t("python.phase.doneIn", { seconds: seconds(finishedIn()) });
      case "error": {
        const line = errorAt()?.line;
        return line ? t("python.phase.errorAt", { line }) : t("python.phase.error");
      }
      case "stopped": {
        const line = stoppedAt();
        return line ? t("python.phase.stoppedAt", { line }) : t("python.phase.stopped");
      }
      // Fast tekst uten tall eller linje. «waiting» er fanget over når programmet venter på svar.
      case "ready":
      case "waiting":
      case "failed":
        return t(`python.phase.${phase()}`);
    }
  }

  async function run() {
    if (busy() || !editor || phase() === "failed") return;
    const code = editor.getCode();
    output.clear();
    announcer.reset();
    setErrorAt(null);
    setStale(false);
    setRanOnce(true);
    setLoading(null);
    figures = 0;
    lines = 0;
    const started = performance.now();
    setElapsed(0);
    clearInterval(clock);
    clock = setInterval(() => setElapsed(Math.floor((performance.now() - started) / 1000)), 1000);
    if (runner.state === "starting") setQueued(true);
    else setPhase("running");
    announcer.say(t("python.say.running"));

    const result = await runner.run(code);
    scene?.finish();
    scene = undefined;
    receiveFiles(result.files);

    clearInterval(clock);
    setQueued(false);
    setLoading(null);
    setWaitingFor(null);
    const took = (performance.now() - started) / 1000;
    setFinishedIn(took);
    setStoppedAt(result.stoppedAt);
    if (result.error) {
      // Feil i en modul fra Python selv har en fil; linjen der hører ikke til programmet.
      const { file } = result.error;
      const line = file ? null : result.error.line;
      const source = line ? (code.split("\n")[line - 1] ?? null) : null;
      output.push({ kind: "error", error: result.error, source });
      setErrorAt(
        line
          ? {
              line,
              word:
                result.error.kind === "NameError" || result.error.kind === "UnboundLocalError"
                  ? result.error.name
                  : null,
            }
          : null,
      );
      setPhase("error");
      announcer.alert(errorAnnouncement(result.error));
    } else if (result.interrupted) {
      output.push({ kind: "end", status: "stopped", seconds: took, line: result.stoppedAt });
      setPhase(runner.state === "starting" ? "preparing" : "stopped");
      announcer.say(t("python.say.stopped"));
    } else {
      output.push({ kind: "end", status: "done", seconds: took, line: null });
      setPhase("done");
      announcer.say(t("python.say.done", { summary: summary() }));
    }
    output.flush();
    // Fokus som sto i svarfeltet (eller ble liggende i resultatet etter svaret), går tilbake til koden.
    if (
      answered &&
      (document.activeElement === consoleBox || document.activeElement === document.body)
    )
      editor.focus();
    answered = false;
    setRuns((n) => n + 1);
  }

  function summary() {
    if (lines === 0 && figures === 0) return t("python.say.nothing");
    const parts = [];
    if (lines > 0)
      parts.push(lines === 1 ? t("python.say.oneLine") : t("python.say.manyLines", { n: lines }));
    if (figures > 0)
      parts.push(
        figures === 1 ? t("python.say.oneFigure") : t("python.say.manyFigures", { n: figures }),
      );
    return parts.join(", ");
  }

  function stop() {
    if (busy()) runner.stop();
  }

  function answer(line: string) {
    output.push({ kind: "answer", text: `${line}\n` });
    lines += 1;
    answered = true;
    setWaitingFor(null);
    // Svarfeltet forsvinner; fokus venter i resultatet til neste spørsmål eller til kjøringen er ferdig.
    consoleBox?.focus();
    runner.answer(line);
  }

  /** Gå til en linje i programmet. */
  function goToLine(line: number) {
    queueMicrotask(() => editor?.goToLine(line));
  }

  function onEdit(_key: string, text: string) {
    if (ranOnce() && !busy()) setStale(true);
    setSaved(false);
    clearTimeout(saveTimer);
    pendingCode = text;
    saveTimer = setTimeout(flushSaves, 400);
  }

  /** Skriv det som venter på å bli lagret, også når vinduet lukkes eller lastes på nytt. Et avvist
   * utkast sendes på nytt hver gang, så Lagre og Ny får samme feil igjen i stedet for en kvittering. */
  function flushSaves() {
    clearTimeout(saveTimer);
    const changed = pendingCode !== null;
    if (pendingCode !== null) mainCode = pendingCode;
    pendingCode = null;
    if (changed || rejected()) void persist();
  }

  /** Send programmet til oppgaven. Avvises det, blir utkastet stående i panelet, med markering og
   * melding, og sendes på nytt ved neste endring eller lagring. */
  async function persist() {
    try {
      await savePython(mainCode);
    } catch (reason) {
      logError(reason);
      setRejected(true);
      const notice = () => t("python.notStored", { reason: reasonText(reason) });
      if (rejectionNotice) dismissNotice(rejectionNotice);
      rejectionNotice = notice;
      warnUser(notice);
      announcer.alert(notice());
      return;
    }
    setRejected(false);
    if (rejectionNotice) dismissNotice(rejectionNotice);
    rejectionNotice = undefined;
  }

  /** Filer programmet skrev, kan lastes ned. De lagres ikke i dokumentet. */
  function receiveFiles(written: WrittenFile[]) {
    for (const file of written) {
      const bytes = file.bytes ?? new TextEncoder().encode(file.text ?? "");
      output.push({ kind: "file", name: file.name, changed: false, bytes });
    }
  }

  /** Programmet editoren viser. Teksten leses bare når det vises første gang. */
  const shownDocument = createMemo<EditorDocument>(
    () => {
      if (!loaded()) return undefined as unknown as EditorDocument;
      return {
        key: "",
        text: mainCode,
        python: true,
        label: `${t("python.editor")}, ${fileName()}`,
      };
    },
    {
      // Før programmet er lastet, er verdien `undefined` (se over), selv om typen sier noe annet.
      equals: (a: EditorDocument | undefined, b: EditorDocument | undefined) =>
        a?.key === b?.key && a?.label === b?.label,
    },
  );

  /** Lagre en binærfil gjennom Rust; en feil (navn, størrelse) leses opp i stedet for å forsvinne. */
  const saveFile = (name: string, bytes: Uint8Array | Blob) =>
    saveBytes(name, bytes).catch((reason) => {
      announcer.alert(reasonText(reason));
      return false;
    });

  /** Kopier figuren eller tegningen som bilde. */
  async function copyFigure(n: number, png: ImageSource) {
    const ok = await copyImage(Promise.resolve(png()));
    announcer.say(ok ? t("python.say.copiedFigure", { n }) : t("python.say.copyFailed"));
    return ok;
  }

  /** Lagre figuren som PNG. Lages ikke bildet, leses feilen opp, som når lagringen feiler. */
  async function saveFigure(n: number, png: ImageSource) {
    let image: Blob;
    try {
      image = await png();
    } catch (reason) {
      announcer.alert(reasonText(reason));
      return;
    }
    await saveFile(`${baseName(fileName())}-${t("python.figureFile")}-${n}.png`, image);
  }

  /** «Kopier som bilde», med kjøring først når koden er endret siden sist. */
  function copySheet() {
    if (busy() || !ranOnce()) return;
    const image = (stale() ? run() : Promise.resolve()).then(() =>
      sheetImage(output.chunks(), seconds),
    );
    // Bildet går rett inn i utklippstavla mens klikket fortsatt gjelder; tegningen skjer etterpå.
    void copyImage(image).then(async (ok) => {
      const blob = ok ? null : await image.catch(() => null);
      if (blob) void saveFile(`${baseName(fileName())}-${t("python.sheetFile")}.png`, blob);
      announcer.say(
        ok
          ? t("python.say.copiedSheet")
          : blob
            ? t("python.say.savedInstead")
            : t("python.say.copyFailed"),
      );
    });
  }

  /** Tøm resultatet. Koden og filene står som de er. */
  function clearOutput() {
    if (busy()) return;
    output.clear();
    setErrorAt(null);
    setStale(false);
    setRanOnce(false);
    if (phase() === "done" || phase() === "error" || phase() === "stopped") setPhase("ready");
    announcer.say(t("python.say.cleared"));
  }

  /** «Bytt til radius»: rett navnet på feillinjen. */
  function fixName(line: number, wrong: string, right: string) {
    queueMicrotask(() => editor?.fixName(line, wrong, right));
  }

  /** F6: editor → kjørestripe → resultat → editor. */
  function cycle(backwards: boolean) {
    const regions = [
      () => editor?.focus(),
      () => strip?.querySelector<HTMLElement>("button")?.focus(),
      () => consoleBox?.focus(),
    ];
    const active = document.activeElement;
    const current = root.querySelector(".python-code")?.contains(active)
      ? 0
      : strip?.contains(active)
        ? 1
        : consoleBox?.parentElement?.contains(active)
          ? 2
          : -1;
    const next = current === -1 ? 0 : (current + (backwards ? 2 : 1)) % 3;
    regions[next]();
  }

  function onKeyDown(event: KeyboardEvent) {
    if (event.defaultPrevented) return;
    const mod = event.ctrlKey || event.metaKey;
    if (mod && event.key === "Enter") {
      event.preventDefault();
      void run();
    } else if (mod && event.key === ".") {
      event.preventDefault();
      stop();
    } else if (event.key === "F6") {
      event.preventDefault();
      cycle(event.shiftKey);
    } else if (event.altKey && event.key === "F8") {
      event.preventDefault();
      const at = errorAt();
      if (at) goToLine(at.line);
    }
  }

  /** Åpne et program fra maskinen; det erstatter programmet i oppgaven. */
  async function openProgram() {
    if (busy()) return;
    try {
      const file = await openFile();
      if (!file || !editor) return;
      editor.setCode(file.text);
      output.clear();
      setStale(false);
      setRanOnce(false);
      setSaved(true);
    } catch (reason) {
      announcer.alert(reasonText(reason));
    }
  }

  /** Lagre programmet som .py gjennom filvelgeren. */
  function exportShown() {
    if (!editor) return;
    exportFile(fileName(), editor.getCode()).then(
      (done) => done && setSaved(true),
      (reason) => announcer.alert(reasonText(reason)),
    );
  }

  // oxlint-disable-next-line solid/reactivity -- som en ref: kalles én gang når panelet lages
  props.ref?.({ open: openProgram, save: exportShown });

  // «{esc} og så {tab} går ut av editoren»: tastene settes inn som egne elementer.
  const leaveHint = () =>
    t("python.leaveHint", { esc: "\u0001", tab: "\u0002" })
      .split("\u0001")
      .flatMap((part) => part.split("\u0002"));
  const showSplit = () => settings.layout() !== "stacked";

  return (
    <div
      class="python-panel"
      ref={root}
      data-phase={phase()}
      data-runs={runs()}
      data-rejected={rejected() ? "" : undefined}
      data-packages={packages().join(",")}
      data-layout={settings.layout()}
      data-full={full() ? "" : undefined}
      style={{
        "--split-code": `${settings.split()}`,
        "--split-output": `${100 - settings.split()}`,
      }}
      onKeyDown={onKeyDown}
    >
      <div class="kort python-code-card" id={codeSide}>
        <div class="korthode python-head">
          <span class="python-program-name">{fileName()}</span>
          <span class="python-strip-gap" />
          <Show when={rejected()}>
            <span class="statuschip feil">{t("python.file.rejected")}</span>
          </Show>
          <span class="python-file-state visually-hidden">
            {rejected()
              ? t("python.file.rejected")
              : saved()
                ? t("python.file.saved")
                : t("python.file.backup")}
          </span>
          <PythonViewMenu />
          <PythonFileMenu
            canOpen={!busy()}
            onOpen={() => void openProgram()}
            onExport={exportShown}
            copy={stale() ? "runAndCopy" : "copy"}
            canCopy={ranOnce() && !busy() && phase() !== "failed"}
            onCopy={copySheet}
          />
        </div>
        <div class="python-editor">
          <Show when={loaded()}>
            <PythonEditor
              document={shownDocument()}
              onChange={onEdit}
              onRun={() => void run()}
              errorLine={errorAt()?.line ?? null}
              errorWord={errorAt()?.word ?? null}
              completion={{ enabled: settings.completion(), keywords: settings.keywords() }}
              liveCheck={settings.liveCheck()}
              wrap={settings.wrap()}
              onAnnounce={(text) => announcer.say(text)}
              onPosition={(line, column) => setPosition({ line, column })}
              onFocusChange={setEditorFocused}
              ref={(handle) => (editor = handle)}
            />
          </Show>
        </div>
        <div class="kodefot">
          <Show when={editorFocused()}>
            <span class="python-leave-hint" aria-hidden="true">
              <span class="tast">{t("python.key.esc")}</span>
              {leaveHint()[1]}
              <span class="tast">{"Tab"}</span>
              {leaveHint()[2]}
            </span>
          </Show>
          <p id="python-editor-hint" class="visually-hidden">
            {t("python.editorHint")}
          </p>
          <span class="python-position">{t("python.position", position())}</span>
        </div>
      </div>
      <Show when={showSplit()}>
        <PythonSplitter
          value={settings.split()}
          controls={codeSide}
          full={full()}
          onChange={settings.setSplit}
          onToggleFull={() => setFull(!full())}
        />
      </Show>
      <div class="kort python-result-card">
        <div class="python-strip-wrap" ref={strip}>
          <PythonRunStrip
            phase={shownPhase()}
            file={fileName()}
            status={status()}
            hint={
              phase() === "running" && elapsed() >= LONG_RUN_S ? t("python.phase.longRun") : null
            }
            canRun={!busy() && phase() !== "failed"}
            canStop={busy()}
            canClear={!busy() && output.chunks().length > 0}
            onRun={() => void run()}
            onStop={stop}
            onClear={clearOutput}
          />
        </div>
        <PythonConsole
          chunks={output.chunks()}
          waitingFor={waitingFor()}
          stale={stale()}
          empty={!ranOnce()}
          onAnswer={answer}
          onGoTo={goToLine}
          onFix={fixName}
          onDownload={(name, bytes) => void saveFile(name, bytes)}
          onCopyFigure={copyFigure}
          onSaveFigure={(n, png) => void saveFigure(n, png)}
          onSendFigure={(n, data) => setSending({ n, data })}
          ref={(el) => (consoleBox = el)}
        />
      </div>
      <Show when={sending()}>
        {(figure) => (
          <PythonSendDialog n={figure().n} data={figure().data} onClose={() => setSending(null)} />
        )}
      </Show>
      <div class="visually-hidden" aria-live="polite">
        {announcer.politeText()}
      </div>
      <div class="visually-hidden" role="alert">
        {announcer.alertText()}
      </div>
    </div>
  );
}
