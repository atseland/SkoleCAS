// Én lagret rad i CAS-loggen: radnummer, øye, inntasting, svar med merker («Definisjon»/«Likning»,
// «Fra figuren», «Nye punkter»), S⇔D, spørsmålet om tolkning, «Neste steg» og Slett. Radfunksjoner
// fra bølge 1R festes i CasRowExtras (`CasRowBelow`, `CasRowSide`, `casRowMenuItems`).
import { type Accessor, Show } from "solid-js";
import { type CasRow as CasRowDto } from "../api";
import { errorText, t } from "../i18n";
import { rowLines } from "../lists";
import { createSlidersKey, makeSlidersLabel, SLIDERS_SHORTCUT } from "../sliders";
import Clip from "./Clip";
import Formula from "./Formula";
import InputError from "./InputError";
import ResultLines from "./ResultLines";
import Note from "./Note";
import NextSteps from "./CasNextSteps";
import { CasRowBelow, CasRowSide } from "./CasRowExtras";
import { rowObject } from "./CasRowObject";
import { patternOf } from "../a11y";
import PatternBadge from "./PatternBadge";
import { clearMarks, marked, toggleMark } from "../selection";
import { type CasCtx } from "./CasController";
import { ariaBool } from "../aria";

export default function CasRow(props: { ctx: CasCtx; slot: Accessor<CasRowDto>; index: number }) {
  // Faste for raden: CasLog bruker `For keyed={false}`, så indeksen og `slot` (en accessor) står,
  // og `ctx` er samme objekt så lenge panelet lever.
  // oxlint-disable-next-line solid/reactivity
  const { ctx, slot, index } = props;
  const { current, reference, changed, show, run, enterMode, text, setDraft, setActive, keys } =
    ctx;
  const { reading, setReading, flip, interpret, check, remove, focusRow } = ctx;
  const row = index + 1;
  const failure = () => (ctx.error()?.row === row ? ctx.error() : undefined);
  const object = () => rowObject(slot());
  // Et lagret, uendret deloppgavemerke (`b)`) vises som overskrift uten svar (P3).
  const subtask = () => (changed(row) ? undefined : slot().subtask);
  const subtaskLabel = () => {
    const letter = subtask();
    return letter ? t("cas.subtask", { letter }) : undefined;
  };
  const isMarked = () => {
    const found = object();
    return found !== undefined && marked().has(found.id);
  };
  // Ctrl- eller Cmd-klikk hvor som helst på raden merker objektet den eier, for felles egenskaper
  // (som i Utforsk). Klikket fanges før knappene (radnummer, øye), så de ikke gjør noe i tillegg.
  // Et vanlig klikk tømmer merkingen, men ikke i høyre kolonne og «Neste steg», der Egenskaper og
  // radmenyen virker på alle de merkede.
  function markClick(event: MouseEvent) {
    const found = object();
    if (event.ctrlKey || event.metaKey) {
      if (!found) return;
      event.preventDefault();
      event.stopPropagation();
      toggleMark(found.id);
    } else if (!(event.target as Element).closest(".cas-side, .nestesteg")) clearMarks();
  }
  return (
    <li
      ref={(el) => el.addEventListener("click", markClick, true)}
      class={[
        "cas-row casrad",
        {
          selected: current() === row,
          "er-aktiv": current() === row,
          marked: isMarked(),
          "cas-merke": !!subtask(),
        },
      ]}
    >
      <div class="cas-left">
        <button
          type="button"
          class="cas-number nr"
          aria-label={t("cas.reference", { row })}
          title={t("cas.referenceHelp", { row })}
          onPointerDown={(e) => e.preventDefault()}
          onMouseDown={(e) => e.preventDefault()}
          onClick={(e) => reference(row, e.shiftKey)}
        >
          {row}
        </button>
        <Show
          when={
            !changed(row) &&
            !subtask() &&
            (slot().status === "ok" || slot().shown) &&
            !slot().numberOnly
          }
        >
          <button
            type="button"
            class={["ikonknapp cas-eye", { vist: slot().shown }]}
            aria-pressed={ariaBool(slot().shown)}
            aria-label={`${t("cas.show")} ${t("cas.row", { row })}`}
            title={t("cas.show")}
            onPointerDown={(e) => e.preventDefault()}
            onMouseDown={(e) => e.preventDefault()}
            onKeyDown={(event) =>
              createSlidersKey(event, failure(), () => void show(row, true, true))
            }
            onClick={() => void show(row, !slot().shown)}
          >
            <svg class="ik" viewBox="0 0 24 24" aria-hidden="true">
              <path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7S2 12 2 12z" />
              <circle cx="12" cy="12" r="3" />
              <Show when={!slot().shown}>
                <path d="M4 20 20 4" />
              </Show>
            </svg>
          </button>
          <Show when={slot().shown ? patternOf(slot().object) : undefined}>
            {(mark) => <PatternBadge mark={mark()} color={object()?.color} />}
          </Show>
        </Show>
      </div>
      <div class="row-body">
        <form
          onSubmit={(event) => {
            event.preventDefault();
            run(row, enterMode(row), true);
          }}
        >
          <Show when={slot().figure && !changed(row)}>
            <span class="cas-dot" aria-hidden="true" />
          </Show>
          <input
            data-complete="cas"
            role="combobox"
            aria-autocomplete="list"
            aria-expanded="false"
            aria-controls="completions"
            data-math
            data-cas-row={row}
            type="text"
            class="inn cas-input"
            value={text(row)}
            onInput={(e) => setDraft(row, e.currentTarget.value)}
            onFocus={() => setActive(row)}
            onKeyDown={(event) => keys(event, row)}
            aria-label={t("cas.input", { row })}
            aria-description={subtaskLabel()}
            aria-invalid={ariaBool(failure() !== undefined)}
            aria-describedby={failure() ? `cas-error-${row}` : undefined}
            autocomplete="off"
            autocapitalize="off"
            spellcheck="false"
          />
        </form>
        <Show when={failure()}>
          {(e) => (
            <InputError
              error={e()}
              id={`cas-error-${row}`}
              onCreateSliders={() => void show(row, true, true)}
            />
          )}
        </Show>
        <Show when={changed(row) && !failure()}>
          <p class="hint">{t("cas.pending")}</p>
        </Show>
        {/* Glidere lages ikke ved Enter (S1); raden spør med samme knapp og tast som feilkortet.
            Skift+Enter i raden, eller i det tomme feltet under, trykker knappen. */}
        <Show when={!changed(row) && !failure() && (slot().undefinedNames ?? []).length > 0}>
          <p class="feil-handlinger cas-make-sliders">
            <button
              type="button"
              class="tekstknapp kant chip"
              title={t("algebra.makeSlidersKey")}
              aria-keyshortcuts={SLIDERS_SHORTCUT}
              onClick={() => void show(row, true, true)}
            >
              {makeSlidersLabel(slot().undefinedNames ?? [])}
            </button>{" "}
            <span class="hint">{t("algebra.makeSlidersKey")}</span>
          </p>
        </Show>
        <Show when={subtask()}>
          {/* Samme bokstav står alt over i loggen: radene under hører også til den. */}
          <Show when={slot().note}>
            {(note) => <Note class="hint cas-subtask-again" note={note()} />}
          </Show>
        </Show>
        <Show when={!changed(row) && !subtask()}>
          <Show when={!slot().figure || slot().result.length > 0}>
            <div class="svar">
              {/* Et likningssett vises med klamme, én likning per linje. */}
              <Show when={slot().inputDisplay}>
                {(latex) => (
                  <div class="cas-input-set">
                    <Formula latex={latex()} text={slot().input} />
                  </div>
                )}
              </Show>
              <Show when={slot().result.length > 0}>
                <Clip>
                  <output class="mat">
                    <ResultLines lines={rowLines(slot())} />
                  </output>
                </Clip>
              </Show>
              {/* Hvordan inntastingen ble tolket; står i DOM-rekkefølge etter svaret. En figurrad
                svarer med likningen sin og er verken definisjon eller likning. */}
              <Show when={!slot().figure}>
                <Show
                  when={slot().interpretation}
                  fallback={
                    <Show when={slot().defines || slot().equation}>
                      <span class={["cas-tag", { definisjon: !!slot().defines }]}>
                        {slot().defines ? t("cas.tag.definition") : t("cas.tag.equation")}
                      </span>
                    </Show>
                  }
                >
                  {(found) => (
                    <Show
                      when={found().reading !== "ask"}
                      fallback={<span class="cas-tag uklart">{t("cas.tag.unclear")}</span>}
                    >
                      <button
                        type="button"
                        class={[
                          "cas-tag cas-tag-valg",
                          { definisjon: found().reading === "definition" },
                        ]}
                        aria-haspopup="menu"
                        aria-expanded={ariaBool(reading()?.row === row)}
                        aria-label={t("cas.tag.change", {
                          tag: t(
                            found().reading === "definition"
                              ? "cas.tag.definition"
                              : "cas.tag.equation",
                          ),
                        })}
                        onPointerDown={(e) => e.preventDefault()}
                        onMouseDown={(e) => e.preventDefault()}
                        onClick={(e) => {
                          const box = e.currentTarget.getBoundingClientRect();
                          setReading({
                            x: box.left,
                            y: box.bottom + 4,
                            row,
                            opener: e.currentTarget,
                          });
                        }}
                      >
                        {found().reading === "definition"
                          ? t("cas.tag.definition")
                          : t("cas.tag.equation")}
                        <svg class="ik ik-s" viewBox="0 0 24 24" aria-hidden="true">
                          <path d="m6 9 6 6 6-6" />
                        </svg>
                      </button>
                    </Show>
                  )}
                </Show>
              </Show>
              {/* Bytter svaret i denne raden mellom eksakt form og desimalform. */}
              <Show when={slot().alternate}>
                <button
                  type="button"
                  class="ikonknapp cas-flip"
                  aria-label={t("cas.flip", { row })}
                  title={t("cas.flip", { row })}
                  onPointerDown={(e) => e.preventDefault()}
                  onMouseDown={(e) => e.preventDefault()}
                  onClick={() => void flip(row)}
                >
                  <svg class="ik cas-flip-ik" viewBox="0 0 44 18" aria-hidden="true">
                    <path d="M10 4.5C8.5 2 2 2 2 5.5S10 8.5 10 12.5 3.5 17 1.5 14" />
                    <path d="M15 7h14M15 11h14M17.5 4.5 14.5 9l3 4.5M26.5 4.5l3 4.5-3 4.5" />
                    <path d="M32 1.5v15h4a7.5 7.5 0 0 0 0-15z" />
                  </svg>
                </button>
              </Show>
            </div>
          </Show>
          <Show when={slot().interpretation?.reading === "ask" && slot().interpretation}>
            {(asked) => (
              <div
                class="cas-ask"
                role="group"
                aria-label={t("cas.ask.label")}
                onPointerDown={(e) => e.preventDefault()}
                onMouseDown={(e) => e.preventDefault()}
              >
                <span class="hint">{t("cas.ask.label")}</span>
                <button
                  type="button"
                  class="tekstknapp kant"
                  onClick={() => void interpret(row, "definition")}
                >
                  {t("cas.ask.define", { text: slot().input.trim() })}
                </button>
                <button
                  type="button"
                  class="tekstknapp kant"
                  onClick={() => void interpret(row, "equation")}
                >
                  {t("cas.ask.equation", { variable: asked().variable })}
                </button>
              </div>
            )}
          </Show>
          <Show when={slot().fromFigure}>
            {(figure) => <Note class="hint cas-figure" note={figure()} />}
          </Show>
          <Show when={slot().newPoints}>
            {(points) => <Note class="hint cas-figure cas-new-points" note={points()} />}
          </Show>
          <Show when={slot().error}>
            {(e) => (
              <p class="error" role="status">
                {errorText(e())}
              </p>
            )}
          </Show>
          {/* Ett navn har én definisjon (R-a): feilen og påstanden peker til raden som definerer. */}
          <Show when={slot().definedIn}>
            {(at) => (
              <>
                <Show when={!slot().error && slot().note}>
                  {(note) => <Note class="hint cas-figure cas-defined-above" note={note()} />}
                </Show>
                <button
                  type="button"
                  class="tekstknapp kant cas-go-to"
                  onPointerDown={(e) => e.preventDefault()}
                  onMouseDown={(e) => e.preventDefault()}
                  onClick={() => focusRow(at())}
                >
                  {t("cas.goToRow", { row: at() })}
                </button>
              </>
            )}
          </Show>
          {/* `=` svarer ikke sann eller usann (Q13): den nektede raden kan bli en sjekk med `==`. */}
          <Show when={slot().canCheck}>
            <button
              type="button"
              class="tekstknapp kant cas-check"
              onPointerDown={(e) => e.preventDefault()}
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => void check(row, slot().input)}
            >
              {t("cas.checkInstead", { text: slot().input.trim() })}
            </button>
          </Show>
          {/* Raden hører til den andre flaten: flytt den, eller regn ut det motoren foreslår. */}
          <Show when={slot().offer}>
            {(offer) => (
              <button
                type="button"
                class="tekstknapp kant cas-offer"
                onPointerDown={(e) => e.preventDefault()}
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => {
                  const o = offer();
                  if (o.type === "moveToSpace") void ctx.moveToSpace(row);
                  else ctx.rewrite(row, o.text);
                }}
              >
                {offer().type === "moveToSpace"
                  ? t("cas.offer.moveToSpace")
                  : t("cas.offer.rewrite", { text: (offer() as { text: string }).text })}
              </button>
            )}
          </Show>
          <CasRowBelow ctx={ctx} row={row} slot={slot} />
          <Show when={current() === row && slot().status === "ok"}>
            <NextSteps ctx={ctx} row={row} saved figure={slot().figure} object={slot().object} />
          </Show>
        </Show>
      </div>
      <div class="cas-side">
        {/* Slett er synlig på alle lagrede rader (brukerens valg 2026-12-08, etter lærerinnspill). */}
        <Show when={slot()}>
          <CasRowSide ctx={ctx} row={row} slot={slot} />
          <button
            type="button"
            class="ikonknapp"
            aria-label={t("cas.delete", { row })}
            title={t("cas.delete", { row })}
            onPointerDown={(e) => e.preventDefault()}
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => void remove(row)}
          >
            <svg class="ik" viewBox="0 0 24 24" aria-hidden="true">
              <path d="M6 6l12 12M18 6 6 18" />
            </svg>
          </button>
        </Show>
      </div>
    </li>
  );
}
