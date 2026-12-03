import { createResource, createSignal, For, onCleanup, Show } from "solid-js";
import { paletteIndex, patterns, useSpeech } from "../a11y";
import { api, type ObjectDto } from "../api";
import { cssColor } from "../color";
// --- conic ---
import { conicApi } from "../conicApi";
import { errorText, t, type Key } from "../i18n";
// --- flyt ---
import { onNewDocument } from "../documentScope";
// --- dynamics ---
import { prefsApi } from "../prefsApi";
// --- lists ---
import { booleanValue } from "../lists";
import { clearMarks, marked, openProperties, setRenaming, toggleMark } from "../selection";
import { spaceApi } from "../spaceApi";
import { change, fail, pause, revision } from "../state";
import { inform } from "../toast";
import ContextMenu from "./ContextMenu";
import Formula from "./Formula";
import Icon from "./Icon";
import InputError, { type SourcedFailure } from "./InputError";
import SliderControl from "./SliderControl";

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
  // --- a11y ---
  const said = useSpeech(() => object().text);
  // Pekerfokus velger raden først når klikket er ferdig: valget viser og skjuler forslag, og
  // flyttet innholdet seg mellom ned og opp, gikk klikket tapt.
  let pressed = false;
  const press = () => {
    pressed = true;
    window.addEventListener("pointerup", () => setTimeout(() => (pressed = false)), { once: true });
  };
  const [suggestions] = createResource(
    // Hvilke forslag som passer, avhenger også av de andre objektene.
    () => (props.selected && !object().error ? ([object().id, revision()] as const) : false),
    ([id]) => api.suggestions(id).catch((reason) => (fail(reason), [])),
  );

  async function suggest(key: string) {
    const result = await change(api.applySuggestion(object().id, key));
    if (!result) return;
    if (result.searched) {
      const [from, to] = result.searched;
      inform(t(result.found ? "suggest.limited" : "suggest.noneLimited", { from, to }));
    } else if (result.created === 0) {
      inform(t(result.found ? "suggest.exists" : "suggest.none"));
    }
  }

  const toggle = () => void change(api.updateObject(object().id, { visible: !object().visible }));
  // --- dynamics ---
  const traceable = () => !["number", "text", "matrix"].includes(object().kind);
  const toggleTrace = () => void change(prefsApi.setProps([object().id], { trace: !object().trace }));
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

  // --- vector form ---
  async function showAsVector(vector: boolean) {
    const result = await change(spaceApi.vectorForm(object().id, vector));
    if (result?.status === "error") inform(errorText(result), "error");
  }

  function leave(focus = true) {
    // --- flyt --- Er markøren flyttet ut av raden, hentes den ikke tilbake.
    const here = row.contains(document.activeElement);
    setDraft(undefined);
    setError(undefined);
    if (focus && here) row.focus();
  }

  // --- flyt --- Enter og deretter tap av fokus skal ikke sende den samme teksten to ganger.
  let sending: string | undefined;
  onCleanup(onNewDocument(() => setDraft(undefined)));

  async function commit(focus: boolean) {
    const text = draft();
    if (text === undefined || text === sending) return;
    if (text === object().text) return leave(focus);
    sending = text;
    const result = await change(api.updateObject(object().id, { text }));
    sending = undefined;
    // Er det skrevet videre i mellomtiden, beholdes det nye.
    if (draft() !== text) return;
    if (result?.status === "error") setError({ ...result, source: text });
    else if (result) leave(focus);
  }

  function openMenu(x?: number, y?: number) {
    props.onSelect();
    const box = row.getBoundingClientRect();
    setMenu({ x: x ?? box.right - 160, y: y ?? box.top + 32 });
  }

  function keys(event: KeyboardEvent) {
    if (event.target !== row) return;
    if (event.key === "Enter" || event.key === "F2") edit();
    else if (event.key === " " && (event.ctrlKey || event.metaKey)) toggleMark(object().id);
    else if (event.key === " ") toggle();
    else if (event.key === "Delete" || event.key === "Backspace") remove();
    else if (event.key === "ContextMenu" || (event.key === "F10" && event.shiftKey)) openMenu();
    else return;
    event.preventDefault();
  }

  const result = () => {
    const o = object();
    // --- lists --- ja/nei-svar skrives med ord.
    const answer = booleanValue(o);
    if (answer) return { sign: "=", value: answer };
    // --- conic --- dreide kjeglesnitt har ingen eksakt form; da står desimalformen.
    const value = o.exact ? (o.exactValue ?? (o.conic ? o.decimalValue : null)) : o.decimalValue;
    if (!value) return value;
    // Likninger og løsninger står etter en pil, så det ikke blir to likhetstegn.
    // Er desimalformen den samme som den eksakte, er ingenting tilnærmet.
    const exact = o.exact || o.exactValue?.text === value.text;
    // Løsninger og likninger fra CAS står etter en pil, så det ikke blir to likhetstegn.
    const arrow = (o.exactValue !== null || o.conic !== undefined) && value.text.includes("=");
    const sign = arrow ? "\\rightarrow" : exact ? "=" : "\\approx";
    return { sign, value };
  };

  return (
    <li
      ref={row}
      class="row"
      classList={{
        selected: props.selected,
        hidden: !object().visible,
        marked: marked().has(object().id),
        pending: object().pending === true,
      }}
      aria-busy={object().pending === true}
      data-row
      tabindex={props.selected ? 0 : -1}
      aria-label={t("row.label", { text: object().text })}
      // --- a11y --- Raden leses også slik matematikken sies.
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
        class="dot"
        // --- a11y --- Med mønstre skilles fargene også av formen på prikken.
        data-shape={patterns() ? paletteIndex(object().color) : undefined}
        style={{ "--dot": cssColor(object().color) }}
        aria-pressed={object().visible}
        aria-label={t(object().visible ? "row.hide" : "row.show", { text: object().text })}
        title={t(object().visible ? "row.hide" : "row.show", { text: object().text })}
        onClick={toggle}
      />
      <div class="row-body">
        <Show
          when={draft() !== undefined}
          fallback={
            <button
              type="button"
              class="definition"
              title={t("row.edit")}
              onClick={(e) => !(e.ctrlKey || e.metaKey) && edit()}
            >
              <Formula latex={object().latex} text={object().text} />
            </button>
          }
        >
          <form
            onSubmit={(event) => {
              event.preventDefault();
              void commit(true);
            }}
          >
            <input
              // --- help ---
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
                // --- layout-ux --- Feilen gjaldt det som stod der før.
                setError(undefined);
              }}
              onKeyDown={(event) => {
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
        <Show when={result()}>
          {(r) => (
            <div class="result">
              <Formula
                latex={`${r().sign} ${r().value.latex}`}
                text={r().value.text}
                lead={r().sign === "=" ? "a11y.equals" : r().sign === "\\approx" ? "a11y.approx" : "a11y.gives"}
              />
            </div>
          )}
        </Show>
        <Show when={object().searched}>
          {(range) => (
            <p class="search-note">{t("search.limited", { from: range()[0], to: range()[1] })}</p>
          )}
        </Show>
        {/* --- flyt --- */}
        <Show when={object().noValues}>
          <p class="hint">{t("flow.noGraph")}</p>
        </Show>
        <Show when={object().slider}>
          <SliderControl object={object()} />
        </Show>
        <Show when={error()}>{(e) => <InputError error={e()} />}</Show>
        <Show when={object().error}>
          {(e) => (
            <p class="error" role="status">
              {errorText(e())}
            </p>
          )}
        </Show>
      </div>
      <div class="row-actions">
        <Show when={object().decimalValue || object().exactValue}>
          <button
            type="button"
            class="icon-button"
            aria-label={t(object().exact ? "row.decimal" : "row.exact")}
            title={t(object().exact ? "row.decimal" : "row.exact")}
            onClick={() => void change(api.updateObject(object().id, { exact: !object().exact }))}
          >
            {object().exact ? "≈" : "="}
          </button>
        </Show>
        <button
          type="button"
          class="icon-button"
          aria-haspopup="menu"
          aria-label={t("row.menu", { text: object().text })}
          onClick={(e) => {
            const box = e.currentTarget.getBoundingClientRect();
            openMenu(box.left, box.bottom);
          }}
        >
          <Icon name="more" />
        </button>
      </div>
      {/* --- layout-ux --- Forslagene får hele bredden, så de ikke blir en høy spalte. */}
      <Show when={props.selected && suggestions.latest?.length}>
        <div class="suggestions" role="group" aria-label={t("suggest.label")}>
          <For each={suggestions.latest}>
            {(suggestion) => (
              <button
                type="button"
                class="chip"
                aria-disabled={!suggestion.available}
                title={suggestion.available ? undefined : t("suggest.later")}
                onClick={() => suggestion.available && void suggest(suggestion.key)}
              >
                {t(`suggest.${suggestion.key}` as Key)}
              </button>
            )}
          </For>
        </div>
      </Show>
      <Show when={menu()}>
        {(at) => (
          <ContextMenu
            {...at()}
            label={t("row.menu", { text: object().text })}
            onClose={() => setMenu(undefined)}
            items={[
              { label: t("row.delete"), run: remove },
              { label: t("row.duplicate"), run: duplicate },
              // --- conic ---
              ...(object().conic
                ? [
                    {
                      label: t(object().conic!.general ? "conic.standard" : "conic.general"),
                      run: () =>
                        void change(conicApi.form(object().id, !object().conic!.general)),
                    },
                  ]
                : []),
              // --- vector form ---
              ...(object().vectorForm !== undefined
                ? [
                    {
                      label: t(object().vectorForm ? "space.asPoint" : "space.asVector"),
                      run: () => void showAsVector(!object().vectorForm),
                    },
                  ]
                : []),
              // --- dynamics ---
              ...(traceable()
                ? [{ label: t(object().trace ? "trace.off" : "trace.on"), run: toggleTrace }]
                : []),
              // --- layout-ux ---
              ...(object().name ? [{ label: t("row.rename"), run: () => setRenaming(object().id) }] : []),
              { label: t("row.settings"), run: () => openProperties(object().id) },
            ]}
          />
        )}
      </Show>
    </li>
  );
}
