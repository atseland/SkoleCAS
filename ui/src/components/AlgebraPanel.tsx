import { createMemo, createSignal, For, Show } from "solid-js";
import { api, type ObjectDto } from "../api";
import { documentEpoch } from "../documentScope";
import { flowApi, informStep } from "../flow";
import { errorText, t } from "../i18n";
import { casRows, change, objects } from "../state";
import { inform } from "../toast";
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
    const born = documentEpoch();
    const before = new Map(objects().map((o) => [o.id, o.text]));
    const result = await change(api.evalInput(source));
    busy = false;
    if (!result || born !== documentEpoch()) return;
    // --- flyt --- Er det skrevet videre mens svaret ventet, beholdes det nye.
    const unchanged = input() === source;
    if (result.status === "error") {
      if (unchanged) setError({ ...result, source });
    } else {
      setError(undefined);
      if (unchanged) setInput("");
      setSelected(result.object.id);
      // --- flyt --- En ny definisjon med samme navn erstatter den gamle; det sies fra om.
      const old = before.get(result.object.id);
      if (old !== undefined && old !== result.object.text) {
        informStep(t("flow.redefined", { name: result.object.name ?? old }));
      }
      // --- a11y ---
      void announceObjects(t("a11y.added"), [result.object.id]);
      list.querySelector(`[aria-current="true"]`)?.scrollIntoView({ block: "nearest" });
    }
  }

  async function remove(id: number) {
    const at = ids().indexOf(id);
    const report = await change(flowApi.deleteReporting(id));
    // --- flyt --- Forsvant det mer enn det som ble slettet, sies det hva.
    const others = report?.dependents ?? [];
    if (report && others.length > 0) {
      const key = others.length === 1 ? "flow.deletedOne" : "flow.deletedMany";
      const values = { name: report.name, count: others.length, others: others.join(", ") };
      informStep(t(key, values), report.revision);
    }
    const next = rows()[Math.min(at, rows().length - 1)];
    if (next) next.focus();
    else field.focus();
  }

  // --- flyt --- Definisjoner som bare finnes i CAS: navn og raden de står på.
  const casOnly = createMemo(() => {
    const here = new Set(objects().map((o) => o.name));
    const found = new Map<string, number>();
    for (const row of casRows()) {
      if (!row.defines) continue;
      if (row.shown) here.add(row.defines);
      else found.set(row.defines, row.row);
    }
    return [...found].filter(([name]) => !here.has(name));
  });

  async function showRow(row: number) {
    const result = await change(api.casShow(row, true));
    if (result?.status === "error") inform(errorText(result), "error");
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
      <Show when={casOnly().length > 0}>
        <div class="cas-only">
          <p class="hint">{t("flow.casOnly")}</p>
          <ul>
            <For each={casOnly()}>
              {([name, row]) => (
                <li>
                  <code>{name}</code>
                  <button type="button" class="chip" onClick={() => void showRow(row)}>
                    {t("flow.casShow", { name })}
                  </button>
                </li>
              )}
            </For>
          </ul>
        </div>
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
