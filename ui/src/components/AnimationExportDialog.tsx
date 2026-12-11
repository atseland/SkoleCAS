// Dialogen for eksport av en animasjon som GIF eller PNG-filer.
import { createSignal, onCleanup, onSettled, Show } from "solid-js";
import type { ViewId } from "../api";
import { animationApi, type Animatable, type AnimationRequest } from "../animationApi";
import { dialog, setDialog } from "../commands";
import { imageRequest } from "../exporting";
import { t, type Key } from "../i18n";
import { panels } from "../layout";
import { fail, pauseAll } from "../state";
import DecimalInput from "./DecimalInput";
import Dialog from "./Dialog";
import { Choice } from "./SettingsPreferences";
import { newest } from "../queue";
import { reasonText } from "../transport";

const SIZES: [string, string][] = [
  ["480x320", "480 × 320"],
  ["800x600", "800 × 600"],
  ["1280x720", "1280 × 720"],
];

const degrees = (v: number) => Math.round((v * 180_000) / Math.PI) / 1000;
const round = (v: number) => Math.round(v * 1000) / 1000;

function Field(props: {
  label: string;
  value: number;
  min?: number;
  max?: number;
  onChange: (v: number) => void;
}) {
  return (
    <label class="field-row">
      <span>{props.label}</span>
      <input
        type="number"
        step="1"
        required
        min={props.min}
        max={props.max}
        value={props.value}
        onInput={(e) => {
          const value = e.currentTarget.valueAsNumber;
          if (Number.isInteger(value)) props.onChange(value);
        }}
      />
    </label>
  );
}

function DecimalField(props: { label: string; value: number; onChange: (v: number) => void }) {
  return (
    <label class="field-row">
      <span>{props.label}</span>
      <DecimalInput value={props.value} onValue={props.onChange} />
    </label>
  );
}

function ExportDialog(props: { onClose: () => void }) {
  const [view, setView] = createSignal<ViewId>("graphics");
  const [found, setFound] = createSignal<Animatable[]>();
  const [chosen, setChosen] = createSignal<number>();
  const [from, setFrom] = createSignal(0);
  const [to, setTo] = createSignal(1);
  const [frames, setFrames] = createSignal(40);
  const [fps, setFps] = createSignal(15);
  const [size, setSize] = createSignal("480x320");
  const [format, setFormat] = createSignal<AnimationRequest["format"]>("gif");
  const [progress, setProgress] = createSignal<{ done: number; total: number }>();
  const [working, setWorking] = createSignal(false);
  const [ready, setReady] = createSignal(false);
  const [status, setStatus] = createSignal<string>();
  const [problem, setProblem] = createSignal<string>();
  /** Hver ny eksport, og avbryting, gjør den forrige foreldet, så en pågående løkke gir seg. */
  const begin = newest();

  const object = () => found()?.find((o) => o.id === chosen());
  /** Vinkler vises og skrives i grader. */
  const shown = (o: Animatable, v: number) => (o.angle ? degrees(v) : round(v));

  /** `list` er objektene som sist ble satt; den som nettopp har satt dem, sender dem med. */
  function pick(id: number, list = found()) {
    setChosen(id);
    const o = list?.find((x) => x.id === id);
    if (!o) return;
    setFrom(shown(o, o.from));
    setTo(shown(o, o.to));
  }

  onSettled(() => {
    pauseAll();
    void (async () => {
      try {
        const list = await animationApi.objects(imageRequest("graphics", 1, false).viewport);
        setFound(list);
        if (list.length > 0) pick(list[0].id, list);
      } catch (reason) {
        fail(reason);
      }
    })();
  });

  function cancel() {
    begin();
    setWorking(false);
    setReady(false);
    setProgress(undefined);
    void animationApi.cancel().catch(fail);
  }

  onCleanup(() => {
    begin();
    void animationApi.cancel().catch(fail);
  });

  async function save() {
    const { done } = await animationApi.save();
    setReady(!done);
    if (done) setStatus(t("export.saved"));
  }

  async function attempt(action: () => Promise<void>) {
    setProblem(undefined);
    setStatus(undefined);
    try {
      await action();
    } catch (reason) {
      setWorking(false);
      setProblem(t("export.failed", { reason: reasonText(reason) }));
    }
  }

  const start = (event: Event) => {
    event.preventDefault();
    const o = object();
    if (!o) return;
    const current = begin();
    const engine = (v: number) => {
      if (v === shown(o, o.from)) return o.from;
      if (v === shown(o, o.to)) return o.to;
      return o.angle ? (v * Math.PI) / 180 : v;
    };
    const [width, height] = size().split("x").map(Number);
    void attempt(async () => {
      setReady(false);
      setWorking(true);
      let at = await animationApi.start({
        view: view(),
        viewport: imageRequest(view(), 1, false).viewport,
        object: o.id,
        from: engine(from()),
        to: engine(to()),
        frames: frames(),
        fps: fps(),
        width,
        height,
        format: format(),
      });
      // Avbrutt mens eksporten startet: da skal ingen framdrift vises.
      if (!current()) return;
      setProgress(at);
      while (current() && at.done < at.total) {
        at = await animationApi.step();
        if (current()) setProgress(at);
      }
      if (!current()) return;
      setWorking(false);
      setReady(true);
      await save();
    });
  };

  const label = (o: Animatable) =>
    o.name === o.driver
      ? t(o.kind === "point" ? "animation.point" : "animation.slider", { name: o.name })
      : t("animation.locus", { name: o.name, driver: o.driver });

  return (
    <Dialog title={t("animation.title")} onCancel={props.onClose}>
      <form class="wide-form" onSubmit={start}>
        <Show when={found()?.length === 0}>
          <p class="hint">{t("animation.none")}</p>
        </Show>
        <Show when={found()?.length ? found() : undefined}>
          {(list) => (
            <>
              <Choice<number>
                label={t("animation.object")}
                value={chosen() ?? list()[0].id}
                options={list().map((o) => [o.id, label(o)])}
                onChange={(id) => pick(id)}
              />
              <Show when={panels().includes("graphics2")}>
                <Choice<ViewId>
                  label={t("prefs.view")}
                  value={view()}
                  options={[
                    ["graphics", t("panel.graphics")],
                    ["graphics2", t("panel.graphics2")],
                  ]}
                  onChange={setView}
                />
              </Show>
              <div class="felt-par">
                <DecimalField
                  label={t(object()?.angle ? "animation.fromDegrees" : "animation.from")}
                  value={from()}
                  onChange={setFrom}
                />
                <DecimalField
                  label={t(object()?.angle ? "animation.toDegrees" : "animation.to")}
                  value={to()}
                  onChange={setTo}
                />
              </div>
              <div class="felt-par">
                <Field
                  label={t("animation.frames")}
                  value={frames()}
                  min={2}
                  max={600}
                  onChange={setFrames}
                />
                <Field
                  label={t("animation.fps")}
                  value={fps()}
                  min={1}
                  max={50}
                  onChange={setFps}
                />
              </div>
              <div class="felt-par">
                <Choice
                  label={t("animation.size")}
                  value={size()}
                  options={SIZES}
                  onChange={setSize}
                />
                <Choice<AnimationRequest["format"]>
                  label={t("animation.format")}
                  value={format()}
                  options={(["gif", "frames"] as const).map((f) => [
                    f,
                    t(`animation.format.${f}` as Key),
                  ])}
                  onChange={setFormat}
                />
              </div>
            </>
          )}
        </Show>
        <Show when={progress()}>
          {(p) => (
            <label class="animation-progress">
              <span>{t("animation.progress", { done: p().done, total: p().total })}</span>
              <progress max={p().total} value={p().done} />
            </label>
          )}
        </Show>
        <Show when={status()}>
          <p class="hint" role="status">
            {status()}
          </p>
        </Show>
        <Show when={problem()}>
          <p class="error" role="alert">
            {problem()}
          </p>
        </Show>
        <div class="actions">
          <Show when={working() || ready()}>
            <button type="button" class="leading" onClick={cancel}>
              {t("animation.cancel")}
            </button>
          </Show>
          <button type="button" onClick={() => props.onClose()}>
            {t("common.close")}
          </button>
          <Show
            when={!ready()}
            fallback={
              <button type="button" class="primary" onClick={() => void attempt(save)}>
                {t("animation.save")}
              </button>
            }
          >
            <button type="submit" class="primary" disabled={working() || chosen() === undefined}>
              {t("animation.start")}
            </button>
          </Show>
        </div>
      </form>
    </Dialog>
  );
}

export default function AnimationExport() {
  return (
    <Show when={dialog() === "animation"}>
      <ExportDialog onClose={() => setDialog(undefined)} />
    </Show>
  );
}
