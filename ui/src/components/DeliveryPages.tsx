// Sidene i PDF-en (docs/besvarelse.md, fase 4): én komponent og ett utskriftsark gir både
// forhåndsvisningen og PDF-en. Sidene er faste A4-bokser med topptekst på hver (K11), og innholdet
// deles i sider her, ikke av webviewen: WebKit har ikke sidemarg-bokser (@page-topptekst), og en
// fast topptekst eller en gjentatt tabellhode er ikke til å stole på i både WebKit og WebView2.
// Da blir forhåndsvisningen også nøyaktig de sidene som leveres.
//
// Innholdet bygges som blokker (oppgavetittel, deloppgave, rader med figur, svaravsnitt, vedlegg)
// og legges på sidene etter at skriftene er lastet. En blokk som ikke får plass, deles (rader og
// avsnitt) eller flyttes til neste side, og en overskrift følger blokken etter. En rad som er
// bredere enn plassen, krympes (aldri klippes), og det samme gjør en blokk som alene er høyere
// enn en side.
import { createEffect, createRoot, on, onCleanup, Show, type JSX } from "solid-js";
import type { DeliveryHeader, DeliveryRow, DeliveryTask, DeliveryView } from "../generated/dto";
import { t } from "../i18n";
import { rowLines } from "../lists";
import Formula from "./Formula";
import ResultLines from "./ResultLines";
import "../styles/delivery.css";

interface Block {
  node: HTMLElement;
  /** Starter på en ny side (en ny oppgave, vedlegget). */
  newPage?: boolean;
  /** En overskrift: står ikke alene nederst på en side. */
  keep?: boolean;
  /** Hvordan blokken deles når den ikke får plass. */
  split?: "rows" | "words";
}

const el = (node: JSX.Element) => node as HTMLElement;

/** «Kandidat 123 · Matematikk 1T» til venstre i toppteksten; tomme felt utelates. */
export function headerLeft(header: DeliveryHeader): string {
  const candidate = header.candidate.trim();
  return [candidate && t("delivery.candidateOnPage", { candidate }), header.subject.trim()].filter(Boolean).join(" · ");
}

function Row(props: { row: DeliveryRow }) {
  const row = () => props.row.row;
  const latex = () => row().inputDisplay ?? row().inputLatex;
  const failed = () => row().status === "error";
  return (
    <div class="d-row">
      <span class="d-nr">
        ({row().row})
        <Show when={props.row.surface === "space"}>
          <span class="tag3d">{t("answers.space")}</span>
        </Show>
      </span>
      <span class="d-math">
        <Show when={latex()} fallback={<span>{row().input}</span>}>
          <Formula latex={latex()} text={row().input} />
        </Show>
        <Show when={failed()}>
          <span class="d-out d-failed">{t("answers.rowError")}</span>
        </Show>
        <Show when={!failed() && row().result.length > 0}>
          <span class="d-out">
            <ResultLines lines={rowLines(row())} />
          </span>
        </Show>
      </span>
    </div>
  );
}

/** Radene til venstre og figuren til høyre (skissen). `figure` er en tom plass i en fortsettelse. */
function work(rows: HTMLElement[], figure: string | null | "space"): HTMLElement {
  return el(
    <div class="d-work">
      <div class="d-rows">{rows}</div>
      <Show when={figure}>
        {(svg) => (svg() === "space" ? <div class="d-figure" /> : <div class="d-figure" innerHTML={svg()} />)}
      </Show>
    </div>,
  );
}

/** Avsnittene i et svar; en tom linje gir et tomt avsnitt. */
const paragraphs = (text: string, extra = ""): Block[] =>
  text
    .replace(/\s+$/, "")
    .split("\n")
    .map((line) => ({ node: el(<p class={`d-answer ${extra}`}>{line || " "}</p>), split: "words" as const }));

function taskBlocks(task: DeliveryTask): Block[] {
  const blocks: Block[] = [{ node: el(<h2 class="d-task">{task.name}</h2>), newPage: true, keep: true }];
  for (const section of task.sections) {
    if (section.letter) blocks.push({ node: el(<h3 class="d-letter">{section.letter})</h3>), keep: true });
    if (section.rows.length || section.figure) {
      const rows = section.rows.map((row) => el(<Row row={row} />));
      blocks.push({ node: work(rows, section.figure), split: "rows" });
    }
    if (!section.letter) continue;
    if (section.missing) blocks.push({ node: el(<p class="d-answer d-missing">{t("delivery.notAnswered")}</p>) });
    else blocks.push(...paragraphs(section.answer ?? ""));
  }
  for (const orphan of task.orphans) {
    blocks.push({ node: el(<h3 class="d-orphan">{t("answers.orphan", { letter: orphan.letter })}</h3>), keep: true });
    blocks.push(...paragraphs(orphan.text));
  }
  return blocks;
}

/** CAS-loggen som vedlegg (Q8): hele loggen per oppgave, også radene som er ute (○). */
function logBlocks(view: DeliveryView): Block[] {
  const blocks: Block[] = [{ node: el(<h2 class="d-task">{t("delivery.appendix")}</h2>), newPage: true, keep: true }];
  for (const task of view.tasks) {
    blocks.push({ node: el(<h3 class="d-log-task">{task.name}</h3>), keep: true });
    for (const row of task.log) blocks.push({ node: el(<div class="d-log"><Row row={row} /></div>) });
  }
  return blocks;
}

/** Skriftene sidene bruker, lastet: før det er høydene feil. */
async function fontsLoaded() {
  const fonts = ['1em "STIX Two Math"', '1em "Atkinson Hyperlegible Next"', 'bold 1em "Atkinson Hyperlegible Next"'];
  await Promise.all(fonts.map((font) => document.fonts.load(font).catch(() => undefined)));
  await document.fonts.ready;
}

/** Krymp radene i `node` som er bredere enn plassen (de klippes aldri). */
function fitWidth(node: HTMLElement) {
  for (const row of node.querySelectorAll<HTMLElement>(".d-row")) {
    if (row.scrollWidth > row.clientWidth + 1) {
      row.style.zoom = String(Math.max(0.3, (row.clientWidth / row.scrollWidth) * 0.98));
    }
  }
}

/** Del `blocks` på sider i `host`. `page` lager en tom side og gir kroppen innholdet går i. */
function paginate(host: HTMLElement, blocks: Block[], page: () => { page: HTMLElement; body: HTMLElement }) {
  let body!: HTMLElement;
  const fresh = () => {
    const next = page();
    host.append(next.page);
    body = next.body;
  };
  const overflows = () => body.scrollHeight > body.clientHeight + 1;
  /** Står det bare overskrifter (eller ingenting) på siden? Da finnes ingen bedre side å flytte til. */
  const onlyHeadings = () => [...body.children].every((child) => (child as HTMLElement).dataset.keep);
  /** Til en ny side, med overskriftene nederst på denne. */
  const nextPage = () => {
    const carried: Element[] = [];
    while ((body.lastElementChild as HTMLElement | null)?.dataset.keep) {
      const heading = body.lastElementChild!;
      heading.remove();
      carried.unshift(heading);
    }
    fresh();
    body.append(...carried);
  };

  fresh();
  const queue = [...blocks];
  while (queue.length) {
    const block = queue.shift()!;
    if (block.keep) block.node.dataset.keep = "1";
    if (block.newPage && body.childElementCount) fresh();
    body.append(block.node);
    fitWidth(block.node);
    if (!overflows()) continue;
    // Del blokken: det som får plass, står her, og resten kommer først i køen.
    const rest =
      block.split === "rows" ? splitRows(block, overflows) : block.split === "words" ? splitWords(block, overflows) : undefined;
    if (rest) {
      queue.unshift(rest);
      continue;
    }
    block.node.remove();
    if (!onlyHeadings()) {
      nextPage();
      queue.unshift(block);
      continue;
    }
    // Høyere enn en hel side: krymp den.
    body.append(block.node);
    shrinkToFit(block.node, overflows);
  }
}

/**
 * La så mange rader som får plass stå i blokken (minst én) og gi resten som en ny blokk. Gir
 * `undefined` når ikke en eneste rad får plass; da står blokken som den var.
 */
function splitRows(block: Block, overflows: () => boolean): Block | undefined {
  const rows = block.node.querySelector(".d-rows")!;
  const moved: HTMLElement[] = [];
  while (overflows() && rows.childElementCount > 1) {
    const last = rows.lastElementChild as HTMLElement;
    last.remove();
    moved.unshift(last);
  }
  if (moved.length && !overflows()) {
    return { node: work(moved, block.node.querySelector(".d-figure") ? "space" : null), split: "rows" };
  }
  rows.append(...moved);
  return undefined;
}

/** La så mange ord som får plass stå i avsnittet og gi resten som et nytt avsnitt. */
function splitWords(block: Block, overflows: () => boolean): Block | undefined {
  const text = block.node.textContent ?? "";
  const words = text.split(" ");
  // Det største antallet ord som får plass.
  let low = 0;
  let high = words.length - 1;
  while (low < high) {
    const mid = Math.ceil((low + high) / 2);
    block.node.textContent = words.slice(0, mid).join(" ");
    if (overflows()) high = mid - 1;
    else low = mid;
  }
  if (low === 0) {
    block.node.textContent = text;
    return undefined;
  }
  block.node.textContent = words.slice(0, low).join(" ");
  return { node: el(<p class={block.node.className}>{words.slice(low).join(" ")}</p>), split: "words" };
}

/** Krymp `node` til siden ikke lenger flyter over. */
function shrinkToFit(node: HTMLElement, overflows: () => boolean) {
  let zoom = Number(node.style.zoom || 1);
  while (overflows() && zoom > 0.2) {
    zoom *= 0.9;
    node.style.zoom = String(zoom);
  }
}

export default function DeliveryPages(props: {
  view: DeliveryView;
  /** Toppteksten som vises; i forhåndsvisningen også det som ennå ikke er sendt. */
  header: () => DeliveryHeader;
  /** Kalles når sidene er delt opp. */
  onReady?: () => void;
}) {
  let host!: HTMLDivElement;
  let dispose: (() => void) | undefined;
  let laid = "";
  let run = 0;
  onCleanup(() => {
    run++;
    dispose?.();
  });

  createEffect(
    on(
      () => props.view,
      async (view) => {
        // Samme innhold (også samme topptekst og vedleggsvalg) gir de samme sidene.
        if (view.revision === laid) return props.onReady?.();
        const mine = ++run;
        await fontsLoaded();
        if (mine !== run) return;
        dispose?.();
        host.textContent = "";
        createRoot((done) => {
          dispose = done;
          const blocks = [...view.tasks.flatMap(taskBlocks), ...(view.casLogAttached ? logBlocks(view) : [])];
          let number = 0;
          paginate(host, blocks, () => {
            const n = ++number;
            let body!: HTMLDivElement;
            const page = el(
              <div class="d-page" data-page={n}>
                <div class="d-meta">
                  <span>{headerLeft(props.header())}</span>
                  <span>
                    {[props.header().date.trim(), t("delivery.page", { n })].filter(Boolean).join(" · ")}
                  </span>
                </div>
                <div class="d-body" ref={body} />
              </div>,
            );
            return { page, body };
          });
        });
        laid = view.revision;
        props.onReady?.();
      },
    ),
  );

  return <div class="d-pages" ref={host} />;
}

