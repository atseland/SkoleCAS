// «Send til grafikk»: eleven velger hvilke linjer og punktsett fra plottet som blir objekter i
// SkoleCAS. Motoren lager punktlistene (og en polylinje for hver linje), tynner ut det som er for
// stort og gir ett angresteg; her vises bare valget og svaret.
import { createMemo, createSignal, For, Show } from "solid-js";
import type { PythonSent } from "../generated/dto";
import { language, t } from "../i18n";
import { flushView, holdView, loadView } from "../prefs";
import type { FigureData } from "../python/runner";
import { fail, objects } from "../state";
import { inform } from "../toast";
import { call, reasonText } from "../transport";
import Dialog from "./Dialog";
import { ariaBool } from "../aria";

/** Lengste navn motoren lager av en `label=` (se docs/python.md). */
const MAX_NAME = 30;

/**
 * Navnet motoren gir en punktliste ut fra `label=`: matte mellom `$` og alt som ikke er bokstav
 * eller siffer fjernes. Tomt eller ikke bokstav først betyr at motoren gir `dataN`. Dette er bare
 * forhåndsvisningen; motoren avgjør navnet.
 */
export function listName(label: string): string | null {
  // oxlint-disable-next-line typescript/no-misused-spread -- bare \p{L}\p{N} er igjen (ingen kombinerende tegn), så hvert kodepunkt er ett tegn
  const name = [...label.replace(/\$[^$]*\$/g, "").replace(/[^\p{L}\p{N}]/gu, "")]
    .slice(0, MAX_NAME)
    .join("");
  return /^\p{L}/u.test(name) ? name : null;
}

/** Antall med tusenskille for språket (12 000). */
/** Punktene i en serie; `null` er et brudd og telles ikke. */
const pointCount = (item: { points: unknown[] }) => item.points.filter((p) => p !== null).length;
const amount = (n: number) =>
  new Intl.NumberFormat(language() === "en" ? "en-GB" : "nb-NO").format(n);

export default function PythonSendDialog(props: {
  n: number;
  data: FigureData;
  onClose: () => void;
}) {
  const series = () => props.data.series;
  const [chosen, setChosen] = createSignal(series().map(() => true));
  // oxlint-disable-next-line solid/reactivity -- startverdi: dialogen er modal, så figuren byttes ikke mens den er åpen
  const [useView, setUseView] = createSignal(props.data.view !== null);
  const [problem, setProblem] = createSignal<string | null>(null);
  const [busy, setBusy] = createSignal(false);

  /** Punktlistene som fantes fra før, de kan få nye punkter. */
  const lists = createMemo(
    () =>
      new Set(
        objects()
          .filter((o) => o.kind === "list" && o.name)
          .map((o) => o.name!),
      ),
  );
  /** Navnene i dialogen: `label=`, ellers `data1`, `data2` … (første ledige, som motoren gjør det). */
  const names = createMemo(() => {
    const taken = new Set(objects().flatMap((o) => (o.name ? [o.name] : [])));
    let next = 1;
    return series().map((item) => {
      const own = listName(item.name);
      if (own) return own;
      while (taken.has(`data${next}`)) next++;
      taken.add(`data${next}`);
      return `data${next++}`;
    });
  });
  const updates = (index: number) => {
    const name = listName(series()[index].name);
    return name !== null && lists().has(name);
  };
  const count = () => chosen().filter(Boolean).length;

  async function send(event: SubmitEvent) {
    event.preventDefault();
    if (busy() || count() === 0) return;
    setBusy(true);
    setProblem(null);
    const request = {
      series: series().filter((_, i) => chosen()[i]),
      ...(useView() && props.data.view ? { view: props.data.view } : {}),
    };
    let sent: PythonSent | undefined;
    // Knappen frigjøres også når hentingen etterpå feiler (f.eks. `confirmSurface` i `loadView`).
    try {
      // Utsnittet eies av grensesnittet mens det lever: send det som står nå først, og hent det
      // motoren setter etterpå, så neste automatiske sending ikke legger det gamle utsnittet tilbake.
      await flushView();
      holdView();
      try {
        sent = await call<PythonSent>("python_to_graphics", request);
      } catch (reason) {
        setProblem(reasonText(reason));
      }
      // Henter også innholdet.
      await loadView();
    } finally {
      setBusy(false);
    }
    if (!sent) return;
    const done = sent;
    inform(() => {
      const parts = [t("python.send.created", { names: done.created.join(", ") })];
      if (done.updated.length > 0)
        parts.push(t("python.send.updated", { names: done.updated.join(", ") }));
      for (const cut of done.thinned)
        parts.push(
          t("python.send.thinned", { name: cut.name, from: amount(cut.from), to: amount(cut.to) }),
        );
      return parts.join(" ");
    });
    props.onClose();
  }

  return (
    <Dialog title={t("python.send.title", { n: props.n })} onCancel={props.onClose}>
      <form class="python-send" onSubmit={(event) => void send(event).catch(fail)}>
        <fieldset>
          <legend>{t("python.send.series")}</legend>
          <ul>
            <For each={series()}>
              {(item, i) => (
                <li>
                  <label>
                    <input
                      type="checkbox"
                      checked={chosen()[i()]}
                      onChange={(e) =>
                        setChosen((all) =>
                          all.map((on, k) => (k === i() ? e.currentTarget.checked : on)),
                        )
                      }
                    />
                    <strong>{names()[i()]}</strong>{" "}
                    <span>
                      {item.kind === "line" ? t("python.send.line") : t("python.send.points")},{" "}
                      {pointCount(item) === 1
                        ? t("python.send.countOne")
                        : t("python.send.count", { n: amount(pointCount(item)) })}
                    </span>
                    <Show when={updates(i())}>
                      {" "}
                      <em>{t("python.send.update")}</em>
                    </Show>
                  </label>
                </li>
              )}
            </For>
          </ul>
        </fieldset>
        <Show when={props.data.view}>
          <label>
            <input
              type="checkbox"
              checked={useView()}
              onChange={(e) => setUseView(e.currentTarget.checked)}
            />{" "}
            {t("python.send.view")}
          </label>
        </Show>
        <Show when={problem()}>
          <p class="error" role="alert">
            {problem()}
          </p>
        </Show>
        <div class="actions">
          <button type="button" onClick={() => props.onClose()}>
            {t("common.cancel")}
          </button>
          <button type="submit" class="primary" aria-disabled={ariaBool(busy() || count() === 0)}>
            {t("python.send.submit")}
          </button>
        </div>
      </form>
    </Dialog>
  );
}
