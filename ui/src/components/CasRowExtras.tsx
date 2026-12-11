// Radfunksjonene i CAS-loggen (bølge 1R): det eleven kunne gjøre med et objekt i Utforsk, gjøres fra
// raden som eier objektet (`rowObject`). Under svaret: merknader om søket, glideren og
// verditabellen. I høyre kolonne: Egenskaper. I radens meny («Flere»): forslagene (nullpunkter,
// ekstremalpunkt …), Derivert, Integral, verditabell, form på kjeglesnitt, punkt eller vektor i
// rommet, gi nytt navn, dupliser og egenskaper. Tastene F2 og Ctrl/Cmd+D på raden (`casRowKeys`).
import { createDeferred, createMemo, createSignal, type Accessor, Show } from "solid-js";
import { api, type CasRow as CasRowDto, type ObjectDto, type Suggestion } from "../api";
import { conicApi } from "../conicApi";
import { onNewDocument } from "../documentScope";
import { errorText, t, type Key } from "../i18n";
import { spaceApi } from "../spaceApi";
import { inform } from "../toast";
import { ANALYSIS_ICONS, applySuggestion, duplicateObject } from "../objectActions";
import { announce } from "../a11y";
import { openProperties, setRenaming, toggleMark } from "../selection";
import { calmRevision, casRows, change, documentState, fail } from "../state";
import { type CasCtx } from "./CasController";
import { type MenuItem } from "./ContextMenu";
import CasRowSlider from "./CasRowSlider";
import { rowObject } from "./CasRowObject";
import SearchNotes, { ExtremumNote } from "./SearchNotes";
import { FunctionTable } from "./TablePanel";

export type CasRowSlotProps = {
  ctx: CasCtx;
  /** Radnummeret (1, 2, …). */
  row: number;
  /** Den lagrede raden fra motoren. */
  slot: Accessor<CasRowDto>;
};

// Funksjonene (objekt-id) som har verditabellen åpen under raden sin. Følger objektet, ikke
// radnummeret, så tabellen blir stående når rader over slettes.
const [tables, setTables] = createSignal<ReadonlySet<number>>(new Set<number>());
onNewDocument(() => setTables(new Set<number>()));
function toggleTable(id: number) {
  const next = new Set(tables());
  if (!next.delete(id)) next.add(id);
  setTables(next);
}

const isFunction = (slot: CasRowDto | undefined) => {
  const object = rowObject(slot);
  // Verditabellen regnes ut i planet (`table_*` går alltid dit), så den hører til 2D.
  if (documentState().surface !== "plane") return undefined;
  return object?.kind === "function" && !!object.name ? object : undefined;
};

/**
 * Under svaret i en lagret rad, før «Neste steg»-knappene: hvordan et punkt er funnet, glideren
 * og verditabellen. Vises bare når raden ikke er redigert.
 */
export function CasRowBelow(props: CasRowSlotProps) {
  const object = () => rowObject(props.slot());
  const table = () => {
    const found = isFunction(props.slot());
    return found && tables().has(found.id) ? found : undefined;
  };
  return (
    <>
      <Show when={object()}>
        {(found) => (
          <>
            <ExtremumNote object={found()} />
            <SearchNotes object={found()} />
            {/* Som i Utforsk: en funksjon uten verdier eller som er for tung, har ingen graf. */}
            <Show when={found().noValues}>
              <p class="hint">{t("flow.noGraph")}</p>
            </Show>
            <Show when={found().tooHeavy}>
              <p class="hint">{t("flow.tooHeavy")}</p>
            </Show>
          </>
        )}
      </Show>
      <CasRowSlider {...props} />
      <Show when={table()}>
        {(found) => (
          <div class="cas-row-table">
            <button
              type="button"
              class="ikonknapp cas-row-table-close"
              aria-label={t("cas.table.close", { name: found().name ?? "" })}
              title={t("cas.table.close", { name: found().name ?? "" })}
              onClick={() => toggleTable(found().id)}
            >
              <svg class="ik" viewBox="0 0 24 24" aria-hidden="true">
                <path d="M6 6l12 12M18 6 6 18" />
              </svg>
            </button>
            <FunctionTable id={found().id} />
          </div>
        )}
      </Show>
    </>
  );
}

/** Knapper i høyre kolonne på en lagret rad, før Slett: Egenskaper for objektet raden eier. */
export function CasRowSide(props: CasRowSlotProps) {
  const object = () => rowObject(props.slot());
  return (
    <Show when={object()}>
      {(found) => (
        <button
          type="button"
          class="ikonknapp cas-props"
          aria-label={t("cas.properties", { row: props.row })}
          title={t("cas.properties", { row: props.row })}
          onPointerDown={(e) => e.preventDefault()}
          onMouseDown={(e) => e.preventDefault()}
          onClick={() => openProperties(found().id)}
        >
          <svg class="ik" viewBox="0 0 24 24" aria-hidden="true">
            <path d={ANALYSIS_ICONS.properties} />
          </svg>
        </button>
      )}
    </Show>
  );
}

/**
 * Forslagene for funksjonen i raden som har menyen åpen. Kalles én gang i `CasPanel`; menyen leser
 * dem i `casRowMenuItems`.
 */
let suggestionsOpen: Accessor<Suggestion[] | undefined> = () => undefined;
export function useCasRowExtras(ctx: CasCtx) {
  // En tekst, så objektet kan flytte seg uten at det spørres på nytt.
  const asked = createMemo(() => {
    const at = ctx.more();
    const found = at && isFunction(casRows()[at.row - 1]);
    return found ? `${found.id} ${calmRevision()}` : false;
  });
  // Svaret husker funksjonen det gjelder: `latest` er også svaret på en tidligere forespørsel, og
  // det må ikke vises (eller klikkes) under en annen funksjon (U9).
  // Uten noe å spørre om står forrige svar, som `latest` i 1.x.
  const suggestions = createDeferred<{ id: number; list: Suggestion[] } | undefined>(
    (previous) => {
      const key = asked();
      if (!key) return previous;
      const id = Number(key.split(" ")[0]);
      return api
        .suggestions(id)
        .catch((reason) => (fail(reason), [] as Suggestion[]))
        .then((list) => ({ id, list }));
    },
    { loadingValue: undefined },
  );
  suggestionsOpen = () => {
    const at = ctx.more();
    const found = at && isFunction(casRows()[at.row - 1]);
    const answer = suggestions();
    return found && answer?.id === found.id ? answer.list : undefined;
  };
}

/**
 * Derivert: en ny rad `f'(x) := Derivert(f)` som tegner den deriverte, som i Utforsk. `Derivert(f)`
 * alene svarer bare med uttrykket. Står den deriverte alt i en rad, går markøren dit.
 */
function derive(ctx: CasCtx, fn: ObjectDto) {
  const name = `${fn.name}'`;
  const there = casRows().findIndex((r) => r.defines === name);
  if (there >= 0) return ctx.focusRow(there + 1);
  // Variabelen står i definisjonen: `s(t) = t^3`.
  const variable = /^[^(]*\(([^)]*)\)/.exec(fn.text)?.[1]?.trim() || "x";
  ctx.append(`${name}(${variable}) := Derivert(${fn.name})`, "exact");
}

/** Gjør punktet i rommet `id` om til vektor (`true`) eller tilbake. */
async function showAsVector(id: number, vector: boolean) {
  const result = await change(spaceApi.vectorForm(id, vector));
  if (result?.status === "error") inform(() => errorText(result), "error");
}

/**
 * Ekstra valg i radens meny («Flere»), før Slett. `row` kan være inntastingen nederst
 * (`row > ctx.count()`), som ikke er lagret og ikke eier noe objekt.
 */
export function casRowMenuItems(ctx: CasCtx, row: number): MenuItem[] {
  const slot = casRows()[row - 1];
  const object = rowObject(slot);
  if (!object) return [];
  const fn = isFunction(slot);
  // Uten ikoner, som de andre valgene i menyen.
  const analysis: MenuItem[] = fn
    ? [
        ...(suggestionsOpen() ?? []).map((s) => ({
          label: t(`suggest.${s.key}` as Key),
          disabled: !s.available,
          run: () => void applySuggestion(fn.id, s.key),
        })),
        { label: t("analyze.derivative"), run: () => derive(ctx, fn) },
        // Grensene skriver eleven selv; valgene står etter semikolon i CAS.
        { label: t("analyze.integral"), run: () => ctx.fillComposer(`Integral(${fn.name}; `) },
        { label: t("panel.table"), run: () => toggleTable(fn.id) },
      ]
    : [];
  const conic = object.conic;
  return [
    ...analysis,
    ...(conic
      ? [
          {
            label: t(conic.general ? "conic.standard" : "conic.general"),
            run: () => void change(conicApi.form(object.id, !conic.general)),
          },
        ]
      : []),
    // Et punkt i rommet kan gjøres om til vektor og tilbake; motoren skriver raden om.
    ...(object.vectorForm != null
      ? [
          {
            label: t(object.vectorForm ? "space.asPoint" : "space.asVector"),
            run: () => void showAsVector(object.id, !object.vectorForm),
          },
        ]
      : []),
    ...(object.name ? [{ label: t("row.rename"), run: () => setRenaming(object.id) }] : []),
    { label: t("row.duplicate"), run: () => duplicateObject(object.id) },
    { label: t("row.settings"), run: () => openProperties(object.id) },
  ];
}

/**
 * Tastene på en lagret rad som eier et objekt: F2 gir nytt navn og Ctrl/Cmd+D dupliserer, som i
 * radmenyen. `true` når tasten er brukt.
 */
export function casRowKeys(ctx: CasCtx, event: KeyboardEvent, row: number): boolean {
  const object = rowObject(casRows()[row - 1]);
  // Feltet viser en annen tekst enn den lagrede: objektet er ikke det eleven ser på (U5).
  if (!object || ctx.changed(row)) return false;
  const command = (event.ctrlKey || event.metaKey) && !event.altKey && !event.shiftKey;
  // Ctrl/Cmd+Skift+mellomrom merker eller avmerker raden, som Ctrl/Cmd-klikk. (Ctrl/Cmd+mellomrom
  // er forslagslista i feltet.)
  if (
    (event.ctrlKey || event.metaKey) &&
    event.shiftKey &&
    !event.altKey &&
    event.code === "Space"
  ) {
    announce(t(toggleMark(object.id) ? "cas.marked" : "cas.unmarked", { row }));
    return true;
  }
  if (event.key === "F2" && object.name) setRenaming(object.id);
  else if (command && event.key.toLowerCase() === "d") duplicateObject(object.id);
  else return false;
  return true;
}
