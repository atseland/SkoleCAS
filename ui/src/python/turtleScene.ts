// Turtle i resultatfeltet: kommandoene fra skolepy_turtle.py samles i en scene, og en avspiller
// animerer dem på et lerret i farten eleven har valgt med speed(). Med speed(0), tracer(0), redusert
// bevegelse eller «Vis ferdig» tegnes alt med en gang. Den ferdige tegningen kan også lages uten
// animasjon (til Kopier, Lagre og «Kopier som bilde»).
import { itemAt } from "../arrays";
import { context2d, pixelRatio } from "../canvas";

/** Kommandoene slik Python sender dem; se skolepy_turtle.py for feltene. */
type Op = [string, ...unknown[]];

/** Piksler per sekund for speed 1–10 (0 er uten animasjon). Svinging går tre ganger så fort i grader. */
const PX_PER_S = [0, 50, 80, 120, 170, 230, 300, 400, 550, 750, 1000];
/** Høyst så mange øyeblikkelige kommandoer per bilde, så grensesnittet ikke låser seg. */
const MAX_PER_FRAME = 20_000;

const SHAPES: Record<string, [number, number][]> = {
  classic: [
    [0, 0],
    [-5, -9],
    [0, -7],
    [5, -9],
  ],
  arrow: [
    [-10, 0],
    [10, 0],
    [0, 10],
  ],
  turtle: [
    [0, 16],
    [-2, 14],
    [-1, 10],
    [-4, 7],
    [-7, 9],
    [-9, 8],
    [-6, 5],
    [-7, 1],
    [-5, -3],
    [-8, -6],
    [-6, -8],
    [-4, -5],
    [0, -7],
    [4, -5],
    [6, -8],
    [8, -6],
    [5, -3],
    [7, 1],
    [6, 5],
    [9, 8],
    [7, 9],
    [4, 7],
    [1, 10],
    [2, 14],
  ],
  circle: Array.from(
    { length: 20 },
    (_, a) =>
      [10 * Math.cos((a * Math.PI) / 10), 10 * Math.sin((a * Math.PI) / 10)] as [number, number],
  ),
  square: [
    [10, -10],
    [10, 10],
    [-10, 10],
    [-10, -10],
  ],
  triangle: [
    [10, -5.77],
    [0, 11.55],
    [-10, -5.77],
  ],
};

/** Alle kommandoene fra én kjøring. Avspillerne lytter etter nye porsjoner. */
export class TurtleScene {
  readonly ops: Op[] = [];
  /** Kjøringen er over; flere kommandoer kommer ikke. */
  finished = false;
  private listeners = new Set<() => void>();

  add(json: string) {
    try {
      for (const op of JSON.parse(json) as Op[]) this.ops.push(op);
    } catch {
      return;
    }
    this.notify();
  }

  finish() {
    this.finished = true;
    this.notify();
  }

  subscribe(listener: () => void) {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  }

  private notify() {
    for (const listener of this.listeners) listener();
  }

  /** Tall til alt-teksten: streker, fylte figurer, prikker og tekster. */
  summary() {
    let lines = 0;
    let fills = 0;
    let dots = 0;
    const texts: string[] = [];
    let background = "white";
    for (const op of this.ops) {
      if (op[0] === "move" && op[6]) lines++;
      else if (op[0] === "fill") fills++;
      else if (op[0] === "dot") dots++;
      else if (op[0] === "write") texts.push(String(op[4]));
      else if (op[0] === "screen") background = String(op[3]);
      else if (op[0] === "bg") background = String(op[1]);
    }
    return { lines, fills, dots, texts, background };
  }

  /** Den ferdige tegningen som PNG, uten animasjon. */
  png(): Promise<Blob> {
    const canvas = document.createElement("canvas");
    const player = new TurtlePlayer(this, canvas, { instant: true, scale: 2 });
    while (!player.atEnd) player.step(Infinity);
    player.dispose();
    return new Promise((done, fail) =>
      canvas.toBlob((b) => (b ? done(b) : fail(new Error("toBlob"))), "image/png"),
    );
  }
}

interface Pose {
  x: number;
  y: number;
  heading: number;
  visible: boolean;
  shape: string;
  pen: string;
  fill: string;
}

/** Noe som er ferdig tegnet og kan tegnes på nytt (etter clear() på én skilpadde). */
type Mark =
  | {
      kind: "line";
      id: number;
      x1: number;
      y1: number;
      x2: number;
      y2: number;
      color: string;
      width: number;
    }
  | { kind: "fill"; id: number; points: number[]; color: string }
  | { kind: "dot"; id: number; x: number; y: number; size: number; color: string }
  | {
      kind: "text";
      id: number;
      x: number;
      y: number;
      text: string;
      align: string;
      font: string;
      color: string;
    }
  | { kind: "stamp"; id: number; pose: Pose };

export class TurtlePlayer {
  private width = 640;
  private height = 480;
  private background = "white";
  private turtles = new Map<number, Pose>();
  private marks: Mark[] = [];
  /** Hvor i `marks` fyllet til hver skilpadde begynte (begin_fill). */
  private fillStart = new Map<number, number>();
  private layer = document.createElement("canvas");
  private index = 0;
  /** Hvor langt den pågående kommandoen har kommet (0–1). */
  private progress = 0;
  private frame = 0;
  private last = 0;
  private instant: boolean;
  private scale: number;
  private unsubscribe: () => void;

  private readonly scene: TurtleScene;
  private readonly canvas: HTMLCanvasElement;

  constructor(
    scene: TurtleScene,
    canvas: HTMLCanvasElement,
    options: { instant?: boolean; scale?: number; onDone?: () => void } = {},
  ) {
    this.scene = scene;
    this.canvas = canvas;
    this.instant = options.instant ?? false;
    this.scale = options.scale ?? Math.max(1, Math.min(pixelRatio(), 2));
    this.onDone = options.onDone;
    this.resize();
    this.unsubscribe = scene.subscribe(() => this.wake());
    // Scenen kan ha fått kommandoer (og blitt ferdig) før lerretet kom på plass.
    this.wake();
  }

  private onDone?: () => void;

  /** Er hele scenen tegnet (og kjøringen ferdig)? */
  get done() {
    return this.scene.finished && this.index >= this.scene.ops.length;
  }

  /** Alle kommandoene som har kommet, er tegnet. */
  get atEnd() {
    return this.index >= this.scene.ops.length;
  }

  /** Tegn resten med en gang. */
  skip() {
    this.instant = true;
    this.wake();
  }

  dispose() {
    cancelAnimationFrame(this.frame);
    this.unsubscribe();
  }

  private wake() {
    if (this.frame) return;
    this.last = performance.now();
    this.frame = requestAnimationFrame(this.tick);
  }

  private tick = (now: number) => {
    this.frame = 0;
    const seconds = Math.min((now - this.last) / 1000, 0.1);
    this.last = now;
    this.step(this.instant ? Infinity : seconds);
    if (this.index < this.scene.ops.length) this.frame = requestAnimationFrame(this.tick);
    else if (this.done) this.onDone?.();
  };

  /** Spill av så mye som rekker på `seconds` sekunder, og tegn lerretet. */
  step(seconds: number) {
    let budget = seconds;
    let count = 0;
    while (this.index < this.scene.ops.length && count < MAX_PER_FRAME) {
      const op = this.scene.ops[this.index];
      const duration = this.instant ? 0 : this.duration(op);
      if (duration === 0) {
        this.apply(op);
        this.index++;
        this.progress = 0;
        count++;
        continue;
      }
      const remaining = duration * (1 - this.progress);
      if (budget >= remaining) {
        budget -= remaining;
        this.apply(op);
        this.index++;
        this.progress = 0;
      } else {
        this.progress += budget / duration;
        break;
      }
    }
    this.draw();
  }

  private duration(op: Op): number {
    const speed = Number(op[op.length - 1]);
    if (op[0] === "move") {
      if (!speed) return 0;
      const [, , x1, y1, x2, y2] = op as number[] & Op;
      return Math.hypot(Number(x2) - Number(x1), Number(y2) - Number(y1)) / PX_PER_S[speed];
    }
    if (op[0] === "turn") {
      if (!speed) return 0;
      return Math.abs(Number(op[3]) - Number(op[2])) / (PX_PER_S[speed] * 3);
    }
    return 0;
  }

  private pose(id: number): Pose {
    let pose = this.turtles.get(id);
    if (!pose) {
      pose = {
        x: 0,
        y: 0,
        heading: 0,
        visible: true,
        shape: "classic",
        pen: "black",
        fill: "black",
      };
      this.turtles.set(id, pose);
    }
    return pose;
  }

  /** Utfør en kommando helt. */
  private apply(op: Op) {
    const id = Number(op[1]);
    switch (op[0]) {
      case "screen":
        this.width = Number(op[1]);
        this.height = Number(op[2]);
        this.background = String(op[3]);
        this.resize();
        break;
      case "size":
        this.width = Number(op[1]);
        this.height = Number(op[2]);
        this.resize();
        break;
      case "bg":
        this.background = String(op[1]);
        break;
      case "new": {
        const pose = this.pose(id);
        pose.shape = String(op[2]);
        pose.visible = Boolean(op[3]);
        break;
      }
      case "move": {
        const pose = this.pose(id);
        const [x1, y1, x2, y2] = op.slice(2, 6).map(Number);
        if (op[6])
          this.add({
            kind: "line",
            id,
            x1,
            y1,
            x2,
            y2,
            color: String(op[7]),
            width: Number(op[8]),
          });
        pose.x = x2;
        pose.y = y2;
        break;
      }
      case "turn":
        this.pose(id).heading = ((Number(op[3]) % 360) + 360) % 360;
        break;
      case "pose": {
        const pose = this.pose(id);
        pose.x = Number(op[2]);
        pose.y = Number(op[3]);
        pose.heading = Number(op[4]);
        break;
      }
      case "colors": {
        const pose = this.pose(id);
        pose.pen = String(op[2]);
        pose.fill = String(op[3]);
        break;
      }
      case "show":
        this.pose(id).visible = Boolean(op[2]);
        break;
      case "shape":
        this.pose(id).shape = String(op[2]);
        break;
      case "beginfill":
        this.fillStart.set(id, this.marks.length);
        break;
      case "fill": {
        const start = this.fillStart.get(id) ?? this.marks.length;
        this.fillStart.delete(id);
        const mark: Mark = {
          kind: "fill",
          id,
          points: (op[2] as number[]).map(Number),
          color: String(op[3]),
        };
        // Fyllet legges under strekene som ble tegnet etter begin_fill: tegn det, og så strekene på nytt.
        this.marks.splice(start, 0, mark);
        const g = this.context(this.layer);
        this.paint(g, mark);
        for (const later of this.marks.slice(start + 1)) this.paint(g, later);
        break;
      }
      case "dot":
        this.add({
          kind: "dot",
          id,
          x: Number(op[2]),
          y: Number(op[3]),
          size: Number(op[4]),
          color: String(op[5]),
        });
        break;
      case "write":
        this.add({
          kind: "text",
          id,
          x: Number(op[2]),
          y: Number(op[3]),
          text: String(op[4]),
          align: String(op[5]),
          font: String(op[6]),
          color: String(op[7]),
        });
        break;
      case "stamp": {
        const pose = {
          ...this.pose(id),
          x: Number(op[2]),
          y: Number(op[3]),
          heading: Number(op[4]),
        };
        pose.shape = String(op[5]);
        pose.fill = String(op[6]);
        pose.pen = String(op[7]);
        this.add({ kind: "stamp", id, pose });
        break;
      }
      case "clear":
        this.marks = this.marks.filter((m) => m.id !== id);
        this.repaint();
        break;
      case "reset":
        this.marks = [];
        this.turtles.clear();
        this.repaint();
        break;
    }
  }

  private add(mark: Mark) {
    this.marks.push(mark);
    this.paint(this.context(this.layer), mark);
  }

  private resize() {
    for (const canvas of [this.canvas, this.layer]) {
      canvas.width = Math.round(this.width * this.scale);
      canvas.height = Math.round(this.height * this.scale);
    }
    this.canvas.style.aspectRatio = `${this.width} / ${this.height}`;
    this.canvas.style.maxWidth = `${this.width}px`;
    this.repaint();
  }

  private repaint() {
    const g = this.context(this.layer);
    g.clearRect(0, 0, this.width, this.height);
    for (const mark of this.marks) this.paint(g, mark);
  }

  /** Tegneflate med verdenskoordinater: origo midt på, y oppover er håndtert i sx/sy. */
  private context(canvas: HTMLCanvasElement) {
    const g = context2d(canvas);
    g.setTransform(this.scale, 0, 0, this.scale, 0, 0);
    g.lineCap = "round";
    g.lineJoin = "round";
    return g;
  }

  private sx = (x: number) => this.width / 2 + x;
  private sy = (y: number) => this.height / 2 - y;

  private paint(g: CanvasRenderingContext2D, mark: Mark) {
    switch (mark.kind) {
      case "line":
        if (mark.width <= 0) return;
        g.strokeStyle = mark.color;
        g.lineWidth = mark.width;
        g.beginPath();
        g.moveTo(this.sx(mark.x1), this.sy(mark.y1));
        g.lineTo(this.sx(mark.x2), this.sy(mark.y2));
        g.stroke();
        break;
      case "fill":
        g.fillStyle = mark.color;
        g.beginPath();
        for (let i = 0; i < mark.points.length; i += 2)
          g.lineTo(this.sx(mark.points[i]), this.sy(mark.points[i + 1]));
        g.closePath();
        g.fill("evenodd");
        break;
      case "dot":
        g.fillStyle = mark.color;
        g.beginPath();
        g.arc(this.sx(mark.x), this.sy(mark.y), mark.size / 2, 0, Math.PI * 2);
        g.fill();
        break;
      case "text":
        g.fillStyle = mark.color;
        g.font = mark.font;
        g.textAlign =
          mark.align === "center" ? "center" : mark.align === "right" ? "right" : "left";
        g.textBaseline = "alphabetic";
        g.fillText(mark.text, this.sx(mark.x), this.sy(mark.y));
        break;
      case "stamp":
        this.shape(g, mark.pose);
        break;
    }
  }

  private shape(g: CanvasRenderingContext2D, pose: Pose) {
    const points = SHAPES[pose.shape] ?? SHAPES.classic;
    const a = ((pose.heading - 90) * Math.PI) / 180;
    const cos = Math.cos(a);
    const sin = Math.sin(a);
    g.beginPath();
    for (const [px, py] of points)
      g.lineTo(this.sx(pose.x + px * cos - py * sin), this.sy(pose.y + px * sin + py * cos));
    g.closePath();
    g.fillStyle = pose.fill;
    g.fill();
    g.strokeStyle = pose.pen;
    g.lineWidth = 1;
    g.stroke();
  }

  /** Bakgrunn, det som er tegnet, den pågående streken og skilpaddene. */
  private draw() {
    const g = this.context(this.canvas);
    g.fillStyle = this.background;
    g.fillRect(0, 0, this.width, this.height);
    g.save();
    g.setTransform(1, 0, 0, 1, 0, 0);
    g.drawImage(this.layer, 0, 0);
    g.restore();
    const moving = new Map<number, Pose>();
    const op = itemAt(this.scene.ops, this.index);
    if (op && this.progress > 0) {
      const id = Number(op[1]);
      const pose = { ...this.pose(id) };
      if (op[0] === "move") {
        const [x1, y1, x2, y2] = op.slice(2, 6).map(Number);
        pose.x = x1 + (x2 - x1) * this.progress;
        pose.y = y1 + (y2 - y1) * this.progress;
        if (op[6])
          this.paint(g, {
            kind: "line",
            id,
            x1,
            y1,
            x2: pose.x,
            y2: pose.y,
            color: String(op[7]),
            width: Number(op[8]),
          });
      } else if (op[0] === "turn") {
        pose.heading = Number(op[2]) + (Number(op[3]) - Number(op[2])) * this.progress;
      }
      moving.set(id, pose);
    }
    for (const [id, pose] of this.turtles) {
      const shown = moving.get(id) ?? pose;
      if (shown.visible) this.shape(g, shown);
    }
  }
}
