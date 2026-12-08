import { createResource, createSignal, onCleanup, Show, createMemo } from "solid-js";
import { paletteIndex, patterns, useSpeech } from "../a11y";
import { api, type ObjectDto, type ResultLine } from "../api";
import { conicApi } from "../conicApi";
import { errorText, t, type Key } from "../i18n";
import { onNewDocument } from "../documentScope";
import { booleanValue } from "../lists";
import { clearMarks, marked, openProperties, setRenaming, toggleMark } from "../selection";
import { spaceApi } from "../spaceApi";
import { calmRevision, change, fail, pause } from "../state";
import { inform } from "../toast";
import Clip from "./Clip";
import ContextMenu, { type MenuSection } from "./ContextMenu";
import Formula from "./Formula";
import InputError, { type SourcedFailure } from "./InputError";
import ResultLines from "./ResultLines";
import SliderControl from "./SliderControl";
import { createSlidersKey } from "../sliders";
import Merke from "./Merke";
import Note from "./Note";
import { setDrill } from "../layout";
import { fillComposer } from "../composer";
import { onMac, shortcut } from "../shortcuts";

/** Strekikonene i Analyser-menyen. */
const ANALYSIS_ICONS: Record<string, string> = {
  roots: "M3 12h18M6 12a2 2 0 1 0 4 0a2 2 0 1 0-4 0M14 12a2 2 0 1 0 4 0a2 2 0 1 0-4 0",
  extrema: "M3 18c3-10 6-12 9-12s6 2 9 12M10 6a2 2 0 1 0 4 0a2 2 0 1 0-4 0",
  intersections: "M3 20 21 4M3 6c6 0 12 6 18 14M9.3 12.6a2 2 0 1 0 4 0a2 2 0 1 0-4 0",
  yIntercept: "M12 3v18M4 17c6-1 9-6 16-9M10 12a2 2 0 1 0 4 0a2 2 0 1 0-4 0",
  derivative: "M4 18 20 6M14 6h6v6",
  integral: "M3 20c4-12 14-12 18 0z",
  table: "M3 4h18v16H3zM3 9.5h18M11 4v16",
  properties:
    "M4 6h9M17 6h3M4 12h3M11 12h9M4 18h11M19 18h1M13 6a2 2 0 1 0 4 0a2 2 0 1 0-4 0M7 12a2 2 0 1 0 4 0a2 2 0 1 0-4 0M15 18a2 2 0 1 0 4 0a2 2 0 1 0-4 0",
};

/** Strekikonene i objektmenyen. */
const MENU_ICONS = {
  rename: "M4 20h4L19 9l-4-4L4 16z",
  duplicate: "M8 8h12v12H8zM16 8V6a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v8a2 2 0 0 0 2 2h2",
  trace: "M3 17c4-8 8-8 9-4s5 4 9-4",
  properties: ANALYSIS_ICONS.properties,
  delete: "M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13",
};

export default function AlgebraRow(props: {
  object: ObjectDto;
  selected: boolean;
  onSelect: () => void;
  onRemove: () => void;
}) {
  let row!: HTMLLIElement;
  const [draft, setDraft] = createSignal<string>();
  const [error, setError] = createSignal<SourcedFailure>();
  const [menu, setMenu] = createSignal<{ x: number; y: number }>();
  const object = () => props.object;
  const said = useSpeech(() => object().text);
  // Pekerfokus velger raden først når klikket er ferdig: valget viser og skjuler forslag, og
  // flyttet innholdet seg mellom ned og opp, gikk klikket tapt.
  let pressed = false;
  const press = () => {
    pressed = true;
    window.addEventListener("pointerup", () => setTimeout(() => (pressed = false)), { once: true });
  };
  // En tekst, så objektet kan flytte seg uten at det spørres på nytt.
  const suggested = createMemo(() =>
    props.selected && !object().error ? `${object().id} ${calmRevision()}` : false,
  );
  const [suggestions] = createResource(
    // Hvilke forslag som passer, avhenger også av de andre objektene.
    suggested,
    (key) => api.suggestions(Number(key.split(" ")[0])).catch((reason) => (fail(reason), [])),
  );

  async function suggest(key: string) {
    const result = await change(api.applySuggestion(object().id, key));
    if (!result) return;
    if (result.incomplete) {
      inform(() => t("suggest.incomplete"));
    } else if (result.searched) {
      const [from, to] = result.searched;
      inform(() => t(result.found ? "suggest.limited" : "suggest.noneLimited", { from, to }));
    } else if (result.created === 0) {
      inform(() => t(result.found ? "suggest.exists" : "suggest.none"));
    }
  }

  const [analysis, setAnalysis] = createSignal<{ x: number; y: number }>();
  const isFunction = () => object().kind === "function" && !!object().name;
  /** Analyser-menyen finnes på alle gyldige rader: Verditabell åpnes også uten funksjon (manuelle punkter). */
  const analyzable = () => !object().error;
  async function derive() {
    const result = await change(api.evalInput(`Derivert(${object().name})`, false));
    if (result?.status === "error") inform(() => errorText(result), "error");
  }
  /** Motorens forslag først, så tabell og egenskaper under en strek. */
  const analysisMenu = (): MenuSection[] => [
    {
      items: [
        ...(suggestions.latest ?? []).map((s) => ({
          label: t(`suggest.${s.key}` as Key),
          icon: ANALYSIS_ICONS[s.key],
          disabled: !s.available,
          run: () => void suggest(s.key),
        })),
        ...(isFunction()
          ? [
              { label: t("analyze.derivative"), icon: ANALYSIS_ICONS.derivative, run: () => void derive() },
              {
                label: t("analyze.integral"),
                icon: ANALYSIS_ICONS.integral,
                run: () => fillComposer(`Integral(${object().name}, `),
              },
            ]
          : []),
      ],
    },
    {
      items: [
        { label: t("panel.table"), icon: ANALYSIS_ICONS.table, run: () => setDrill("table") },
        { label: t("row.settings"), icon: ANALYSIS_ICONS.properties, run: () => openProperties(object().id) },
      ],
    },
  ];

  const toggle = () => void change(api.updateObject(object().id, { visible: !object().visible }));
  const traceable = () => !["number", "text", "matrix"].includes(object().kind);
  const toggleTrace = () => void change(api.updateObject(object().id, { trace: !object().trace }));
  const duplicate = () => void change(api.duplicateObject(object().id));
  function remove() {
    pause(object().id);
    props.onRemove();
  }

  function edit() {
    setDraft(object().text);
    queueMicrotask(() => {
      const input = row.querySelector<HTMLInputElement>("input[data-math]");
      // `select` alene gir ikke fokus i alle nettlesermotorer.
      input?.focus();
      input?.select();
    });
  }

  async function showAsVector(vector: boolean) {
    const result = await change(spaceApi.vectorForm(object().id, vector));
    if (result?.status === "error") inform(() => errorText(result), "error");
  }

  function leave(focus = true) {
    // Er markøren flyttet ut av raden, hentes den ikke tilbake.
    const here = row.contains(document.activeElement);
    setDraft(undefined);
    setError(undefined);
    if (focus && here) row.focus();
  }

  // Enter og deretter tap av fokus skal ikke sende den samme teksten to ganger.
  let sending: string | undefined;
  onCleanup(onNewDocument(() => setDraft(undefined)));

  async function commit(focus: boolean, createSliders = false) {
    const text = draft();
    if (text === undefined || (text === sending && !createSliders)) return;
    if (text === object().text) return leave(focus);
    sending = text;
    const result = await change(
      api.updateObject(object().id, { definition: text, ...(createSliders && { createSliders }) }),
    );
    sending = undefined;
    // Er det skrevet videre i mellomtiden, beholdes det nye.
    if (draft() !== text) return;
    if (result?.status === "error") setError({ ...result, source: text });
    else if (result) leave(focus);
  }

  /** Objektmenyen: valgene først, Slett sist etter en skillelinje. Hurtigtastene følger plattformen. */
  const objectMenu = (): MenuSection[] => [
    {
      items: [
        ...(object().name
          ? [
              {
                label: t("row.rename"),
                icon: MENU_ICONS.rename,
                // På Mac er ↩ i designet, men Enter åpner definisjonen til redigering; ingen tast vises der.
                shortcut: onMac() ? undefined : shortcut("rename"),
                run: () => setRenaming(object().id),
              },
            ]
          : []),
        { label: t("row.duplicate"), icon: MENU_ICONS.duplicate, shortcut: shortcut("duplicate"), run: duplicate },
        ...(object().conic
          ? [
              {
                label: t(object().conic!.general ? "conic.standard" : "conic.general"),
                run: () => void change(conicApi.form(object().id, !object().conic!.general)),
              },
            ]
          : []),
        ...(object().vectorForm !== undefined
          ? [
              {
                label: t(object().vectorForm ? "space.asPoint" : "space.asVector"),
                run: () => void showAsVector(!object().vectorForm),
              },
            ]
          : []),
        ...(traceable()
          ? [{ label: t(object().trace ? "trace.off" : "trace.on"), icon: MENU_ICONS.trace, run: toggleTrace }]
          : []),
        {
          label: t("row.settings"),
          icon: MENU_ICONS.properties,
          shortcut: shortcut("properties"),
          run: () => openProperties(object().id),
        },
      ],
    },
    {
      items: [
        {
          // Navnet står i valget, som i designet; synlig tekst og tilgjengelig navn er like.
          label: object().name ? t("row.deleteNamed", { name: object().name! }) : t("row.delete"),
          icon: MENU_ICONS.delete,
          shortcut: shortcut("delete"),
          run: remove,
        },
      ],
    },
  ];

  function openMenu(x?: number, y?: number) {
    props.onSelect();
    const box = row.getBoundingClientRect();
    setMenu({ x: x ?? box.right - 160, y: y ?? box.top + 32 });
  }

  function keys(event: KeyboardEvent) {
    if (event.target !== row) return;
    const command = event.ctrlKey || event.metaKey;
    if (event.key === "Enter") edit();
    // F2 (Søk+2 på Chromebook) gir nytt navn; uten navn er det definisjonen som kan endres.
    else if (event.key === "F2") (object().name ? setRenaming(object().id) : edit());
    else if (event.key === " " && command) toggleMark(object().id);
    else if (event.key === " ") toggle();
    else if (command && !event.altKey && event.key.toLowerCase() === "d") duplicate();
    else if (command && !event.altKey && event.key.toLowerCase() === "i") openProperties(object().id);
    else if (event.key === "Delete" || event.key === "Backspace") remove();
    else if (event.key === "ContextMenu" || (event.key === "F10" && event.shiftKey)) openMenu();
    else return;
    event.preventDefault();
  }

  // Ja/nei-svar skrives med ord; ellers har motoren satt opp linjene.
  const result = (): ResultLine[] => {
    const answer = booleanValue(object());
    return answer ? [{ sign: "equals", value: answer }] : object().result;
  };

  return (
    <li
      ref={row}
      class="row objekt"
      classList={{
        selected: props.selected,
        "er-valgt": props.selected,
        hidden: !object().visible,
        marked: marked().has(object().id),
        pending: object().pending === true,
      }}
      aria-busy={object().pending === true}
      data-row
      tabindex={props.selected ? 0 : -1}
      aria-label={t("row.label", { text: object().text })}
      // Raden leses også slik matematikken sies.
      aria-description={said()}
      aria-current={props.selected}
      onPointerDown={press}
      onFocusIn={() => !pressed && props.onSelect()}
      onClick={(event) => {
        // Ctrl- eller Cmd-klikk merker flere objekter for felles egenskaper.
        if (event.ctrlKey || event.metaKey) toggleMark(object().id);
        // Menyen på raden skal kunne brukes på alle de merkede.
        else if (!(event.target as Element).closest(".row-actions, .menu")) clearMarks();
        props.onSelect();
      }}
      onKeyDown={keys}
      onContextMenu={(event) => {
        event.preventDefault();
        openMenu(event.clientX, event.clientY);
      }}
    >
      <button
        type="button"
        class="dot merke-knapp"
        // Med mønstre skilles fargene også av formen på merket.
        data-shape={patterns() ? paletteIndex(object().color) : undefined}
        aria-pressed={object().visible}
        aria-label={t(object().visible ? "row.hide" : "row.show", { text: object().text })}
        title={t(object().visible ? "row.hide" : "row.show", { text: object().text })}
        onClick={toggle}
      >
        <Merke object={object()} />
      </button>
      <div class="row-body innhold">
        <Show
          when={draft() !== undefined}
          fallback={
            <Clip>
              <button
                type="button"
                class="definition"
                title={t("row.edit")}
                onClick={(e) => !(e.ctrlKey || e.metaKey) && edit()}
              >
                <Formula latex={object().latex} text={object().text} />
              </button>
            </Clip>
          }
        >
          <form
            onSubmit={(event) => {
              event.preventDefault();
              void commit(true);
            }}
          >
            <input
              data-complete="algebra"
              role="combobox"
              aria-autocomplete="list"
              aria-expanded="false"
              aria-controls="completions"
              data-math
              type="text"
              class="field"
              aria-label={t("row.edit")}
              aria-invalid={error() !== undefined}
              value={draft()}
              autocomplete="off"
              autocapitalize="off"
              spellcheck={false}
              onInput={(e) => {
                setDraft(e.currentTarget.value);
                // Feilen gjaldt det som stod der før.
                setError(undefined);
              }}
              onKeyDown={(event) => {
                if (createSlidersKey(event, error(), () => void commit(true, true))) return;
                if (event.key !== "Escape") return;
                event.preventDefault();
                leave();
              }}
              onBlur={(event) => {
                const next = event.relatedTarget;
                if (next instanceof Element && next.closest("[data-keyboard]")) return;
                // Fjernes feltet, kommer det også et blur; da er utkastet allerede borte.
                if (!error()) void commit(false);
              }}
            />
          </form>
        </Show>
        <Show when={object().extremum}>
          {(kind) => <p class="search-note">{t(`row.extremum.${kind()}`)}</p>}
        </Show>
        <Show when={result().length > 0}>
          <Clip>
            <div class="result">
              <ResultLines lines={result()} />
            </div>
          </Clip>
        </Show>
        <Show when={object().searched}>
          {(range) => (
            <p class="search-note">{t("search.limited", { from: range()[0], to: range()[1] })}</p>
          )}
        </Show>
        <Show when={object().incomplete}>
          <p class="search-note">{t("search.incomplete")}</p>
        </Show>
        <Show when={object().approximate}>
          <p class="search-note">{t("search.approximate")}</p>
        </Show>
        <Show when={object().note}>
          {(note) => <Note class="search-note" note={note()} />}
        </Show>
        <Show when={object().noValues}>
          <p class="hint">{t("flow.noGraph")}</p>
        </Show>
        <Show when={object().tooHeavy}>
          <p class="hint">{t("flow.tooHeavy")}</p>
        </Show>
        <Show when={object().slider}>
          <SliderControl object={object()} />
        </Show>
        <Show when={error()}>
          {(e) => <InputError error={e()} onCreateSliders={() => void commit(true, true)} />}
        </Show>
        <Show when={object().error}>
          {(e) => (
            <p class="error" role="status">
              {errorText(e())}
            </p>
          )}
        </Show>
      </div>
      <div class="row-actions handlinger">
        <Show when={object().decimalValue || object().exactValue}>
          <button
            type="button"
            class="ikonknapp"
            aria-label={t(object().exact ? "row.decimal" : "row.exact")}
            title={t(object().exact ? "row.decimal" : "row.exact")}
            onClick={() => void change(api.updateObject(object().id, { exact: !object().exact }))}
          >
            <span class="mat" aria-hidden="true">
              {object().exact ? "≈" : "="}
            </span>
          </button>
        </Show>
        <button
          type="button"
          class="ikonknapp"
          aria-haspopup="menu"
          aria-label={t("row.menu", { text: object().text })}
          onClick={(e) => {
            const box = e.currentTarget.getBoundingClientRect();
            openMenu(box.left, box.bottom);
          }}
        >
          <svg class="ik" viewBox="0 0 24 24" aria-hidden="true">
            <circle cx="5" cy="12" r="1.2" />
            <circle cx="12" cy="12" r="1.2" />
            <circle cx="19" cy="12" r="1.2" />
          </svg>
        </button>
      </div>
      {/* «Analyser f ▾» får hele bredden under raden. */}
      <Show when={props.selected && analyzable()}>
        <div class="ekstra">
          <button
            type="button"
            class="tekstknapp kant"
            data-analyze
            aria-haspopup="menu"
            aria-expanded={analysis() !== undefined}
            aria-pressed={analysis() !== undefined}
            onClick={(e) => {
              // WebKit gir ikke knapper fokus ved klikk; menyen skal gi det tilbake hit.
              e.currentTarget.focus();
              const box = e.currentTarget.getBoundingClientRect();
              setAnalysis({ x: box.left, y: box.bottom + 4 });
            }}
          >
            {t("analyze.button")}
            <Show when={object().name}>{(name) => <i class="mat analyse-navn">{name()}</i>}</Show>
            <svg class="ik ik-s" viewBox="0 0 24 24" aria-hidden="true">
              <path d="m6 9 6 6 6-6" />
            </svg>
          </button>
        </div>
      </Show>
      <Show when={analysis()}>
        {(at) => (
          <ContextMenu
            {...at()}
            label={t("analyze.label", { name: object().name ?? object().text })}
            sections={analysisMenu()}
            onClose={() => setAnalysis(undefined)}
          />
        )}
      </Show>
      <Show when={menu()}>
        {(at) => (
          <ContextMenu
            {...at()}
            label={t("row.menu", { text: object().text })}
            onClose={() => setMenu(undefined)}
            sections={objectMenu()}
          />
        )}
      </Show>
    </li>
  );
}
