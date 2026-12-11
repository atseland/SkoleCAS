// Turtle-tegningen i resultatfeltet: lerretet som animeres, alt-tekst når tegningen er ferdig, og
// «Vis ferdig» mens den tegnes. Lerretet står alltid på sin egen bakgrunn (hvit som standard), også
// i mørkt tema, som plottene.
import { createSignal, onSettled, Show } from "solid-js";
import { t } from "../i18n";
import { FigureActions, type ImageSource } from "./PythonFigureActions";
import { TurtlePlayer, type TurtleScene } from "../python/turtleScene";

const reducedMotion = () => window.matchMedia("(prefers-reduced-motion: reduce)").matches;

export function turtleText(n: number, scene: TurtleScene): string {
  const s = scene.summary();
  const parts: string[] = [];
  if (s.lines)
    parts.push(s.lines === 1 ? t("python.turtle.line") : t("python.turtle.lines", { n: s.lines }));
  if (s.fills)
    parts.push(s.fills === 1 ? t("python.turtle.fill") : t("python.turtle.fills", { n: s.fills }));
  if (s.dots)
    parts.push(s.dots === 1 ? t("python.turtle.dot") : t("python.turtle.dots", { n: s.dots }));
  const list = new Intl.ListFormat(document.documentElement.lang || "nb", { type: "conjunction" });
  let text = `${t("python.figure", { n })}: ${t("python.turtle.drawing")}`;
  text += parts.length ? ` ${t("python.turtle.with", { parts: list.format(parts) })}.` : ".";
  if (s.texts.length)
    text += ` ${t("python.turtle.texts", { texts: list.format(s.texts.slice(0, 5).map((x) => `«${x}»`)) })}.`;
  return text;
}

export default function PythonTurtle(props: {
  scene: TurtleScene;
  n: number;
  onCopy: (n: number, png: ImageSource) => Promise<boolean>;
  onSave: (n: number, png: ImageSource) => void;
}) {
  let canvas!: HTMLCanvasElement;
  let player: TurtlePlayer | undefined;
  const [done, setDone] = createSignal(false);
  // oxlint-disable-next-line solid/reactivity -- startteksten; `n` er fast per tegning, og `onDone` bytter teksten
  const [label, setLabel] = createSignal(t("python.turtle.drawingNow", { n: props.n }));

  onSettled(() => {
    player = new TurtlePlayer(props.scene, canvas, {
      instant: reducedMotion(),
      onDone: () => {
        setDone(true);
        setLabel(turtleText(props.n, props.scene));
      },
    });
    return () => player?.dispose();
  });

  return (
    <figure class="figurkort python-figure python-turtle">
      <div class="python-figure-head">
        <span class="python-figure-title">{t("python.figure", { n: props.n })}</span>
        <span class="liten dempet">{t("python.figure.madeTurtle")}</span>
      </div>
      <canvas ref={canvas} role="img" aria-label={label()} />
      <FigureActions
        n={props.n}
        png={() => props.scene.png()}
        onCopy={props.onCopy}
        onSave={props.onSave}
      >
        <Show when={!done()}>
          <button type="button" class="tekstknapp" onClick={() => player?.skip()}>
            {t("python.turtle.skip")}
          </button>
        </Show>
      </FigureActions>
    </figure>
  );
}
