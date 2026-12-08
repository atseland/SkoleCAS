import { createEffect, createMemo, createSignal, For, Show } from "solid-js";
import { api, type ObjectDto } from "../api";
import { composerRequest, fillComposer, setComposerRequest } from "../composer";
import { documentEpoch } from "../documentScope";
import { flowApi, informStep } from "../flow";
import { errorText, t } from "../i18n";
import { casRows, change, objects } from "../state";
import { inform } from "../toast";
import { announceObjects } from "../a11y";
import { GROUPS, folded, groupLabel, groupOf, sorting, toggleGroup, type Group } from "../sorting";
import AlgebraRow from "./AlgebraRow";
import Formula from "./Formula";
import InputError, { type SourcedFailure } from "./InputError";
import Komponist from "./Komponist";
import { createSlidersKey, makeSlidersLabel, undefinedNames } from "../sliders";

/** Eksemplene i den tomme listen: tekst som settes i feltet, og hva slags objekt det blir. */
const EXAMPLES = [
  { text: "f(x) = x^2 - 2", latex: "f(x) = x^{2} - 2", kind: "function" },
  { text: "A = (1, 2)", latex: "A = (1,\\, 2)", kind: "point" },
  { text: "a = 1", latex: "a = 1", kind: "slider" },
  { text: "x^2 + y^2 = 9", latex: "x^{2} + y^{2} = 9", kind: "circle" },
] as const;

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

  /** Listen slik den vises: objektene i rekkefølge, eller i grupper med overskrift etter type. */
  const entries = createMemo<string[]>(() => {
    if (sorting() === "order") return ids().map(String);
    const found = new Map<Group, number[]>();
    for (const object of objects()) {
      const group = groupOf(object);
      found.set(group, [...(found.get(group) ?? []), object.id]);
    }
    return GROUPS.filter((g) => found.has(g)).flatMap((g) => [
      `group:${g}`,
      ...(folded().has(g) ? [] : found.get(g)!.map(String)),
    ]);
  });
  const countOf = (group: Group) => objects().filter((o) => groupOf(o) === group).length;

  const rows = () => [...list.querySelectorAll<HTMLElement>("[data-row]")];

  // Analyser-menyen kan be om en tekst i feltet («Integral …»).
  createEffect(() => {
    const request = composerRequest();
    if (!request) return;
    setComposerRequest(undefined);
    setInput(request.text);
    setError(undefined);
    queueMicrotask(() => {
      field.focus();
      field.setSelectionRange(request.text.length, request.text.length);
    });
  });

  /** Sender inntastingen; knappen i feilen «ikke definert» sender den på nytt med `createSliders`. */
  async function send(source: string, createSliders: boolean) {
    if (busy || source.trim() === "") return;
    busy = true;
    const born = documentEpoch();
    const before = new Map(objects().map((o) => [o.id, o.text]));
    const result = await change(api.evalInput(source, createSliders));
    busy = false;
    if (!result || born !== documentEpoch()) return;
    // Er det skrevet videre mens svaret ventet, beholdes det nye.
    const unchanged = input() === source;
    if (result.status === "error") {
      if (unchanged) setError({ ...result, source });
    } else {
      setError(undefined);
      if (unchanged) setInput("");
      setSelected(result.object.id);
      // En ny definisjon med samme navn erstatter den gamle; det sies fra om.
      const old = before.get(result.object.id);
      if (old !== undefined && old !== result.object.text) {
        const name = result.object.name ?? old;
        informStep(() => t("flow.redefined", { name }));
      }
      void announceObjects(t("a11y.added"), [result.object.id]);
      list.querySelector(`[aria-current="true"]`)?.scrollIntoView({ block: "nearest" });
    }
  }

  async function remove(id: number) {
    const at = ids().indexOf(id);
    const report = await change(flowApi.deleteReporting(id));
    // Forsvant det mer enn det som ble slettet, sies det hva.
    const others = report?.dependents ?? [];
    if (report && others.length > 0) {
      const key = others.length === 1 ? "flow.deletedOne" : "flow.deletedMany";
      const values = { name: report.name, count: others.length, others: others.join(", ") };
      informStep(() => t(key, values), report.revision);
    }
    const next = rows()[Math.min(at, rows().length - 1)];
    if (next) next.focus();
    else field.focus();
  }

  // Definisjoner som bare finnes i CAS: navn og raden de står på.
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
    if (result?.status !== "error") return;
    const names = undefinedNames(result);
    // Navn som ikke er definert, kan bli glidere hvis brukeren sier ja.
    const offer =
      names.length > 0
        ? {
            action: {
              label: () => makeSlidersLabel(names),
              run: () => void change(api.casShow(row, true, true)),
            },
          }
        : {};
    inform(() => errorText(result), "error", offer);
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

  function GroupHead(props: { group: Group }) {
    return (
      <li>
        <button
          type="button"
          class="gruppehode"
          aria-expanded={!folded().has(props.group)}
          aria-label={t("group.toggle", { name: t(groupLabel(props.group)), count: countOf(props.group) })}
          onClick={() => toggleGroup(props.group)}
        >
          <svg class="ik ik-s" viewBox="0 0 24 24" aria-hidden="true">
            <path d={folded().has(props.group) ? "m9 6 6 6-6 6" : "m6 9 6 6 6-6"} />
          </svg>
          {t(groupLabel(props.group))}
          <span class="antall" aria-hidden="true">
            {countOf(props.group)}
          </span>
        </button>
      </li>
    );
  }

  function ObjectEntry(props: { id: number }) {
    // Beholder siste verdi mens en slettet rad ryddes bort.
    const first = byId().get(props.id)!;
    const object = createMemo<ObjectDto>((last) => byId().get(props.id) ?? last, first);
    return (
      <AlgebraRow
        object={object()}
        selected={current() === props.id}
        onSelect={() => setSelected(props.id)}
        onRemove={() => void remove(props.id)}
      />
    );
  }

  return (
    <div class="panel-body">
      <ol ref={list} class="objects liste" aria-label={t("algebra.list")} onKeyDown={navigate}>
        <For each={entries()}>
          {(entry) =>
            entry.startsWith("group:") ? (
              <GroupHead group={entry.slice(6) as Group} />
            ) : (
              <ObjectEntry id={Number(entry)} />
            )
          }
        </For>
        <Show when={ids().length === 0}>
          <li class="tomtilstand">
            <span class="tom-ikon" aria-hidden="true">
              <svg class="ik ik-l" viewBox="0 0 24 24">
                <path d="M3 20c4 0 5-14 9-14s5 14 9 14" />
              </svg>
            </span>
            <h3>{t("algebra.emptyTitle")}</h3>
            <p>{t("algebra.empty")}</p>
            <div class="eksempler">
              <For each={EXAMPLES}>
                {(example) => (
                  <button type="button" class="tekstknapp kant" onClick={() => fillComposer(example.text)}>
                    <span class="mat">
                      <Formula latex={example.latex} />
                    </span>
                    <span class="liten dempet">{t(`algebra.example.${example.kind}`)}</span>
                  </button>
                )}
              </For>
            </div>
          </li>
        </Show>
      </ol>
      <Show when={casOnly().length > 0}>
        <div class="cas-only">
          <p class="hint">{t("flow.casOnly")}</p>
          <ul>
            <For each={casOnly()}>
              {([name, row]) => (
                <li>
                  <code>{name}</code>
                  <button type="button" class="tekstknapp kant" onClick={() => void showRow(row)}>
                    {t("flow.casShow", { name })}
                  </button>
                </li>
              )}
            </For>
          </ul>
        </div>
      </Show>
      <Komponist
        label={t("algebra.label")}
        id="ny-inntasting"
        complete="algebra"
        name={t("algebra.input")}
        placeholder={t("algebra.placeholder")}
        value={input()}
        inputRef={(el) => (field = el)}
        onInput={(value) => {
          setInput(value);
          // Feilen gjaldt det som stod der før.
          setError(undefined);
        }}
        onSubmit={() => void send(input(), false)}
        send={t("algebra.send")}
        invalid={error() !== undefined}
        describedBy={error() ? "algebra-error" : undefined}
        onKeyDown={(event) => {
          if (createSlidersKey(event, error(), () => void send(input(), true))) return;
          if (event.key === "ArrowUp") {
            event.preventDefault();
            rows().at(-1)?.focus();
          }
        }}
      >
        <Show when={error()}>
          {(e) => (
            <InputError
              error={e()}
              id="algebra-error"
              onCreateSliders={() => void send(e().source, true)}
            />
          )}
        </Show>
      </Komponist>
    </div>
  );
}
