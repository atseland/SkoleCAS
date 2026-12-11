// Figurkortet i resultatet: «Figur n» og hvor den ble laget, figuren, merknaden «Tilpasset av SkoleCAS»
// når den vises som Lettlest, og knappene Kopier, Lagre … og Send til CAS og grafikk. «Som i Python» er bildet
// matplotlib laget; «Lettlest» tegnes på nytt av dataene (readableFigure.ts). Kopier og Lagre gir alltid
// originalen.
import { createMemo, createSignal, For, Match, Show, Switch } from "solid-js";
import { t } from "../i18n";
import type { Chunk } from "../python/consoleModel";
import {
  readableFigure,
  type Fill,
  type Marker,
  type PieceText,
  type ReadableFigure,
  type ReadableSeries,
} from "../python/readableFigure";
import { FigureActions, type ImageSource } from "./PythonFigureActions";
import { settings } from "./pythonSettings";
import { ariaBool } from "../aria";

/** Eksemplet under «Slik gjør du det selv i koden»: kode, ikke tekst som oversettes. */
const HOW_CODE = 'plt.plot(x, y, linewidth=4, marker="o", linestyle="--")';

type FigureChunk = Extract<Chunk, { kind: "figure" }>;

const FONT = "'DejaVu Sans', 'Bitstream Vera Sans', Verdana, sans-serif";

function MarkerShape(props: { marker: Marker; x: number; y: number; color: string; k: number }) {
  // Funksjoner, ikke verdier: skalaen `k` kan endres mens figuren står.
  const r = () => 6 * props.k;
  const edge = () => 1.5 * props.k;
  return (
    <>
      {props.marker === "circle" && (
        <circle
          cx={props.x}
          cy={props.y}
          r={r()}
          fill={props.color}
          stroke="var(--py-bakgrunn)"
          stroke-width={edge()}
        />
      )}
      {props.marker === "square" && (
        <rect
          x={props.x - r() * 0.92}
          y={props.y - r() * 0.92}
          width={r() * 1.84}
          height={r() * 1.84}
          fill={props.color}
          stroke="var(--py-bakgrunn)"
          stroke-width={edge()}
        />
      )}
      {props.marker === "triangle" && (
        <path
          d={`M${props.x} ${props.y - r() * 1.15}L${props.x + r() * 1.1} ${props.y + r() * 0.85}L${props.x - r() * 1.1} ${props.y + r() * 0.85}Z`}
          fill={props.color}
          stroke="var(--py-bakgrunn)"
          stroke-width={edge()}
        />
      )}
      {props.marker === "diamond" && (
        <path
          d={`M${props.x} ${props.y - r() * 1.25}L${props.x + r() * 1.25} ${props.y}L${props.x} ${props.y + r() * 1.25}L${props.x - r() * 1.25} ${props.y}Z`}
          fill={props.color}
          stroke="var(--py-bakgrunn)"
          stroke-width={edge()}
        />
      )}
      {props.marker === "cross" && (
        <path
          d={`M${props.x - r()} ${props.y - r()}L${props.x + r()} ${props.y + r()}M${props.x + r()} ${props.y - r()}L${props.x - r()} ${props.y + r()}`}
          fill="none"
          stroke={props.color}
          stroke-width={3 * props.k}
        />
      )}
    </>
  );
}

/** Skravurmønstrene (antall: PATTERN_COUNT i readableFigure.ts): hvite streker over fargen. */
function PatternBody(props: { pattern: number; k: number }) {
  // Funksjoner, ikke verdier: skalaen `k` kan endres mens figuren står.
  const size = () => 10 * props.k;
  const Line = (line: { d: string }) => (
    <path d={line.d} stroke="#ffffff" stroke-width={2.5 * props.k} fill="none" />
  );
  return (
    <Switch fallback={<Line d={`M${size() / 2} 0V${size()}M0 ${size() / 2}H${size()}`} />}>
      <Match when={props.pattern === 0}>
        <Line
          d={`M0 ${size()}L${size()} 0M${-size() / 2} ${size() / 2}L${size() / 2} ${-size() / 2}M${size() / 2} ${size() * 1.5}L${size() * 1.5} ${size() / 2}`}
        />
      </Match>
      <Match when={props.pattern === 1}>
        <Line
          d={`M0 0L${size()} ${size()}M${-size() / 2} ${size() / 2}L${size() / 2} ${size() * 1.5}M${size() / 2} ${-size() / 2}L${size() * 1.5} ${size() / 2}`}
        />
      </Match>
      <Match when={props.pattern === 2}>
        <circle cx={size() / 2} cy={size() / 2} r={2.2 * props.k} fill="#ffffff" />
      </Match>
      <Match when={props.pattern === 3}>
        <Line d={`M0 ${size() / 2}H${size()}`} />
      </Match>
    </Switch>
  );
}

const fillKey = (fill: Fill) => `${fill.color}|${fill.pattern}`;

function ReadableSvg(props: { figure: ReadableFigure; label: string; id: string }) {
  const f = () => props.figure;
  const k = () => f().k;
  const text = { "font-family": FONT, fill: "var(--py-blekk)" } as const;
  const dash = (s: ReadableSeries, scale = 1) =>
    s.dash
      ? s.dash
          .split(" ")
          .map((n) => Number(n) * scale * k())
          .join(" ")
      : undefined;
  /** Hvert fyll (farge + skravur) som brukes, med en id til mønsteret. */
  const fills = createMemo(() => {
    const map = new Map<string, Fill & { pattern: number }>();
    const add = (fill: Fill) => {
      if (fill.pattern !== null) map.set(fillKey(fill), { ...fill, pattern: fill.pattern });
    };
    for (const bar of f().bars) add(bar.fill);
    for (const wedge of f().wedges) add(wedge.fill);
    for (const row of f().legend?.rows ?? []) if (row.glyph.kind === "fill") add(row.glyph.fill);
    return [...map.entries()];
  });
  const fillId = (fill: Fill) =>
    `${props.id}-f${fills().findIndex(([key]) => key === fillKey(fill))}`;
  const paint = (fill: Fill) => (fill.pattern === null ? fill.color : `url(#${fillId(fill)})`);
  const Pieces = (p: { label: PieceText[] }) => (
    <For each={p.label}>
      {(piece) =>
        piece.sup ? (
          <tspan dy={String(-7 * k())} font-size={String(12.6 * k())}>
            {piece.t}
          </tspan>
        ) : (
          <tspan>{piece.t}</tspan>
        )
      }
    </For>
  );
  const xTickY = () => (f().xSide === "bottom" ? f().box.y + f().box.h : f().box.y);
  const tickLen = (minor: boolean) => (minor ? 3 : 5) * k();
  return (
    <svg
      width="100%"
      viewBox={`${f().view.x} ${f().view.y} ${f().view.w} ${f().view.h}`}
      role="img"
      aria-label={props.label}
      class="python-figure-svg"
      data-readable=""
    >
      <defs>
        <clipPath id={props.id}>
          <rect x={f().box.x} y={f().box.y} width={f().box.w} height={f().box.h} />
        </clipPath>
        <For each={fills()}>
          {([, fill]) => (
            <pattern
              id={fillId(fill)}
              width={10 * k()}
              height={10 * k()}
              patternUnits="userSpaceOnUse"
            >
              <rect width={10 * k()} height={10 * k()} fill={fill.color} />
              <PatternBody pattern={fill.pattern} k={k()} />
            </pattern>
          )}
        </For>
      </defs>
      <rect
        x={f().view.x}
        y={f().view.y}
        width={f().view.w}
        height={f().view.h}
        fill="var(--py-bakgrunn)"
      />
      <Show when={f().grid}>
        <path
          d={f().grid}
          stroke="#b0b0b0"
          stroke-width={1.2 * k()}
          fill="none"
          clip-path={`url(#${props.id})`}
        />
      </Show>
      <path
        d={[
          ...f().xTicks.map(
            (tick) =>
              `M${tick.at} ${xTickY()}v${(f().xSide === "bottom" ? 1 : -1) * tickLen(tick.minor)}`,
          ),
          ...f().yAxes.flatMap((axis) =>
            axis.ticks.map((tick) => {
              const x = axis.side === "left" ? f().box.x : f().box.x + f().box.w;
              return `M${x} ${tick.at}h${(axis.side === "left" ? -1 : 1) * tickLen(tick.minor)}`;
            }),
          ),
        ].join("")}
        stroke="var(--py-blekk)"
        stroke-width={1.1 * k()}
        fill="none"
      />
      <For each={f().xTicks.filter((tick) => tick.label.length > 0)}>
        {(tick) => (
          <text
            x={tick.at}
            y={f().xSide === "bottom" ? f().box.y + f().box.h + 24 * k() : f().box.y - 10 * k()}
            text-anchor="middle"
            font-size={String(18 * k())}
            {...text}
          >
            <Pieces label={tick.label} />
          </text>
        )}
      </For>
      <For each={f().yAxes}>
        {(axis) => (
          <>
            <For each={axis.ticks.filter((tick) => tick.label.length > 0)}>
              {(tick) => (
                <text
                  x={axis.side === "left" ? f().box.x - 8 * k() : f().box.x + f().box.w + 8 * k()}
                  y={tick.at + 6 * k()}
                  text-anchor={axis.side === "left" ? "end" : "start"}
                  font-size={String(18 * k())}
                  font-family={FONT}
                  fill={axis.ink}
                >
                  <Pieces label={tick.label} />
                </text>
              )}
            </For>
            <Show when={axis.offset}>
              <text
                x={axis.side === "left" ? f().box.x : f().box.x + f().box.w}
                y={f().box.y - 6 * k()}
                text-anchor={axis.side === "left" ? "start" : "end"}
                font-size={String(16 * k())}
                font-family={FONT}
                fill={axis.ink}
              >
                {axis.offset}
              </text>
            </Show>
            <Show when={axis.title}>
              {(title) => (
                <g
                  transform={`translate(${axis.titleX} ${f().box.y + f().box.h / 2}) rotate(${axis.side === "left" ? -90 : 90})`}
                >
                  <g
                    transform={`translate(${-(title().length * 20 * k() * 0.58 + (axis.glyph ? 20 * k() : 0)) / 2} 0)`}
                  >
                    <Show when={axis.glyph}>
                      {(glyph) => (
                        <MarkerShape
                          marker={glyph().marker}
                          x={0}
                          y={-7 * k()}
                          color={glyph().color}
                          k={k()}
                        />
                      )}
                    </Show>
                    <text
                      x={axis.glyph ? 18 * k() : 0}
                      text-anchor="start"
                      font-size={String(20 * k())}
                      font-family={FONT}
                      fill={axis.ink}
                    >
                      {title()}
                    </text>
                  </g>
                </g>
              )}
            </Show>
          </>
        )}
      </For>
      <Show when={f().xOffset}>
        <text
          x={f().box.x + f().box.w}
          y={f().box.y + f().box.h + 44 * k()}
          text-anchor="end"
          font-size={String(16 * k())}
          {...text}
        >
          {f().xOffset}
        </text>
      </Show>
      <Show when={f().title}>
        {(title) => (
          <text
            x={f().box.x + f().box.w / 2}
            y={f().box.y - 8 * k()}
            text-anchor="middle"
            font-size={String(22 * k())}
            {...text}
          >
            {title()}
          </text>
        )}
      </Show>
      <Show when={f().xlabel}>
        {(label) => (
          <text
            x={f().box.x + f().box.w / 2}
            y={f().xlabelY}
            text-anchor="middle"
            font-size={String(20 * k())}
            {...text}
          >
            {label()}
          </text>
        )}
      </Show>
      <g clip-path={`url(#${props.id})`}>
        <For each={f().bars}>
          {(bar) => (
            <rect
              x={bar.x}
              y={bar.y}
              width={bar.w}
              height={bar.h}
              fill={paint(bar.fill)}
              stroke="var(--py-blekk)"
              stroke-width={2 * k()}
            />
          )}
        </For>
        <For each={f().wedges}>
          {(wedge) => (
            <path
              d={wedge.d}
              fill={paint(wedge.fill)}
              stroke="var(--py-bakgrunn)"
              stroke-width={3 * k()}
              stroke-linejoin="round"
            />
          )}
        </For>
        <For each={f().series}>
          {(s) => (
            <>
              <For each={s.paths}>
                {(d) => (
                  <path
                    d={d}
                    fill="none"
                    stroke={s.color}
                    stroke-width={4 * k()}
                    stroke-linejoin="round"
                    stroke-dasharray={dash(s)}
                  />
                )}
              </For>
              <For each={s.marks}>
                {([x, y]) => <MarkerShape marker={s.marker} x={x} y={y} color={s.color} k={k()} />}
              </For>
              <Show when={s.scatter}>
                {(sc) => (
                  <For each={sc().ds}>
                    {(d) => (
                      <path
                        d={d}
                        fill={sc().filled ? s.color : "none"}
                        fill-opacity={sc().alpha < 1 ? sc().alpha : undefined}
                        stroke={
                          !sc().filled
                            ? s.color
                            : sc().edgeWidth === 0
                              ? "none"
                              : sc().edge
                                ? "var(--py-bakgrunn)"
                                : s.color
                        }
                        stroke-width={sc().filled ? sc().edgeWidth : 2.5 * k()}
                        stroke-opacity={sc().alpha < 1 ? sc().alpha : undefined}
                        stroke-linejoin="round"
                      />
                    )}
                  </For>
                )}
              </Show>
            </>
          )}
        </For>
      </g>
      <For each={f().texts}>
        {(item) => (
          <text
            x={item.x}
            y={item.y}
            dy={item.dy}
            text-anchor={item.anchor}
            font-size={String(18 * k())}
            font-weight="700"
            {...text}
          >
            {item.text}
          </text>
        )}
      </For>
      <path
        d={(
          [
            ["left", `M${f().box.x} ${f().box.y}v${f().box.h}`],
            ["right", `M${f().box.x + f().box.w} ${f().box.y}v${f().box.h}`],
            ["top", `M${f().box.x} ${f().box.y}h${f().box.w}`],
            ["bottom", `M${f().box.x} ${f().box.y + f().box.h}h${f().box.w}`],
          ] as const
        )
          .filter(([side]) => f().spines[side])
          .map(([, d]) => d)
          .join("")}
        data-frame=""
        fill="none"
        stroke="var(--py-blekk)"
        stroke-width={1.1 * k()}
      />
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
                  {row.glyph.kind === "series" ? (
                    <LegendSeries
                      series={row.glyph.series}
                      x={legend().x}
                      y={row.y}
                      k={k()}
                      dash={dash(row.glyph.series, 0.7)}
                    />
                  ) : (
                    <rect
                      x={legend().x + 8 * k()}
                      y={row.y - 8 * k()}
                      width={32 * k()}
                      height={16 * k()}
                      fill={paint(row.glyph.fill)}
                      stroke="var(--py-blekk)"
                      stroke-width={2 * k()}
                    />
                  )}
                  <text
                    x={legend().x + 52 * k()}
                    y={row.y + 6 * k()}
                    font-size={String(16 * k())}
                    {...text}
                  >
                    {row.name}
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

/** Tegnet foran navnet i forklaringen: strek og merke for en kurve, bare formen for et punktsett. */
function LegendSeries(props: {
  series: ReadableSeries;
  x: number;
  y: number;
  k: number;
  dash: string | undefined;
}) {
  const s = () => props.series;
  return (
    <Show
      when={s().scatter}
      fallback={
        <>
          <path
            d={`M${props.x + 6 * props.k} ${props.y}h${36 * props.k}`}
            stroke={s().color}
            stroke-width={4 * props.k}
            stroke-dasharray={props.dash}
          />
          <MarkerShape
            marker={s().marker}
            x={props.x + 24 * props.k}
            y={props.y}
            color={s().color}
            k={props.k}
          />
        </>
      }
    >
      {(sc) => (
        <path
          transform={`translate(${props.x + 24 * props.k} ${props.y})`}
          d={sc().glyph}
          fill={sc().filled ? s().color : "none"}
          stroke={sc().filled ? "var(--py-bakgrunn)" : s().color}
          stroke-width={(sc().filled ? 1 : 2.5) * props.k}
        />
      )}
    </Show>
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
          <button
            type="button"
            class="lenkeknapp"
            aria-expanded={ariaBool(how())}
            onClick={() => setHow(!how())}
          >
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
  const send = () => {
    const data = c().data;
    if (data) props.onSend(c().n, data);
  };
  const readable = createMemo(() =>
    settings.figures() === "readable" ? readableFigure(c().layout) : null,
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
        onSend={c().data ? send : undefined}
      />
    </figure>
  );
}
