// Oppgavefanene: en egen rad under toppfeltet. Velg en oppgave, legg til med «+», gi nytt navn med
// dobbeltklikk (eller F2), og slett med × (eller Delete). En oppgave med innhold slettes først
// etter et spørsmål, og slettingen kan angres fra beskjeden etterpå.
import { createSignal, For, onSettled, Show } from "solid-js";
import { onNewDocument } from "../documentScope";
import type { Task } from "../generated/dto";
import { t } from "../i18n";
import { deliveryMode, exportPdf, setDeliveryMode, type DeliveryMode } from "../delivery";
import { taskList } from "../state";
import { addTask, deleteTask, renameTask, selectTask, settledTask, switchingTask } from "../tasks";
import { leftWithWindow } from "../windowFocus";
import Dialog from "./Dialog";
import { ariaBool } from "../aria";
import "../styles/tasks.css";
import "../styles/answers.css";
import "../styles/delivery.css";

export default function TaskTabs() {
  const [editing, setEditing] = createSignal<number>();
  const [asking, setAsking] = createSignal<Task>();
  onSettled(() => onNewDocument(() => setEditing(undefined)));
  let row!: HTMLElement;

  const several = () => taskList().tasks.length > 1;
  /** «Mangler svar: a), c)» når oppgaven har deloppgaver uten svar (K9). */
  const missing = (task: Task) =>
    task.missing.length
      ? t("answers.tabMissing", { letters: task.missing.map((l) => `${l})`).join(", ") })
      : undefined;
  const focusTab = (id: number) =>
    queueMicrotask(() =>
      row.querySelector<HTMLElement>(`[role="tab"][data-task="${id}"]`)?.focus(),
    );

  async function remove(task: Task) {
    if (!several()) return;
    // Om den er tom, avgjøres etter at det halvskrevne (f.eks. Python som ikke er lagret) er sendt.
    const now = await settledTask(task.id);
    if (!now) return;
    if (now.empty) void deleteTask(now.id);
    else setAsking(now);
  }

  function finish(task: Task, field: HTMLInputElement, keep: boolean) {
    if (editing() !== task.id) return;
    setEditing(undefined);
    const name = field.value.trim();
    if (keep && name && name !== task.name) void renameTask(task.id, name);
    focusTab(task.id);
  }

  /** Piltastene flytter mellom fanene; Enter og mellomrom velger (knappens egen oppførsel). */
  function keys(event: KeyboardEvent, task: Task) {
    if (event.key === "F2") {
      event.preventDefault();
      setEditing(task.id);
      return;
    }
    if (event.key === "Delete") {
      event.preventDefault();
      void remove(task);
      return;
    }
    const tabs = [...row.querySelectorAll<HTMLElement>('[role="tab"]')];
    const at = tabs.indexOf(event.currentTarget as HTMLElement);
    const step = { ArrowRight: 1, ArrowLeft: -1 }[event.key];
    let next: number;
    if (step) next = (at + step + tabs.length) % tabs.length;
    else if (event.key === "Home") next = 0;
    else if (event.key === "End") next = tabs.length - 1;
    else return;
    event.preventDefault();
    tabs[next].focus();
  }

  return (
    <nav class="task-row" ref={row} aria-label={t("tasks.nav")}>
      <div class="task-tabs" role="tablist" aria-label={t("tasks.list")}>
        <For keyed={false} each={taskList().tasks}>
          {(task) => {
            const active = () => task().id === taskList().active;
            return (
              <div class={["task-tab", { active: active() }]}>
                <Show
                  when={editing() === task().id}
                  fallback={
                    <button
                      type="button"
                      class="fane"
                      role="tab"
                      data-task={task().id}
                      aria-selected={ariaBool(active())}
                      tabindex={active() ? 0 : -1}
                      title={t("tasks.renameHint")}
                      aria-description={missing(task())}
                      onClick={() => selectTask(task().id)}
                      onDblClick={() => setEditing(task().id)}
                      onKeyDown={(event) => keys(event, task())}
                    >
                      {task().name}
                      {/* Prikken endrer ikke fanens navn; skjermleseren får den som beskrivelse. */}
                      <Show when={missing(task())}>
                        {(text) => <span class="task-missing" aria-hidden="true" title={text()} />}
                      </Show>
                    </button>
                  }
                >
                  <input
                    class="task-name"
                    aria-label={t("tasks.name")}
                    value={task().name}
                    maxlength={100}
                    ref={(field) => queueMicrotask(() => (field.focus(), field.select()))}
                    onKeyDown={(event) => {
                      if (event.key === "Enter") finish(task(), event.currentTarget, true);
                      else if (event.key === "Escape") {
                        event.preventDefault();
                        finish(task(), event.currentTarget, false);
                      }
                    }}
                    // Vindusbytte lagrer ikke; navnet blir stående i feltet.
                    onBlur={(event) =>
                      !leftWithWindow(event) && finish(task(), event.currentTarget, true)
                    }
                  />
                </Show>
                {/* Krysset tar plass på alle fanene, så de ikke flytter seg når valget skifter (et
                    dobbeltklikk kunne ellers truffet krysset med andre klikk). Det vises på den
                    valgte når byttet er ferdig. */}
                <Show when={several()}>
                  <button
                    type="button"
                    class={[
                      "task-close",
                      { shown: active() && editing() !== task().id && !switchingTask() },
                    ]}
                    tabindex={-1}
                    aria-label={t("tasks.delete", { name: task().name })}
                    title={t("tasks.delete", { name: task().name })}
                    onClick={() => void remove(task())}
                  >
                    <svg class="ik" viewBox="0 0 24 24" aria-hidden="true">
                      <path d="M7 7l10 10M17 7 7 17" />
                    </svg>
                  </button>
                </Show>
              </div>
            );
          }}
        </For>
      </div>
      <button
        type="button"
        class="task-add"
        aria-label={t("tasks.add")}
        title={t("tasks.add")}
        onClick={addTask}
      >
        <svg class="ik" viewBox="0 0 24 24" aria-hidden="true">
          <path d="M12 5v14M5 12h14" />
        </svg>
      </button>
      <span class="fyll" />
      {/* Arbeid eller sidene slik de leveres (K10, U3), og eksporten som hovedhandling. */}
      <div class="delivery-actions">
        <div class="segment" role="group" aria-label={t("delivery.view")}>
          <For each={["work", "pdf"] as DeliveryMode[]}>
            {(mode) => (
              <button
                type="button"
                aria-pressed={ariaBool(deliveryMode() === mode)}
                onClick={() => setDeliveryMode(mode)}
              >
                {t(mode === "work" ? "delivery.work" : "delivery.preview")}
              </button>
            )}
          </For>
        </div>
        <button type="button" class="tekstknapp primar" onClick={() => void exportPdf()}>
          {t("delivery.export")}
        </button>
      </div>
      <Show when={asking()}>
        {(task) => (
          <Dialog
            title={t("tasks.confirmTitle", { name: task().name })}
            onCancel={() => setAsking(undefined)}
          >
            <p>{t("tasks.confirmText")}</p>
            <div class="actions">
              <button type="button" onClick={() => setAsking(undefined)}>
                {t("common.cancel")}
              </button>
              <button
                type="button"
                class="primary"
                autofocus
                onClick={() => {
                  // Før dialogen lukkes: etterpå kan `task()` ikke leses.
                  const { id } = task();
                  setAsking(undefined);
                  void deleteTask(id);
                }}
              >
                {t("tasks.deleteYes")}
              </button>
            </div>
          </Dialog>
        )}
      </Show>
    </nav>
  );
}
