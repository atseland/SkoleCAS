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
import Icon from "./components/Icon";
import MathKeyboard from "./components/MathKeyboard";
import RecoveryDialog from "./components/RecoveryDialog";
import Sidebar from "./components/Sidebar";
import ToolValueDialog from "./components/ToolValueDialog";
import Workspace from "./components/Workspace";
import { fileCommand } from "./files";
import { language, t } from "./i18n";
import { closeKeyboard, hideKeyboard, keyboardOpen, watchFocus } from "./keyboard";
import { app, setTool, tool } from "./layout";
import { documentState, fail, notice, redo, refresh, setNotice, undo } from "./state";
import { applyTheme } from "./theme";
import { cancel } from "./tools";
import { inApp, onHost } from "./transport";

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
        : { o: "open", n: "new", ",": "settings", p: "print" }[key];
    if (file) {
      event.preventDefault();
      if (!menuHandlesFiles) fileCommand(file);
      return;
    }
    // Tekstfelt har sin egen angring.
    const target = event.target;
    if (target instanceof HTMLInputElement && ["text", "number"].includes(target.type)) return;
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
      <Show when={notice()}>
        <div class="notice" role="alert">
          <span>{notice()}</span>
          <button
            type="button"
            class="icon-button"
            aria-label={t("common.close")}
            onClick={() => setNotice(undefined)}
          >
            <Icon name="close" />
          </button>
        </div>
      </Show>
      <div class="body">
        <Sidebar />
        <div class="content">
          <Workspace />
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
