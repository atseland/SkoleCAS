import { createEffect, onSettled, Show } from "solid-js";
import A11yAnnouncer from "./components/A11yAnnouncer";
import "./styles/a11y.css";
import { showAppNotices } from "./appdata";
import CloseDialog from "./components/CloseDialog";
import ExamBanner from "./components/ExamBanner";
import SettingsDialogs from "./components/SettingsDialogs";
import { examActive, offerPendingLog, refreshExam, watchExam } from "./exam";
import { startPreferences } from "./prefs";
import "./styles/settings.css";
import CommandHelpDialog from "./components/CommandHelpDialog";
import CompletionLayer from "./components/CompletionLayer";
import "./styles/dynamics.css";
import AnimationExport from "./components/AnimationExportDialog";
import CustomToolDialogs from "./components/CustomToolDialogs";
import "./styles/custom-tools.css";
import AnswerPanel from "./components/AnswerPanel";
import { answersOpen } from "./choices";
import Header from "./components/Header";
import RecoveryDialog from "./components/RecoveryDialog";
import TaskTabs from "./components/TaskTabs";
import DeliveryPreview, { DeliveryPrint } from "./components/DeliveryPreview";
import { deliveryMode } from "./delivery";
import { switchingTask } from "./tasks";
import Toasts from "./components/Toasts";
import ToolValueDialog from "./components/ToolValueDialog";
import Workspace from "./components/Workspace";
import { documentEpoch, surfaceEpoch } from "./documentScope";
import { fileCommand } from "./files";
import type { MenuAction } from "./generated/contract";
import { language, t } from "./i18n";
import { closeKeyboard, hideKeyboard, keyboardOpen, watchFocus } from "./keyboard";
import { openHelp } from "./help";
import { onMac } from "./shortcuts";
import { CORE, hasColumn, selectTool, variantOf } from "./geometryTools";
import { app, graphicsShown, setTool, surfaceReady, tool } from "./layout";
import { documentState, redo, refresh, undo } from "./state";
import { applyTheme } from "./theme";
import { cancel } from "./tools";
import { inApp, onHost } from "./transport";
import { ariaBool } from "./aria";
// Sist, så reglene går foran de tidligere.
import "./styles/layout-ux.css";
import "./styles/utforsk.css";
import "./styles/egenskaper.css";
import "./styles/shell.css";
import "./styles/geometri.css";
import "./styles/dialog.css";

/** Inndata uten tekst å angre; alle andre felt har sin egen angring. */
const WITHOUT_TEXT = [
  "button",
  "checkbox",
  "color",
  "file",
  "image",
  "radio",
  "range",
  "reset",
  "submit",
];

const writes = (target: EventTarget | null) =>
  target instanceof HTMLTextAreaElement ||
  (target instanceof HTMLInputElement && !WITHOUT_TEXT.includes(target.type)) ||
  (target instanceof HTMLElement && target.isContentEditable);

export default function App() {
  createEffect(language, (lang) => {
    document.documentElement.lang = lang;
  });

  createEffect(app, () => void hideKeyboard(), { defer: true });
  // Et påbegynt verktøy avbrytes når et annet velges.
  createEffect(tool, () => void cancel(), { defer: true });
  createEffect(
    () => {
      const { name, dirty } = documentState();
      return `${name ?? t("document.untitled")}${dirty ? " •" : ""} – SkoleCAS`;
    },
    (title) => {
      document.title = title;
    },
  );

  // I appen på macOS tar menylinjen filhurtigtastene.
  const menuHandlesFiles = inApp && onMac();

  function shortcuts(event: KeyboardEvent) {
    // Dialoger håndterer tastene sine selv. Lagring virker bare fra Egenskaper: utenfor 3D skrives
    // de i en dialog, og det som står i feltene, kommer med (`onPendingEdits`). Fra «Lagre
    // endringene?» og de andre dialogene ville lagringen skje mens spørsmålet venter.
    const saving =
      (event.metaKey || event.ctrlKey) && !event.altKey && event.key.toLowerCase() === "s";
    const dialog = event.target instanceof Element ? event.target.closest("dialog") : null;
    if (dialog && !(saving && dialog.classList.contains("dialog-egenskaper"))) return;
    // Felt og menyer som selv bruker Escape, har allerede tatt den.
    if (event.key === "Escape" && !event.defaultPrevented && keyboardOpen()) {
      event.preventDefault();
      closeKeyboard();
      return;
    }
    // I «Forhåndsvis PDF» står arbeidet skjult under: snarveiene for det (verktøy, angring) virker
    // ikke, filsnarveiene og hjelpen gjør.
    const previewing = deliveryMode() === "pdf";
    // Escape avbryter det verktøyet holder på med, deretter går den tilbake til «Flytt».
    if (event.key === "Escape" && !event.defaultPrevented && !previewing && tool() !== "move") {
      event.preventDefault();
      void cancel().then((had) => had || setTool("move"));
      return;
    }
    // Kjerneverktøy 1–6 der verktøykolonnen vises; i felt og menyer er sifrene vanlige tegn.
    if (
      !previewing &&
      hasColumn() &&
      graphicsShown() &&
      /^[1-6]$/.test(event.key) &&
      !(event.metaKey || event.ctrlKey || event.altKey)
    ) {
      const into = event.target;
      const typing =
        writes(into) || into instanceof HTMLInputElement || into instanceof HTMLSelectElement;
      if (!typing && !(into instanceof Element && into.closest('[role="menu"], [role="dialog"]'))) {
        event.preventDefault();
        selectTool(variantOf(CORE[Number(event.key) - 1]));
        return;
      }
    }
    if (!(event.metaKey || event.ctrlKey) || event.altKey) return;
    const key = event.key.toLowerCase();
    // Hjelp og hurtigtaster: F1 virker i feltene selv, og ⇧⌘? er Macs tast for den.
    if (event.metaKey && event.key === "?") {
      event.preventDefault();
      void openHelp();
      return;
    }
    const others: Partial<Record<string, MenuAction>> = {
      o: "open",
      n: "new",
      ",": "settings",
      p: "print",
      e: "export",
    };
    const file: MenuAction | undefined =
      key === "s" ? (event.shiftKey ? "saveAs" : "save") : others[key];
    if (file) {
      event.preventDefault();
      if (!menuHandlesFiles) fileCommand(file);
      return;
    }
    // Tekstfelt har sin egen angring.
    if (previewing || writes(event.target)) return;
    if (key === "z") (event.shiftKey ? redo : undo)();
    else if (key === "y") redo();
    else return;
    event.preventDefault();
  }

  onSettled(() => {
    applyTheme();
    const unwatch = watchFocus();
    window.addEventListener("keydown", shortcuts);
    const unmenu = onHost<MenuAction>("menu", fileCommand);
    void refresh();
    void showAppNotices();
    const unexam = watchExam();
    void refreshExam().then(() => (void offerPendingLog(), startPreferences()));
    return () => {
      unexam();
      unmenu();
      unwatch();
      window.removeEventListener("keydown", shortcuts);
    };
  });

  return (
    <div class={["app", { examining: examActive() }]}>
      <ExamBanner />
      <Header />
      <TaskTabs />
      {/* Mens en annen oppgave hentes, viser arbeidsflaten ennå den forrige: den tar ikke imot noe. */}
      <div
        class={["body", { previewing: deliveryMode() === "pdf" }]}
        inert={switchingTask()}
        aria-busy={ariaBool(switchingTask())}
      >
        {/* Ligger over arbeidsflaten, så ingenting flytter seg. */}
        <Toasts />
        <div class="content" inert={deliveryMode() === "pdf"}>
          {/* Et nytt dokument og en annen flate (2D/3D) får en ny arbeidsflate. Mellom fanebyttet og
              svaret fra motoren står den tom: innholdet er ennå den forrige flatens. */}
          <Show when={surfaceReady() && `${documentEpoch()}.${surfaceEpoch()}`} keyed>
            {(_) => <Workspace />}
          </Show>
        </div>
        {/* Besvarelsen står ved siden av alle arbeidsområdene; den bygges på nytt med dokumentet. */}
        <Show when={answersOpen() && documentEpoch()} keyed>
          {(_) => <AnswerPanel />}
        </Show>
        {/* «Forhåndsvis PDF» ligger over arbeidet, som står urørt under. */}
        <Show when={deliveryMode() === "pdf" && documentEpoch()} keyed>
          {(_) => <DeliveryPreview />}
        </Show>
      </div>
      <DeliveryPrint />
      <ToolValueDialog />
      <CloseDialog />
      <RecoveryDialog />
      <SettingsDialogs />
      <CustomToolDialogs />
      <AnimationExport />
      <CompletionLayer />
      <CommandHelpDialog />
      <A11yAnnouncer />
    </div>
  );
}
