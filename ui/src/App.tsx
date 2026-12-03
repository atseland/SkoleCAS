import { createEffect, on, onCleanup, onMount, Show } from "solid-js";
// --- a11y ---
import A11yAnnouncer from "./components/A11yAnnouncer";
import "./styles/a11y.css";
// --- /a11y ---
import { api } from "./api";
// --- filer ---
import { showAppNotices } from "./appdata";
import CloseDialog from "./components/CloseDialog";
// --- settings/export/exam ---
import ExamBanner from "./components/ExamBanner";
import SettingsDialogs from "./components/SettingsDialogs";
import { examActive, offerPendingLog, refreshExam, watchExam } from "./exam";
import { startPreferences } from "./prefs";
import "./styles/settings.css";
// --- /settings/export/exam ---
// --- help ---
import CommandHelpDialog from "./components/CommandHelpDialog";
import CompletionLayer from "./components/CompletionLayer";
// --- /help ---
// --- ytelse ---
import "./styles/ytelse.css";
// --- /ytelse ---
// --- dynamics ---
import "./styles/dynamics.css";
// --- custom tools ---
import AnimationExport from "./components/AnimationExportDialog";
import CustomToolDialogs from "./components/CustomToolDialogs";
import "./styles/custom-tools.css";
// --- /custom tools ---
import Header from "./components/Header";
import MathKeyboard from "./components/MathKeyboard";
import RecoveryDialog from "./components/RecoveryDialog";
import Sidebar from "./components/Sidebar";
import Toasts from "./components/Toasts";
import ToolValueDialog from "./components/ToolValueDialog";
import Workspace from "./components/Workspace";
// --- flyt ---
import { documentEpoch } from "./documentScope";
// --- /flyt ---
import { fileCommand } from "./files";
import { language, t } from "./i18n";
import { closeKeyboard, hideKeyboard, keyboardOpen, watchFocus } from "./keyboard";
import { app, setTool, tool } from "./layout";
import { documentState, fail, redo, refresh, undo } from "./state";
import { applyTheme } from "./theme";
import { cancel } from "./tools";
import { inApp, onHost } from "./transport";
// --- layout-ux --- Sist, så reglene går foran de tidligere.
import "./styles/layout-ux.css";

/** Inndata uten tekst å angre; alle andre felt har sin egen angring. */
const WITHOUT_TEXT = ["button", "checkbox", "color", "file", "image", "radio", "range", "reset", "submit"];

const writes = (target: EventTarget | null) =>
  target instanceof HTMLTextAreaElement ||
  (target instanceof HTMLInputElement && !WITHOUT_TEXT.includes(target.type)) ||
  (target instanceof HTMLElement && target.isContentEditable);

export default function App() {
  createEffect(() => {
    document.documentElement.lang = language();
    api.setUntitledName(t("document.untitled")).catch(fail);
  });

  createEffect(on(app, hideKeyboard, { defer: true }));
  // Et påbegynt verktøy avbrytes når et annet velges.
  createEffect(on(tool, () => void cancel(), { defer: true }));
  createEffect(() => {
    const { name, dirty } = documentState();
    document.title = `${name ?? t("document.untitled")}${dirty ? " •" : ""} – SkoleCAS`;
  });

  // I appen på macOS tar menylinjen filhurtigtastene.
  const menuHandlesFiles = inApp && navigator.platform.startsWith("Mac");

  function shortcuts(event: KeyboardEvent) {
    // Dialoger håndterer tastene sine selv.
    if (event.target instanceof Element && event.target.closest("dialog")) return;
    // Felt og menyer som selv bruker Escape, har allerede tatt den.
    if (event.key === "Escape" && !event.defaultPrevented && keyboardOpen()) {
      event.preventDefault();
      closeKeyboard();
      return;
    }
    // Escape avbryter det verktøyet holder på med, deretter går den tilbake til «Flytt».
    if (event.key === "Escape" && !event.defaultPrevented && tool() !== "move") {
      event.preventDefault();
      void cancel().then((had) => had || setTool("move"));
      return;
    }
    if (!(event.metaKey || event.ctrlKey) || event.altKey) return;
    const key = event.key.toLowerCase();
    const file =
      key === "s"
        ? event.shiftKey
          ? "saveAs"
          : "save"
        : { o: "open", n: "new", ",": "settings", p: "print", e: "export" }[key];
    if (file) {
      event.preventDefault();
      if (!menuHandlesFiles) fileCommand(file);
      return;
    }
    // Tekstfelt har sin egen angring.
    if (writes(event.target)) return;
    if (key === "z") (event.shiftKey ? redo : undo)();
    else if (key === "y") redo();
    else return;
    event.preventDefault();
  }

  onMount(() => {
    applyTheme();
    const unwatch = watchFocus();
    window.addEventListener("keydown", shortcuts);
    const unmenu = onHost<string>("menu", fileCommand);
    onCleanup(() => {
      unmenu();
      unwatch();
      window.removeEventListener("keydown", shortcuts);
    });
    void refresh();
    // --- filer ---
    void showAppNotices();
    // --- settings/export/exam ---
    onCleanup(watchExam());
    void refreshExam().then(() => (void offerPendingLog(), startPreferences()));
    // --- /settings/export/exam ---
  });

  return (
    <div class="app" classList={{ examining: examActive() }}>
      <ExamBanner />
      <Header />
      <div class="body">
        <Sidebar />
        {/* --- layout-ux --- Ligger over arbeidsflaten, så ingenting flytter seg. */}
        <Toasts />
        <div class="content">
          {/* --- flyt --- Et nytt dokument får en ny arbeidsflate. */}
          <Show when={documentEpoch()} keyed>
            {(_) => <Workspace />}
          </Show>
          <Show when={keyboardOpen()}>
            <MathKeyboard />
          </Show>
        </div>
      </div>
      <ToolValueDialog />
      <CloseDialog />
      <RecoveryDialog />
      <SettingsDialogs />
      {/* --- custom tools --- */}
      <CustomToolDialogs />
      {/* --- animation export --- */}
      <AnimationExport />
      {/* --- help --- */}
      <CompletionLayer />
      <CommandHelpDialog />
      {/* --- /help --- */}
      {/* --- a11y --- */}
      <A11yAnnouncer />
    </div>
  );
}
