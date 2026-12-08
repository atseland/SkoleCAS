// Python-delappen: to kort med en delelinje mellom. Editoren (filfaner, kode og bunnlinje) til venstre,
// resultatet (Kjør, status, Tøm og utskrift) til høyre. Panelet vises av Workspace; filene og
// filvelgerne går gjennom ../python/store.ts.
//
// Tastatur: Ctrl/⌘+Enter og Shift+Enter kjører, Ctrl/⌘+. stopper, F6 og Shift+F6 bytter mellom
// editor, kjørestripe og resultat, Alt+F8 går til feillinjen, F8 til neste merknad fra sanntidssjekken.
import "../styles/python.css";
import { createMemo, createSignal, createUniqueId, onCleanup, onMount, Show, untrack } from "solid-js";
import { t } from "../i18n";
import { PythonRunner, type FigureData, type UserFile, type WrittenFile } from "../python/runner";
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
import { logError } from "../transport";
import { createAnnouncer } from "../python/announcer";
import { createConsole } from "../python/consoleModel";
import { figureText } from "../python/figureText";
import PythonConsole, { seconds } from "./PythonConsole";
import type { ImageSource } from "./PythonFigureActions";
import PythonSendDialog from "./PythonSendDialog";
import PythonViewMenu from "./PythonViewMenu";
import PythonFileMenu from "./PythonFileMenu";
import PythonEditor, { type EditorDocument, type EditorHandle } from "./PythonEditor";
import PythonFileTabs, { FILE_TYPES, invalidName, tabId } from "./PythonFileTabs";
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
const extension = (name: string) => name.split(".").pop()?.toLowerCase() ?? "";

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
  /** Feillinjen fra forrige kjøring, i hovedprogrammet ("") eller en annen fil. */
  const [errorAt, setErrorAt] = createSignal<{ file: string; line: number; word: string | null } | null>(null);
  /** Elevens andre filer: egne moduler og data. */
  const [files, setFiles] = createSignal<UserFile[]>([]);
  /** Fila som vises i editoren; "" er hovedprogrammet. */
  const [active, setActive] = createSignal("");
  const [waitingFor, setWaitingFor] = createSignal<string | null>(null);
  const [stale, setStale] = createSignal(false);
  const [ranOnce, setRanOnce] = createSignal(false);
  /** Navnet programmet har i dokumentet; en åpnet fil beholder ikke sitt eget navn. */
  const fileName = () => MAIN_FILE;
  /** Programmet er hentet fra dokumentet; editoren vises først da. */
  const [loaded, setLoaded] = createSignal(false);
  const [saved, setSaved] = createSignal(false);
  /** Rust har avvist programmet og filene: utkastet står her, men er ikke lagret i dokumentet. */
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
  let filesTimer: ReturnType<typeof setTimeout> | undefined;
  let stopWaiting: (() => void) | undefined;
  let pendingCode: string | null = null;
  let filesPending = false;
  /** Meldingen om avvist lagring som står framme, så den kan trekkes når lagringen går gjennom. */
  let rejectionNotice: (() => string) | undefined;
  /** Programmet slik det er lagret; teksten i editoren er nyere når eleven har skrevet. */
  let mainCode = t("python.example");
  const tabPrefix = createUniqueId();
  const editorPanel = createUniqueId();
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
      }
      else if (next === "waiting") setWaitingFor(output.lastLine());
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
      output.push({ kind: "figure", url: URL.createObjectURL(png), png, width, height, n, alt: figureText(n, description), data, layout, description, ...origin });
    },
    loading(waiting) {
      setLoading(waiting.length > 0 ? waiting : null);
      // Skjermleseren får det samme som statuslinjen viser.
      if (waiting.length > 0) announcer.say(t("python.phase.loading", { packages: waiting.join(", ") }));
    },
    packages: setPackages,
  });

  onMount(() => {
    // Det eleven skriver her, sendes litt senere; lukking skal vente på det.
    checkBeforeClosing();
    runner.start().catch(() => setPhase("failed"));
    void loadPython().then((program) => {
      if (program.main !== null) mainCode = program.main;
      setFiles(program.files);
      setLoaded(true);
      // Et utkast Rust avviste før panelet ble bygd opp igjen, sendes på nytt så feilen vises.
      if (pythonRejected()) void persist();
    });
    window.addEventListener("pagehide", flushSaves);
    // Lagre, åpne og lukke venter på det eleven har skrevet.
    stopWaiting = onPendingEdits(() => {
      flushSaves();
      return pythonSaved();
    });
  });
  onCleanup(() => {
    stopWaiting?.();
    flushSaves();
    window.removeEventListener("pagehide", flushSaves);
    runner.dispose();
    clearInterval(clock);
  });

  const busy = () => queued() || phase() === "running" || phase() === "waiting";

  /** Tilstanden chipet viser: venter programmet på et svar, er det egen tilstand. */
  const shownPhase = (): Phase => (queued() ? "preparing" : waitingFor() !== null ? "waiting" : phase());

  function status() {
    if (waitingFor() !== null) return t("python.phase.waiting");
    switch (phase()) {
      case "preparing":
        return queued() ? t("python.phase.queued") : t("python.phase.preparing");
      case "running": {
        const packages = loading();
        if (packages) return t("python.phase.loading", { packages: packages.join(", ") });
        return elapsed() >= SHOW_TIME_S ? t("python.phase.runningFor", { seconds: elapsed() }) : t("python.phase.running");
      }
      case "done":
        return t("python.phase.doneIn", { seconds: seconds(finishedIn()) });
      case "error": {
        const line = errorAt()?.line;
        return line ? t("python.phase.errorAt", { line }) : t("python.phase.error");
      }
      case "stopped":
        return stoppedAt() ? t("python.phase.stoppedAt", { line: stoppedAt()! }) : t("python.phase.stopped");
      default:
        return t(`python.phase.${phase()}`);
    }
  }

  async function run() {
    if (busy() || !editor || phase() === "failed") return;
    const code = editor.getCode();
    const sent = files();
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

    const result = await runner.run(code, sent);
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
      const { line, file } = result.error;
      const text = file ? sent.find((f) => f.name === file)?.text : code;
      const source = line && text !== undefined ? (text.split("\n")[line - 1] ?? null) : null;
      output.push({ kind: "error", error: result.error, source });
      setErrorAt(
        line
          ? { file: file ?? "", line, word: result.error.kind === "NameError" || result.error.kind === "UnboundLocalError" ? result.error.name : null }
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
    if (answered && (document.activeElement === consoleBox || document.activeElement === document.body))
      editor.focus();
    answered = false;
    setRuns((n) => n + 1);
  }

  function summary() {
    if (lines === 0 && figures === 0) return t("python.say.nothing");
    const parts = [];
    if (lines > 0) parts.push(lines === 1 ? t("python.say.oneLine") : t("python.say.manyLines", { n: lines }));
    if (figures > 0) parts.push(figures === 1 ? t("python.say.oneFigure") : t("python.say.manyFigures", { n: figures }));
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

  /** Gå til en linje i hovedprogrammet ("") eller en annen fil. */
  function goToLine(line: number, file = "") {
    if (active() !== file) setActive(file);
    queueMicrotask(() => editor?.goToLine(line));
  }

  function onEdit(key: string, text: string) {
    if (ranOnce() && !busy()) setStale(true);
    if (key === "") {
      setSaved(false);
      clearTimeout(saveTimer);
      pendingCode = text;
      saveTimer = setTimeout(flushSaves, 400);
    } else {
      setFiles((list) => list.map((f) => (f.name === key ? { name: key, text } : f)));
      storeFiles();
    }
  }

  function storeFiles() {
    clearTimeout(filesTimer);
    filesPending = true;
    filesTimer = setTimeout(flushSaves, 400);
  }

  /** Skriv det som venter på å bli lagret, også når vinduet lukkes eller lastes på nytt. Et avvist
   * utkast sendes på nytt hver gang, så Lagre og Ny får samme feil igjen i stedet for en kvittering. */
  function flushSaves() {
    clearTimeout(saveTimer);
    clearTimeout(filesTimer);
    if (pendingCode !== null) mainCode = pendingCode;
    const changed = pendingCode !== null || filesPending;
    pendingCode = null;
    filesPending = false;
    if (changed || rejected()) void persist();
  }

  /** Send programmet og filene til dokumentet. Avvises de, blir utkastet stående i panelet, med
   * markering og melding, og sendes på nytt ved neste endring eller lagring. */
  async function persist() {
    try {
      await savePython({ main: mainCode, files: files() });
    } catch (reason) {
      logError(reason);
      setRejected(true);
      const notice = () => t("python.notStored", { reason: String(reason) });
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

  /** Filer programmet skrev: tekstfiler blir faner, andre kan lastes ned. */
  function receiveFiles(written: WrittenFile[]) {
    for (const file of written) {
      const exists = files().some((f) => f.name === file.name);
      if (file.text !== null && FILE_TYPES.includes(extension(file.name)) && invalidName(file.name, []) === null) {
        const text = file.text;
        if (exists) {
          setFiles((list) => list.map((f) => (f.name === file.name ? { name: f.name, text } : f)));
          editor?.setText(file.name, text);
        } else setFiles((list) => [...list, { name: file.name, text }]);
        output.push({ kind: "file", name: file.name, changed: exists, bytes: null });
      } else {
        const bytes = file.bytes ?? new TextEncoder().encode(file.text ?? "");
        output.push({ kind: "file", name: file.name, changed: exists, bytes });
      }
    }
    if (written.length) storeFiles();
  }

  function createFile(name: string) {
    const problem = invalidName(name, [fileName(), ...files().map((f) => f.name)]);
    if (problem) return problem;
    setFiles((list) => [...list, { name, text: "" }]);
    storeFiles();
    setActive(name);
    queueMicrotask(() => editor?.focus());
    return null;
  }

  async function importFile() {
    let file;
    try {
      file = await openFile("data");
    } catch (reason) {
      // Navn, størrelse og tegnsett sjekkes i Rust, som gir en melding på elevens språk.
      announcer.alert(String(reason));
      return false;
    }
    if (!file) return false;
    const exists = files().some((f) => f.name === file.name);
    const problem = exists ? null : invalidName(file.name, [fileName(), ...files().map((f) => f.name)]);
    if (problem) {
      announcer.alert(problem);
      return false;
    }
    if (exists) {
      setFiles((list) => list.map((f) => (f.name === file.name ? file : f)));
      editor?.setText(file.name, file.text);
    } else setFiles((list) => [...list, file]);
    storeFiles();
    setActive(file.name);
    return true;
  }

  function deleteFile(name: string) {
    setActive("");
    setFiles((list) => list.filter((f) => f.name !== name));
    editor?.forget(name);
    storeFiles();
    announcer.say(t("python.files.deleted", { name }));
    queueMicrotask(() => root.querySelector<HTMLElement>('[role="tab"][aria-selected="true"]')?.focus());
  }

  /** Dokumentet editoren viser. Teksten leses bare når fila vises første gang. */
  const shownDocument = createMemo<EditorDocument>(
    () => {
      if (!loaded()) return undefined as unknown as EditorDocument;
      const key = active();
      const name = key === "" ? fileName() : key;
      const text = untrack(() => (key === "" ? mainCode : (files().find((f) => f.name === key)?.text ?? "")));
      return { key, text, python: key === "" || key.endsWith(".py"), label: `${t("python.editor")}, ${name}` };
    },
    undefined as unknown as EditorDocument,
    { equals: (a, b) => a?.key === b?.key && a?.label === b?.label },
  );

  /** Lagre en binærfil gjennom Rust; en feil (navn, størrelse) leses opp i stedet for å forsvinne. */
  const saveFile = (name: string, bytes: Uint8Array | Blob) =>
    saveBytes(name, bytes).catch((reason) => {
      announcer.alert(String(reason));
      return false;
    });

  /** Kopier figuren eller tegningen som bilde. */
  async function copyFigure(n: number, png: ImageSource) {
    const ok = await copyImage(Promise.resolve(png()));
    announcer.say(ok ? t("python.say.copiedFigure", { n }) : t("python.say.copyFailed"));
    return ok;
  }

  async function saveFigure(n: number, png: ImageSource) {
    await saveFile(`${baseName(fileName())}-${t("python.figureFile")}-${n}.png`, await png());
  }

  /** «Kopier som bilde», med kjøring først når koden er endret siden sist. */
  function copySheet() {
    if (busy() || !ranOnce()) return;
    const image = (stale() ? run() : Promise.resolve()).then(() => sheetImage(output.chunks(), seconds));
    // Bildet går rett inn i utklippstavla mens klikket fortsatt gjelder; tegningen skjer etterpå.
    void copyImage(image).then(async (ok) => {
      const blob = ok ? null : await image.catch(() => null);
      if (blob) void saveFile(`${baseName(fileName())}-${t("python.sheetFile")}.png`, blob);
      announcer.say(ok ? t("python.say.copiedSheet") : blob ? t("python.say.savedInstead") : t("python.say.copyFailed"));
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

  /** «Bytt til radius»: rett navnet på feillinjen, i fila feilen står i. */
  function fixName(line: number, wrong: string, right: string, file = "") {
    if (active() !== file) setActive(file);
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
      if (at) goToLine(at.line, at.file);
    }
  }

  /** Åpne et program fra maskinen; det erstatter hovedprogrammet. */
  async function openProgram() {
    if (busy()) return;
    try {
      const file = await openFile("program");
      if (!file || !editor) return;
      setActive("");
      editor.setCode(file.text);
      output.clear();
      setStale(false);
      setRanOnce(false);
      setSaved(true);
    } catch (reason) {
      announcer.alert(String(reason));
    }
  }

  /** Lagre fila som vises som .py (eller datafila) gjennom filvelgeren. */
  function exportShown() {
    if (!editor) return;
    const key = active();
    const saving = key === "" ? exportFile(fileName(), editor.getCode()) : exportFile(key, editor.getText(key) ?? "");
    saving.then((done) => done && key === "" && setSaved(true), (reason) => announcer.alert(String(reason)));
  }

  props.ref?.({ open: openProgram, save: exportShown });

  // «{esc} og så {tab} går ut av editoren»: tastene settes inn som egne elementer.
  const leaveHint = () => t("python.leaveHint", { esc: "\u0001", tab: "\u0002" }).split(/[\u0001\u0002]/);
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
          <PythonFileTabs
            idPrefix={tabPrefix}
            panelId={editorPanel}
            mainName={fileName()}
            files={files().map((f) => f.name)}
            active={active()}
            onSelect={setActive}
            onCreate={createFile}
            onImport={importFile}
          />
          <span class="python-strip-gap" />
          <Show when={rejected()}>
            <span class="statuschip feil">{t("python.file.rejected")}</span>
          </Show>
          <span class="python-file-state visually-hidden">
            {rejected() ? t("python.file.rejected") : saved() ? t("python.file.saved") : t("python.file.backup")}
          </span>
          <PythonViewMenu />
          <PythonFileMenu
            canOpen={!busy()}
            onOpen={() => void openProgram()}
            onExport={exportShown}
            copy={stale() ? "runAndCopy" : "copy"}
            canCopy={ranOnce() && !busy() && phase() !== "failed"}
            onCopy={copySheet}
            deletable={active() === "" ? null : active()}
            onDelete={deleteFile}
          />
        </div>
        <div class="python-editor" role="tabpanel" id={editorPanel} aria-labelledby={tabId(tabPrefix, active())}>
          <Show when={loaded()}>
            <PythonEditor
              document={shownDocument()}
              onChange={onEdit}
              onRun={() => void run()}
              errorLine={errorAt()?.file === active() ? errorAt()!.line : null}
              errorWord={errorAt()?.file === active() ? errorAt()!.word : null}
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
            hint={phase() === "running" && elapsed() >= LONG_RUN_S ? t("python.phase.longRun") : null}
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
          onOpenFile={(name) => {
            setActive(name);
            queueMicrotask(() => editor?.focus());
          }}
          onDownload={(name, bytes) => void saveFile(name, bytes as Uint8Array)}
          onCopyFigure={copyFigure}
          onSaveFigure={saveFigure}
          onSendFigure={(n, data) => setSending({ n, data })}
          ref={(el) => (consoleBox = el)}
        />
      </div>
      <Show when={sending()}>
        {(figure) => (
          <PythonSendDialog
            n={figure().n}
            data={figure().data}
            onClose={() => setSending(null)}
          />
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
