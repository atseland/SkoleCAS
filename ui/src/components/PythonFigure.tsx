// Figurkortet i resultatet: «Figur n» og hvor den ble laget, figuren, merknaden «Tilpasset av SkoleCAS»
// når den vises som Lettlest, og knappene Kopier, Lagre … og Send til Graf. «Som i Python» er bildet
// matplotlib laget; «Lettlest» tegnes på nytt av dataene (readableFigure.ts). Kopier og Lagre gir alltid
// originalen.
import { createMemo, createSignal, For, Show } from "solid-js";
import { t } from "../i18n";
import type { Chunk } from "../python/consoleModel";
import { readableFigure, type Marker, type ReadableFigure, type ReadableSeries } from "../python/readableFigure";
import { FigureActions, type ImageSource } from "./PythonFigureActions";
import { settings } from "./pythonSettings";

/** Eksemplet under «Slik gjør du det selv i koden»: kode, ikke tekst som oversettes. */
const HOW_CODE = 'plt.plot(x, y, linewidth=4, marker="o", linestyle="--")';

type FigureChunk = Extract<Chunk, { kind: "figure" }>;

const FONT = "'DejaVu Sans', 'Bitstream Vera Sans', Verdana, sans-serif";

function MarkerShape(props: { marker: Marker; x: number; y: number; color: string; k: number }) {
  const r = 6 * props.k;
  const common = { fill: props.color, stroke: "var(--py-bakgrunn)", "stroke-width": 1.5 * props.k };
  return (
    <>
      {props.marker === "circle" && <circle cx={props.x} cy={props.y} r={r} {...common} />}
      {props.marker === "square" && <rect x={props.x - r * 0.92} y={props.y - r * 0.92} width={r * 1.84} height={r * 1.84} {...common} />}
      {props.marker === "triangle" && (
        <path d={`M${props.x} ${props.y - r * 1.15}L${props.x + r * 1.1} ${props.y + r * 0.85}L${props.x - r * 1.1} ${props.y + r * 0.85}Z`} {...common} />
      )}
      {props.marker === "diamond" && (
        <path d={`M${props.x} ${props.y - r * 1.25}L${props.x + r * 1.25} ${props.y}L${props.x} ${props.y + r * 1.25}L${props.x - r * 1.25} ${props.y}Z`} {...common} />
      )}
      {props.marker === "cross" && (
        <path
          d={`M${props.x - r} ${props.y - r}L${props.x + r} ${props.y + r}M${props.x + r} ${props.y - r}L${props.x - r} ${props.y + r}`}
          fill="none"
          stroke={props.color}
          stroke-width={3 * props.k}
        />
      )}
    </>
  );
}

function ReadableSvg(props: { figure: ReadableFigure; label: string; id: string }) {
  const f = () => props.figure;
  const k = () => f().k;
  const text = { "font-family": FONT, fill: "var(--py-blekk)" } as const;
  const dash = (s: ReadableSeries, scale = 1) =>
    s.dash ? s.dash.split(" ").map((n) => Number(n) * scale * k()).join(" ") : undefined;
  return (
    <svg width="100%" viewBox={`0 0 ${f().width} ${f().height}`} role="img" aria-label={props.label} class="python-figure-svg" data-readable="">
      <defs>
        <clipPath id={props.id}>
          <rect x={f().box.x} y={f().box.y} width={f().box.w} height={f().box.h} />
        </clipPath>
      </defs>
      <rect width={f().width} height={f().height} fill="var(--py-bakgrunn)" />
      <path
        d={[
          ...f().xTicks.map((tick) => `M${tick.at} ${f().box.y + f().box.h}v${5 * k()}`),
          ...f().yTicks.map((tick) => `M${f().box.x} ${tick.at}h${-5 * k()}`),
        ].join("")}
        stroke="var(--py-blekk)"
        stroke-width={1.1 * k()}
        fill="none"
      />
      <For each={f().xTicks}>
        {(tick) => (
          <text x={tick.at} y={f().box.y + f().box.h + 24 * k()} text-anchor="middle" font-size={String(18 * k())} {...text}>
            {tick.text}
          </text>
        )}
      </For>
      <For each={f().yTicks}>
        {(tick) => (
          <text x={f().box.x - 8 * k()} y={tick.at + 6 * k()} text-anchor="end" font-size={String(18 * k())} {...text}>
            {tick.text}
          </text>
        )}
      </For>
      <Show when={f().title}>
        {(title) => (
          <text x={f().box.x + f().box.w / 2} y={f().box.y - 8 * k()} text-anchor="middle" font-size={String(22 * k())} {...text}>
            {title()}
          </text>
        )}
      </Show>
      <Show when={f().xlabel}>
        {(label) => (
          <text x={f().box.x + f().box.w / 2} y={f().height - 6 * k()} text-anchor="middle" font-size={String(20 * k())} {...text}>
            {label()}
          </text>
        )}
      </Show>
      <Show when={f().ylabel}>
        {(label) => (
          <text
            transform={`translate(${18 * k()} ${f().box.y + f().box.h / 2}) rotate(-90)`}
            text-anchor="middle"
            font-size={String(20 * k())}
            {...text}
          >
            {label()}
          </text>
        )}
      </Show>
      <g clip-path={`url(#${props.id})`}>
        <For each={f().series}>
          {(s) => (
            <>
              <For each={s.paths}>
                {(d) => (
                  <path d={d} fill="none" stroke={s.color} stroke-width={4 * k()} stroke-linejoin="round" stroke-dasharray={dash(s)} />
                )}
              </For>
              <For each={s.marks}>{([x, y]) => <MarkerShape marker={s.marker} x={x} y={y} color={s.color} k={k()} />}</For>
            </>
          )}
        </For>
      </g>
      <For each={f().series.filter((s) => s.label)}>
        {(s) => (
          <text
            x={s.label!.x}
            y={s.label!.y}
            text-anchor={s.label!.inside ? "end" : "start"}
            font-size={String(22 * k())}
            font-weight="700"
            font-family={FONT}
            fill={s.color}
          >
            {s.name}
          </text>
        )}
      </For>
      <rect x={f().box.x} y={f().box.y} width={f().box.w} height={f().box.h} fill="none" stroke="var(--py-blekk)" stroke-width={1.1 * k()} />
      <Show when={f().legend}>
        {(legend) => (
          <>
            <rect
              x={legend().x}
              y={legend().y}
              width={legend().w}
              height={legend().h}
              rx={3 * k()}
              fill="var(--py-bakgrunn)"
              fill-opacity="0.8"
              stroke="#cccccc"
              stroke-width={1.1 * k()}
            />
            <For each={legend().rows}>
              {(row) => (
                <>
                  <path
                    d={`M${legend().x + 6 * k()} ${row.y}h${36 * k()}`}
                    stroke={row.series.color}
                    stroke-width={4 * k()}
                    stroke-dasharray={dash(row.series, 0.7)}
                  />
                  <MarkerShape marker={row.series.marker} x={legend().x + 24 * k()} y={row.y} color={row.series.color} k={k()} />
                  <text x={legend().x + 52 * k()} y={row.y + 6 * k()} font-size={String(18 * k())} {...text}>
                    {row.series.name}
                  </text>
                </>
              )}
            </For>
          </>
        )}
      </Show>
    </svg>
  );
}

/** Merknaden som står under en figur vi har tegnet på nytt. */
function Custom() {
  const [how, setHow] = createSignal(false);
  return (
    <div class="tilpasset" role="note">
      <svg class="ik" viewBox="0 0 24 24" aria-hidden="true">
        <path d="M2.5 12s3.5-6.5 9.5-6.5 9.5 6.5 9.5 6.5-3.5 6.5-9.5 6.5S2.5 12 2.5 12Z" />
        <circle cx="12" cy="12" r="3" />
      </svg>
      <div class="python-custom-body">
        <p>
          <b>{t("python.custom.title")}</b> {t("python.custom.text")}
        </p>
        <div class="knapperad python-custom-links">
          <button type="button" class="lenkeknapp" aria-expanded={how()} onClick={() => setHow(!how())}>
            {t("python.custom.how")}
          </button>
          <button type="button" class="lenkeknapp" onClick={() => settings.setFigures("asPython")}>
            {t("python.custom.off")}
          </button>
        </div>
        <Show when={how()}>
          <p>{t("python.custom.howText")}</p>
          <pre class="mono python-custom-code">{HOW_CODE}</pre>
        </Show>
      </div>
    </div>
  );
}

export default function PythonFigure(props: {
  chunk: FigureChunk;
  onCopy: (n: number, png: ImageSource) => Promise<boolean>;
  onSave: (n: number, png: ImageSource) => void;
  onSend: (n: number, data: NonNullable<FigureChunk["data"]>) => void;
}) {
  const c = () => props.chunk;
  const readable = createMemo(() =>
    settings.figures() === "readable" ? readableFigure(c().width, c().height, c().data, c().description) : null,
  );
  const origin = () =>
    c().line > 0
      ? c().file
        ? t("python.figure.madeInFile", { line: c().line, file: c().file })
        : t("python.figure.made", { line: c().line })
      : t("python.figure.madeUnknown");
  return (
    <figure class="figurkort python-figure" data-figure={c().n}>
      <div class="python-figure-head">
        <span class="python-figure-title">{t("python.figure", { n: c().n })}</span>
        <span class="liten dempet">{origin()}</span>
      </div>
      <Show
        when={readable()}
        fallback={<img src={c().url} width={c().width} height={c().height} alt={c().alt} />}
      >
        {(figure) => <ReadableSvg figure={figure()} label={c().alt} id={`python-clip-${c().n}`} />}
      </Show>
      <Show when={readable()}>
        <Custom />
      </Show>
      <FigureActions
        n={c().n}
        png={() => c().png}
        onCopy={props.onCopy}
        onSave={props.onSave}
        onSend={c().data ? () => props.onSend(c().n, c().data!) : undefined}
      />
    </figure>
  );
}
