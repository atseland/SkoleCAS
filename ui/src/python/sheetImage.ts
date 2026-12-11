// «Kopier som bilde»: resultatarket tegnet på et lerret, til lysbilder, oppgaver og innleveringer.
// Tegnes på nytt fra elementlisten (ikke et skjermbilde av DOM-en), så bildet alltid er lyst,
// skarpt og uten knapper, uansett tema og skriftstørrelse.
import { context2d } from "../canvas";
import { t } from "../i18n";
import type { Chunk } from "./consoleModel";
import { errorTitle } from "../components/PythonErrorCard";

const WIDTH = 760;
const PAD = 24;
/** Margen med merkene (▸, ▣, !, ✓), som i resultatfeltet. */
const MARK = 28;
const FONT_SIZE = 15;
const LINE = Math.round(FONT_SIZE * 1.5);
const GAP = 10;
const SCALE = 2;
/** Høyden lerretet tåler i alle nettlesere ved dobbel oppløsning. */
const MAX_HEIGHT = 8000;
const FONT = `${FONT_SIZE}px "Atkinson Hyperlegible Mono", ui-monospace, Menlo, Consolas, monospace`;
const BOLD = `700 ${FONT}`;

const COLORS = {
  paper: "#ffffff",
  ink: "#1a1d23",
  muted: "#5b6472",
  answer: "#4338ca",
  error: "#9a5a00",
  errorSoft: "#fcf0da",
  line: "#d0d5dd",
};

type Op =
  | { kind: "text"; text: string; color: string; bold?: boolean; mark?: string; markColor?: string }
  | { kind: "image"; bitmap: ImageBitmap; width: number; height: number; mark: string }
  | { kind: "box"; height: number; color: string }
  | { kind: "gap"; height: number };

/** Del en linje så den passer i bredden (skriften har fast tegnbredde). */
function wrap(text: string, columns: number): string[] {
  if (text.length <= columns) return [text];
  const out: string[] = [];
  for (let i = 0; i < text.length; i += columns) out.push(text.slice(i, i + columns));
  return out;
}

export async function sheetImage(chunks: Chunk[], seconds: (s: number) => string): Promise<Blob> {
  await document.fonts.load(FONT).catch(() => undefined);
  await document.fonts.load(BOLD).catch(() => undefined);
  const measure = context2d(document.createElement("canvas"));
  measure.font = FONT;
  const columns = Math.max(
    20,
    Math.floor((WIDTH - 2 * PAD - MARK) / measure.measureText("M").width),
  );
  const textWidth = WIDTH - 2 * PAD - MARK;

  const ops: Op[] = [];
  const lines = (
    text: string,
    color: string,
    mark?: string,
    markColor?: string,
    bold?: boolean,
  ) => {
    const rows = text
      .replace(/\n$/, "")
      .split("\n")
      .flatMap((l) => wrap(l, columns));
    rows.forEach((row, i) =>
      ops.push({
        kind: "text",
        text: row,
        color,
        bold,
        mark: i === 0 ? mark : undefined,
        markColor,
      }),
    );
  };

  for (const chunk of chunks) {
    switch (chunk.kind) {
      case "stdout":
        lines(chunk.text, COLORS.ink);
        break;
      case "stderr":
        lines(chunk.text, COLORS.error);
        break;
      case "answer":
        lines(chunk.text, COLORS.answer, "▸", COLORS.answer);
        break;
      case "figure": {
        const bitmap = await createImageBitmap(chunk.png);
        const width = Math.min(chunk.width, textWidth);
        ops.push({ kind: "gap", height: GAP / 2 });
        ops.push({
          kind: "image",
          bitmap,
          width,
          height: (chunk.height * width) / chunk.width,
          mark: "▣",
        });
        lines(t("python.figure", { n: chunk.n }), COLORS.muted);
        ops.push({ kind: "gap", height: GAP / 2 });
        break;
      }
      case "turtle": {
        const bitmap = await createImageBitmap(await chunk.scene.png());
        const width = Math.min(bitmap.width / 2, textWidth);
        ops.push({ kind: "gap", height: GAP / 2 });
        ops.push({
          kind: "image",
          bitmap,
          width,
          height: (bitmap.height * width) / bitmap.width,
          mark: "▣",
        });
        lines(t("python.figure", { n: chunk.n }), COLORS.muted);
        ops.push({ kind: "gap", height: GAP / 2 });
        break;
      }
      case "error": {
        const start = ops.length;
        ops.push({ kind: "gap", height: GAP / 2 });
        lines(errorTitle(chunk.error), COLORS.error, "!", COLORS.error, true);
        if (chunk.error.line && chunk.source !== null)
          lines(
            `${chunk.error.file ? t("python.err.lineIn", { line: chunk.error.line, file: chunk.error.file }) : t("python.err.line", { line: chunk.error.line })} ${chunk.source.trim()}`,
            COLORS.ink,
          );
        lines(chunk.error.message, COLORS.muted);
        ops.push({ kind: "gap", height: GAP / 2 });
        const height = ops.slice(start).reduce((sum, op) => sum + opHeight(op), 0);
        ops.splice(start, 0, { kind: "box", height, color: COLORS.errorSoft });
        break;
      }
      case "end":
        ops.push({ kind: "gap", height: GAP / 2 });
        lines(
          chunk.status === "done"
            ? t("python.end.done", { seconds: seconds(chunk.seconds) })
            : chunk.line
              ? t("python.end.stoppedAt", { line: chunk.line })
              : t("python.end.stopped"),
          COLORS.muted,
          chunk.status === "done" ? "✓" : "■",
          COLORS.muted,
        );
        break;
      case "file":
        lines(
          chunk.changed
            ? t("python.files.changed", { name: chunk.name })
            : t("python.files.created", { name: chunk.name }),
          COLORS.muted,
          "▤",
          COLORS.muted,
        );
        break;
      case "truncated":
        lines(t("python.truncated"), COLORS.muted);
        break;
    }
  }

  // Er arket for høyt, beholdes slutten, der resultatet står.
  let total = ops.reduce((sum, op) => sum + opHeight(op), 0);
  let cut = false;
  while (total > MAX_HEIGHT - 2 * PAD - LINE && ops.length > 1) {
    const first = ops.shift();
    if (!first) break;
    if (first.kind === "image") first.bitmap.close();
    total -= opHeight(first);
    cut = true;
  }
  if (cut) {
    ops.unshift({ kind: "text", text: t("python.truncated"), color: COLORS.muted });
    total += LINE;
  }

  const canvas = document.createElement("canvas");
  const height = Math.max(total, LINE) + 2 * PAD;
  canvas.width = WIDTH * SCALE;
  canvas.height = Math.ceil(height * SCALE);
  const g = context2d(canvas);
  g.scale(SCALE, SCALE);
  g.fillStyle = COLORS.paper;
  g.fillRect(0, 0, WIDTH, height);
  g.textBaseline = "middle";

  let y = PAD;
  for (const op of ops) {
    if (op.kind === "box") {
      g.fillStyle = op.color;
      g.fillRect(PAD - 8, y, WIDTH - 2 * PAD + 16, op.height);
      continue; // Boksen ligger under elementene som følger, og tar ikke egen plass.
    }
    if (op.kind === "text") {
      if (op.mark) {
        g.font = BOLD;
        g.fillStyle = op.markColor ?? COLORS.muted;
        g.fillText(op.mark, PAD, y + LINE / 2);
      }
      g.font = op.bold ? BOLD : FONT;
      g.fillStyle = op.color;
      g.fillText(op.text, PAD + MARK, y + LINE / 2);
    } else if (op.kind === "image") {
      g.font = BOLD;
      g.fillStyle = COLORS.muted;
      g.fillText(op.mark, PAD, y + LINE / 2);
      g.drawImage(op.bitmap, PAD + MARK, y, op.width, op.height);
      g.strokeStyle = COLORS.line;
      g.lineWidth = 1;
      g.strokeRect(PAD + MARK - 0.5, y - 0.5, op.width + 1, op.height + 1);
      op.bitmap.close();
    }
    y += opHeight(op);
  }
  return new Promise((done, fail) =>
    canvas.toBlob((b) => (b ? done(b) : fail(new Error("toBlob"))), "image/png"),
  );
}

function opHeight(op: Op): number {
  switch (op.kind) {
    case "text":
      return LINE;
    case "image":
      return op.height + 4;
    case "gap":
      return op.height;
    case "box":
      return 0;
  }
}
