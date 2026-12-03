import { createEffect, on, onCleanup, onMount, Show } from "solid-js";
import { api } from "./api";
import CloseDialog from "./components/CloseDialog";
import Header from "./components/Header";
import Icon from "./components/Icon";
import MathKeyboard from "./components/MathKeyboard";
import Sidebar from "./components/Sidebar";
import Workspace from "./components/Workspace";
import { language, t } from "./i18n";
import { closeKeyboard, hideKeyboard, keyboardOpen, watchFocus } from "./keyboard";
import { app } from "./layout";
import { fail, notice, redo, refresh, setNotice, undo } from "./state";
import { applyTheme } from "./theme";

export default function App() {
  createEffect(() => {
    document.documentElement.lang = language();
    api.setUntitledName(t("document.untitled")).catch(fail);
  });

  createEffect(on(app, hideKeyboard, { defer: true }));

  function shortcuts(event: KeyboardEvent) {
    // Dialoger håndterer tastene sine selv.
    if (event.target instanceof Element && event.target.closest("dialog")) return;
    // Felt og menyer som selv bruker Escape, har allerede tatt den.
    if (event.key === "Escape" && !event.defaultPrevented && keyboardOpen()) {
      event.preventDefault();
      closeKeyboard();
      return;
    }
    if (!(event.metaKey || event.ctrlKey) || event.altKey) return;
    const key = event.key.toLowerCase();
    if (key === "s") {
      event.preventDefault();
      api
        .saveDocument()
        .then(refresh)
        .catch((reason) => setNotice(t("save.failed", { reason: String(reason) })));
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
    onCleanup(() => {
      unwatch();
      window.removeEventListener("keydown", shortcuts);
    });
    void refresh();
  });

  return (
    <div class="app">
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
      <CloseDialog />
    </div>
  );
}
