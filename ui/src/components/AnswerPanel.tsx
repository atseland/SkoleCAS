// Besvarelsen som panel til høyre for arbeidsområdet (docs/besvarelse.md U2, beskrevet i
// docs/design/system/components/Besvarelse): den valgte oppgaven med én seksjon per deloppgave, ●/○ per rad,
// figuren med «Juster», svarfeltet og «Svar uten deloppgave». Motoren regner ut alt
// (`answer_view`); panelet viser det og sender elevens valg.
import { createEffect, createSignal, For, onCleanup, Show } from "solid-js";
import {
  answerApi,
  confirmationCount,
  confirmedOr,
  deleteAnswer,
  draftOf,
  failureOf,
  FIGURE_H,
  FIGURE_W,
  include,
  outdated,
  viewArrived,
  writeAnswer,
} from "../answers";
import type { AnswerRow, AnswerSection, AnswerView, Bounds } from "../generated/dto";
import { t } from "../i18n";
import { rowLines } from "../lists";
import { svgUrl } from "../canvas";
import { leavingDocument } from "../documentScope";
import { calmRevision, fail, refresh } from "../state";
import { inform } from "../toast";
import { reasonText } from "../transport";
import AdjustFigure from "./AdjustFigure";
import { deliveryMode } from "../delivery";
import Formula from "./Formula";
import ResultLines from "./ResultLines";
import { ariaBool } from "../aria";
import "../styles/answers.css";

const label = (letter: string | null) => (letter ? `${letter})` : "");

export default function AnswerPanel() {
  const [view, setView] = createSignal<AnswerView>();
  let asked = 0;
  // Hentes på nytt når innholdet er endret (ikke for hvert steg i en dra-bevegelse).
  createEffect(calmRevision, () => {
    const mine = ++asked;
    const before = confirmationCount();
    answerApi.view().then(
      (next) => {
        if (mine !== asked) return;
        // Et svar ble bekreftet mens hentingen pågikk; den kan ha den gamle teksten.
        if (before !== confirmationCount()) return void refresh();
        viewArrived();
        setView(next);
      },
      (reason) => mine === asked && !outdated(reason) && fail(reason),
    );
  });
  onCleanup(() => {
    asked++;
  });

  const status = () => {
    const missing = view()?.missing ?? [];
    return missing.length
      ? t("answers.missing", { letters: missing.map((l) => `${l})`).join(", ") })
      : t("answers.allAnswered");
  };
  const empty = () => {
    const v = view();
    return v !== undefined && v.sections.length === 0 && v.orphans.length === 0;
  };

  return (
    <section class="answer-panel" aria-label={t("answers.title")} inert={deliveryMode() === "pdf"}>
      <header class="answer-head">
        <h2>{t("answers.title")}</h2>
        <Show when={view()?.sections.some((s) => s.letter)}>
          <span class={["answer-status", { ok: (view()?.missing.length ?? 0) === 0 }]}>
            {status()}
          </span>
        </Show>
      </header>
      <div class="answer-doc">
        <Show when={empty()}>
          <p class="hint">{t("answers.none")}</p>
        </Show>
        {/* Etter plass, ikke etter objekt: hver henting gir nye objekter, og svarfeltet eleven
            skriver i (og figuren) skal stå, ikke bygges på nytt. */}
        <For keyed={false} each={view()?.sections ?? []}>
          {(section) => <Section section={section()} />}
        </For>
        <For each={view()?.orphans ?? []}>
          {(orphan) => (
            <div class="answer-orphan" role="note">
              <b>{t("answers.orphan", { letter: orphan.letter })}</b>: «{orphan.text}»{" "}
              {t("answers.orphanText", { letter: orphan.letter })}{" "}
              <button
                type="button"
                class="chip"
                onClick={() => void removeOrphan(orphan.letter, orphan.text)}
              >
                {t("answers.delete")}
              </button>
            </div>
          )}
        </For>
      </div>
    </section>
  );
}

/**
 * Slett et svar uten merke; beskjeden etterpå kan skrive det tilbake. Tilbudet trekkes når noe nytt
 * er skrevet for bokstaven, så angringen ikke skriver over det.
 */
async function removeOrphan(letter: string, text: string) {
  const unchanged = await deleteAnswer(letter, text);
  if (!unchanged) return;
  inform(() => t("answers.deleted", { letter }), "info", {
    action: {
      label: () => t("answers.undo"),
      run: () => {
        if (unchanged()) void writeAnswer(letter, text);
      },
    },
    valid: unchanged,
  });
}

function Section(props: { section: AnswerSection }) {
  const letter = () => props.section.letter;
  return (
    <div class="answer-section" data-letter={letter() ?? ""}>
      <Show when={letter()}>
        {(shown) => (
          <h3>
            {label(shown())}
            <Show when={props.section.missing && !draftOf(shown())?.trim()}>
              <span class="answer-missing">{t("answers.missingOne")}</span>
            </Show>
          </h3>
        )}
      </Show>
      <div class="answer-work">
        <div class="answer-rows">
          {/* Etter plass (flate og radnummer; radene har ingen annen fast id): ●/○ som trykkes,
              står, så fokus blir på knappen. */}
          <For keyed={false} each={props.section.rows}>
            {(row) => <Row row={row()} />}
          </For>
        </div>
        <Show when={props.section.figure}>
          <FigureBox letter={letter()} />
        </Show>
      </div>
      {/* Ett felt per bokstav: får seksjonen en annen bokstav, er det et annet felt. */}
      <Show when={letter()} keyed>
        {(l) => <AnswerField letter={l} saved={props.section.answer ?? ""} />}
      </Show>
    </div>
  );
}

function Row(props: { row: AnswerRow }) {
  const row = () => props.row.row;
  const latex = () => row().inputDisplay ?? row().inputLatex;
  const failed = () => row().status === "error";
  return (
    <div class={["answer-row", { off: !props.row.included }]}>
      <span class="answer-nr">
        ({row().row})
        <Show when={props.row.surface === "space"}>
          <span class="tag3d">{t("answers.space")}</span>
        </Show>
      </span>
      <span class="answer-math">
        <Show when={latex()} fallback={<span>{row().input}</span>}>
          <Formula latex={latex()} text={row().input} />
        </Show>
        <Show when={failed()}>
          <span class="answer-out answer-failed">{t("answers.rowError")}</span>
        </Show>
        <Show when={!failed() && row().result.length > 0}>
          <span class="answer-out mat">
            <ResultLines lines={rowLines(row())} />
          </span>
        </Show>
      </span>
      <button
        type="button"
        class="answer-toggle"
        aria-pressed={ariaBool(props.row.included)}
        aria-label={t(props.row.included ? "answers.exclude" : "answers.include", {
          row: row().row,
        })}
        title={t(props.row.included ? "answers.exclude" : "answers.include", { row: row().row })}
        onClick={() => void include(props.row.surface, row().row, row().input, !props.row.included)}
      >
        {props.row.included ? "●" : "○"}
      </button>
    </div>
  );
}

function AnswerField(props: { letter: string; saved: string }) {
  const value = () => draftOf(props.letter) ?? confirmedOr(props.letter, props.saved);
  const failure = () => failureOf(props.letter);
  return (
    <>
      <textarea
        class="answer-field"
        rows={2}
        value={value()}
        readonly={leavingDocument()}
        placeholder={t("answers.placeholder")}
        aria-label={t("answers.field", { letter: props.letter })}
        aria-invalid={ariaBool(failure() !== undefined)}
        onInput={(event) => writeAnswer(props.letter, event.currentTarget.value)}
      />
      <Show when={failure()}>
        {(reason) => (
          <p class="answer-error" role="alert">
            {reasonText(reason())}
          </p>
        )}
      </Show>
    </>
  );
}

function FigureBox(props: { letter: string | null }) {
  const [svg, setSvg] = createSignal<string>();
  const [adjusting, setAdjusting] = createSignal(false);
  let asked = 0;
  createEffect(
    () => {
      calmRevision();
      return props.letter;
    },
    (letter) => {
      const mine = ++asked;
      answerApi.figure(letter, FIGURE_W, FIGURE_H).then(
        (figure) => mine === asked && setSvg(figure.svg ?? undefined),
        (reason) => mine === asked && !outdated(reason) && fail(reason),
      );
    },
  );
  onCleanup(() => {
    asked++;
  });
  const name = () =>
    props.letter ? t("answers.figure", { letter: props.letter }) : t("answers.figureFirst");
  return (
    <div class="answer-figure">
      <Show when={svg()}>
        {(source) => <img src={svgUrl(source())} alt={name()} width={FIGURE_W} height={FIGURE_H} />}
      </Show>
      <button type="button" title={t("answers.adjustHint")} onClick={() => setAdjusting(true)}>
        {t("answers.adjust")}
      </button>
      <Show when={adjusting()}>
        <AdjustFigure
          letter={props.letter}
          onClose={(saved?: Bounds | null) => {
            setAdjusting(false);
            if (saved !== undefined) void refresh();
          }}
        />
      </Show>
    </div>
  );
}
