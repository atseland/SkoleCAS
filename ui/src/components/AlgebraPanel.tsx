import { createMemo, createSignal, For, Show } from "solid-js";
import { api, type ObjectDto } from "../api";
import { t } from "../i18n";
import { change, objects } from "../state";
import { announceObjects } from "../a11y";
import AlgebraRow from "./AlgebraRow";
import InputError, { type SourcedFailure } from "./InputError";

export default function AlgebraPanel() {
  let list!: HTMLOListElement;
  let field!: HTMLInputElement;
  const [input, setInput] = createSignal("");
  const [error, setError] = createSignal<SourcedFailure>();
  const [selected, setSelected] = createSignal<number>();
  let busy = false;

  // Radene følger id-en, så en rad beholder fokus og tilstand når innholdet hentes på nytt.
  const ids = createMemo(() => objects().map((o) => o.id));
  const byId = createMemo(() => new Map(objects().map((o) => [o.id, o])));
  const current = () => (ids().includes(selected()!) ? selected() : ids()[0]);

  const rows = () => [...list.querySelectorAll<HTMLElement>("[data-row]")];

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    const source = input();
    if (busy || source.trim() === "") return;
    busy = true;
    const result = await change(api.evalInput(source));
    busy = false;
    if (!result) return;
    if (result.status === "error") {
      setError({ ...result, source });
    } else {
      setError(undefined);
      setInput("");
      setSelected(result.object.id);
      // --- a11y ---
      void announceObjects(t("a11y.added"), [result.object.id]);
      list.querySelector(`[aria-current="true"]`)?.scrollIntoView({ block: "nearest" });
    }
  }

  async function remove(id: number) {
    const at = ids().indexOf(id);
    await change(api.deleteObject(id));
    const next = rows()[Math.min(at, rows().length - 1)];
    if (next) next.focus();
    else field.focus();
  }

  function navigate(event: KeyboardEvent) {
    const all = rows();
    const at = all.indexOf(event.target as HTMLElement);
    if (at < 0) return;
    if (event.key === "ArrowDown") (all[at + 1] ?? field).focus();
    else if (event.key === "ArrowUp") all[at - 1]?.focus();
    else if (event.key === "Home") all[0]?.focus();
    else if (event.key === "End") all.at(-1)?.focus();
    else return;
    event.preventDefault();
  }

  return (
    <div class="panel-body">
      <ol ref={list} class="objects" aria-label={t("algebra.list")} onKeyDown={navigate}>
        <For each={ids()}>
          {(id) => {
            // Beholder siste verdi mens en slettet rad ryddes bort.
            const first = byId().get(id)!;
            const object = createMemo<ObjectDto>((last) => byId().get(id) ?? last, first);
            return (
              <AlgebraRow
                object={object()}
                selected={current() === id}
                onSelect={() => setSelected(id)}
                onRemove={() => void remove(id)}
              />
            );
          }}
        </For>
      </ol>
      <Show when={ids().length === 0}>
        <p class="hint">{t("algebra.empty")}</p>
      </Show>
      <Show when={error()}>{(e) => <InputError error={e()} id="algebra-error" />}</Show>
      <form class="input-row" onSubmit={submit}>
        <input
          ref={field}
          // --- help ---
          data-complete="algebra"
          role="combobox"
          aria-autocomplete="list"
          aria-expanded="false"
          aria-controls="completions"
          data-math
          type="text"
          class="field"
          value={input()}
          onInput={(e) => {
            setInput(e.currentTarget.value);
            // --- layout-ux --- Feilen gjaldt det som stod der før.
            setError(undefined);
          }}
          onKeyDown={(event) => {
            if (event.key === "ArrowUp") {
              event.preventDefault();
              rows().at(-1)?.focus();
            }
          }}
          placeholder={t("algebra.placeholder")}
          aria-label={t("algebra.input")}
          aria-invalid={error() !== undefined}
          aria-describedby={error() ? "algebra-error" : undefined}
          autocomplete="off"
          autocapitalize="off"
          spellcheck={false}
        />
        <button type="submit" class="primary">
          {t("algebra.add")}
        </button>
      </form>
    </div>
  );
}
