// WebGL-tegning av scenen motoren leverer, og treffsøk i den. All matematikk om innholdet ligger i
// Rust; her gjøres nett og polylinjer om til three.js-objekter.
import {
  BufferAttribute,
  BufferGeometry,
  Color,
  DirectionalLight,
  DoubleSide,
  HemisphereLight,
  LineBasicMaterial,
  LineSegments,
  Material,
  Mesh,
  MeshBasicMaterial,
  MeshLambertMaterial,
  PerspectiveCamera,
  Plane,
  Raycaster,
  Scene,
  SphereGeometry,
  Vector2,
  Vector3,
  WebGLRenderer,
} from "three";
import { Line2 } from "three/examples/jsm/lines/Line2.js";
import { LineGeometry } from "three/examples/jsm/lines/LineGeometry.js";
import { LineMaterial } from "three/examples/jsm/lines/LineMaterial.js";
import { floats, integers, type Item3, type Scene as Content, type Vec3 } from "../spaceApi";
import { distance, FOV, outward, type Orbit } from "./camera";

/** Hvor nær pekeren må være, i piksler. */
const POINT_RADIUS = 14;
const LINE_RADIUS = 8;
/** Største dekning for flater og legemer. */
const FILL_OPACITY = 0.22;

export type PointItem = Extract<Item3, { type: "point" }>;
export type LabelItem = Extract<Item3, { type: "label" }>;

export interface Hit {
  type: "point" | "line" | "mesh";
  object: number;
  point?: PointItem;
}

export interface Projected {
  x: number;
  y: number;
  /** Foran kameraet. */
  visible: boolean;
}

interface Dot {
  item: PointItem;
  mesh: Mesh;
  material: MeshBasicMaterial;
}

interface Stroke {
  object: number;
  points: Float32Array;
  line: Line2;
  material: LineMaterial;
  width: number;
}

interface Surface {
  object: number;
  mesh: Mesh<BufferGeometry, MeshLambertMaterial>;
  edges?: LineSegments<BufferGeometry, LineBasicMaterial>;
}

export class SpaceRenderer {
  private readonly renderer: WebGLRenderer;
  private readonly scene = new Scene();
  private readonly camera = new PerspectiveCamera(FOV, 1, 0.1, 1000);
  private readonly dot = new SphereGeometry(1, 16, 12);
  private readonly raycaster = new Raycaster();
  private size = { width: 1, height: 1 };
  /** Sidekanten i boksen, i verdensenheter. */
  private span = 10;
  private disposables: (BufferGeometry | Material)[] = [];
  private dots: Dot[] = [];
  private strokes: Stroke[] = [];
  private surfaces: Surface[] = [];
  private clip: Plane[] = [];
  private highlighted = new Set<number>();
  private focus = new Color();
  labels: LabelItem[] = [];
  points: PointItem[] = [];

  constructor(readonly canvas: HTMLCanvasElement) {
    this.renderer = new WebGLRenderer({ canvas, antialias: true, alpha: true });
    this.renderer.localClippingEnabled = true;
    this.camera.up.set(0, 0, 1);
    // Lyset følger kameraet, så flatene har form fra alle kanter.
    const lamp = new DirectionalLight(0xffffff, 1.5);
    lamp.position.set(0.5, 0.8, 1);
    lamp.target.position.set(0, 0, -1);
    this.camera.add(lamp, lamp.target);
    const sky = new HemisphereLight(0xffffff, 0x8a8f99, 1.7);
    sky.position.set(0, 0, 1);
    this.scene.add(sky, this.camera);
  }

  private keep<T extends BufferGeometry | Material>(value: T): T {
    this.disposables.push(value);
    return value;
  }

  private clear() {
    for (const object of [...this.scene.children]) {
      if (object !== this.camera && !(object instanceof HemisphereLight)) this.scene.remove(object);
    }
    for (const value of this.disposables) value.dispose();
    this.disposables = [];
    this.dots = [];
    this.strokes = [];
    this.surfaces = [];
    this.labels = [];
    this.points = [];
  }

  /** Bytt ut innholdet. `color` oversetter fargenavn fra motoren til gjeldende tema. */
  setContent(content: Content, color: (name: string) => string) {
    this.clear();
    const { min, max } = content.view;
    this.span = max[0] - min[0];
    const slack = this.span * 1e-4;
    this.clip = [0, 1, 2].flatMap((axis) => {
      const normal = new Vector3().setComponent(axis, 1);
      return [
        new Plane(normal.clone(), slack - min[axis]),
        new Plane(normal.clone().negate(), max[axis] + slack),
      ];
    });
    this.focus = new Color(color("--focus"));
    const grid: number[] = [];
    for (const item of content.items) {
      if (item.type === "label") this.labels.push(item);
      else if (item.type === "point") this.addPoint(item, color);
      else if (item.type === "mesh") this.addMesh(item, color);
      else {
        const points = floats(item.points);
        // Rutenettet og rammen er mange korte streker og tegnes samlet.
        if (item.object === null && item.style.color === "--grid") {
          for (let i = 3; i < points.length; i += 3) grid.push(...points.subarray(i - 3, i + 3));
        } else this.addLine(item, points, color);
      }
    }
    if (grid.length) {
      const geometry = this.keep(new BufferGeometry());
      geometry.setAttribute("position", new BufferAttribute(new Float32Array(grid), 3));
      const material = this.keep(new LineBasicMaterial({ color: color("--grid") }));
      this.scene.add(new LineSegments(geometry, material));
    }
    this.applyHighlight();
  }

  private addMesh(item: Extract<Item3, { type: "mesh" }>, color: (name: string) => string) {
    const position = new BufferAttribute(floats(item.positions), 3);
    const geometry = this.keep(new BufferGeometry());
    geometry.setAttribute("position", position);
    geometry.setAttribute("normal", new BufferAttribute(floats(item.normals), 3));
    geometry.setIndex(new BufferAttribute(integers(item.indices), 1));
    const tint = new Color(color(item.style.color));
    // Flater og legemer tegnes gjennomsiktige (høyst 22 %), så kantene og det bak dem synes.
    const opacity = Math.min(item.style.opacity, FILL_OPACITY);
    const material = this.keep(
      new MeshLambertMaterial({
        color: tint,
        side: DoubleSide,
        transparent: opacity < 1,
        opacity,
        depthWrite: false,
        // Kantene skal ligge oppå flaten de hører til.
        polygonOffset: true,
        polygonOffsetFactor: 1,
        polygonOffsetUnits: 1,
        clippingPlanes: this.clip,
      }),
    );
    const mesh = new Mesh(geometry, material);
    const surface: Surface = { object: item.object ?? -1, mesh };
    this.scene.add(mesh);
    const edges = integers(item.edges);
    if (edges.length) {
      const wire = this.keep(new BufferGeometry());
      wire.setAttribute("position", position);
      wire.setIndex(new BufferAttribute(edges, 1));
      const ink = this.keep(
        new LineBasicMaterial({
          color: tint,
          transparent: true,
          // Tette nett (kuler, flater) får svakere streker enn kantene i en figur.
          opacity: edges.length > 200 ? 0.35 : 0.9,
          clippingPlanes: this.clip,
        }),
      );
      surface.edges = new LineSegments(wire, ink);
      this.scene.add(surface.edges);
    }
    this.surfaces.push(surface);
  }

  private addLine(
    item: Extract<Item3, { type: "polyline" }>,
    points: Float32Array,
    color: (name: string) => string,
  ) {
    if (points.length < 6) return;
    const geometry = this.keep(new LineGeometry());
    geometry.setPositions(points);
    const width = Math.max(1, item.style.width);
    const material = this.keep(
      new LineMaterial({
        color: new Color(color(item.style.color)).getHex(),
        linewidth: width,
        transparent: item.style.opacity < 1,
        opacity: item.style.opacity,
        clippingPlanes: item.object === null ? null : this.clip,
      }),
    );
    material.resolution.set(this.size.width, this.size.height);
    const line = new Line2(geometry, material);
    if (item.style.dashed) {
      material.dashed = true;
      material.dashSize = this.span / 70;
      material.gapSize = this.span / 110;
      line.computeLineDistances();
    }
    this.scene.add(line);
    this.strokes.push({ object: item.object ?? -1, points, line, material, width });
  }

  private addPoint(item: PointItem, color: (name: string) => string) {
    const material = this.keep(
      new MeshBasicMaterial({
        color: color(item.style.color),
        transparent: item.style.opacity < 1,
        opacity: item.style.opacity,
      }),
    );
    const mesh = new Mesh(this.dot, material);
    mesh.position.set(...item.pos);
    this.scene.add(mesh);
    this.dots.push({ item, mesh, material });
    this.points.push(item);
  }

  highlight(objects: Set<number>) {
    this.highlighted = objects;
    this.applyHighlight();
  }

  private applyHighlight() {
    const on = (object: number | null) => object !== null && this.highlighted.has(object);
    for (const s of this.surfaces) {
      s.mesh.material.emissive.set(on(s.object) ? this.focus : 0x000000);
      s.mesh.material.emissiveIntensity = 0.45;
    }
    for (const s of this.strokes) s.material.linewidth = on(s.object) ? s.width + 3 : s.width;
    for (const d of this.dots) d.material.userData.large = on(d.item.object);
  }

  resize(width: number, height: number, ratio: number) {
    this.size = { width: Math.max(1, width), height: Math.max(1, height) };
    this.renderer.setPixelRatio(ratio);
    this.renderer.setSize(this.size.width, this.size.height, false);
    for (const s of this.strokes) s.material.resolution.set(this.size.width, this.size.height);
  }

  private place(orbit: Orbit) {
    const aspect = this.size.width / this.size.height;
    const far = distance(orbit, aspect);
    const center = new Vector3(...orbit.center);
    this.camera.aspect = aspect;
    this.camera.near = far / 100;
    this.camera.far = far * 10;
    this.camera.position.set(...outward(orbit)).multiplyScalar(far).add(center);
    this.camera.lookAt(center);
    this.camera.updateProjectionMatrix();
    this.camera.updateMatrixWorld(true);
  }

  /** Verdensenheter per skjermpiksel i dybden til `at`. */
  unitsPerPx(at: Vec3): number {
    const view = this.camera.getWorldDirection(new Vector3());
    const depth = new Vector3(...at).sub(this.camera.position).dot(view);
    return (Math.max(depth, this.camera.near) * 2 * Math.tan((FOV * Math.PI) / 360)) / this.size.height;
  }

  render(orbit: Orbit) {
    this.place(orbit);
    for (const { item, mesh, material } of this.dots) {
      const pixels = (item.style.pointSize / 2) * (material.userData.large ? 1.6 : 1);
      mesh.scale.setScalar(pixels * this.unitsPerPx(item.pos));
    }
    this.renderer.render(this.scene, this.camera);
  }

  project(at: Vec3): Projected {
    const p = new Vector3(...at).project(this.camera);
    return {
      x: ((p.x + 1) / 2) * this.size.width,
      y: ((1 - p.y) / 2) * this.size.height,
      visible: p.z > -1 && p.z < 1,
    };
  }

  private cast(x: number, y: number) {
    const ndc = new Vector2((x / this.size.width) * 2 - 1, 1 - (y / this.size.height) * 2);
    this.raycaster.setFromCamera(ndc, this.camera);
    return this.raycaster.ray;
  }

  /** Der pekerstrålen møter planet gjennom `through` med normalen `normal`. */
  meet(x: number, y: number, through: Vec3, normal: Vec3): Vec3 | undefined {
    const ray = this.cast(x, y);
    const n = new Vector3(...normal).normalize();
    // Nesten langs planet gir treffet ingen mening.
    if (Math.abs(ray.direction.dot(n)) < 0.08) return undefined;
    const plane = new Plane().setFromNormalAndCoplanarPoint(n, new Vector3(...through));
    const hit = ray.intersectPlane(plane, new Vector3());
    return hit ? [hit.x, hit.y, hit.z] : undefined;
  }

  /** Det som ligger under pekeren: punkter går foran streker, og streker foran flater. */
  pick(x: number, y: number): Hit | undefined {
    // Det nærmeste treffet av ett slag.
    const best: { hit?: Hit; at: number } = { at: Infinity };
    const offer = (hit: Hit, at: number) => {
      if (at < best.at) Object.assign(best, { hit, at });
    };
    for (const { item } of this.dots) {
      if (item.object === null) continue;
      const p = this.project(item.pos);
      const away = Math.hypot(p.x - x, p.y - y);
      if (p.visible && away <= POINT_RADIUS) offer({ type: "point", object: item.object, point: item }, away);
    }
    if (best.hit) return best.hit;
    for (const stroke of this.strokes) {
      if (stroke.object < 0) continue;
      let previous: Projected | undefined;
      for (let i = 0; i < stroke.points.length; i += 3) {
        const next = this.project([stroke.points[i], stroke.points[i + 1], stroke.points[i + 2]]);
        if (previous?.visible && next.visible) {
          const away = toSegment(x, y, previous, next);
          if (away <= LINE_RADIUS) offer({ type: "line", object: stroke.object }, away);
        }
        previous = next;
      }
    }
    if (best.hit) return best.hit;
    this.cast(x, y);
    const meshes = this.surfaces.filter((s) => s.object >= 0).map((s) => s.mesh);
    const first = this.raycaster
      .intersectObjects(meshes, false)
      .find((h) => this.clip.every((plane) => plane.distanceToPoint(h.point) >= 0));
    const found = first && this.surfaces.find((s) => s.mesh === first.object);
    return found ? { type: "mesh", object: found.object } : undefined;
  }

  dispose() {
    this.clear();
    this.dot.dispose();
    this.renderer.dispose();
    this.renderer.forceContextLoss();
  }
}

function toSegment(x: number, y: number, a: Projected, b: Projected) {
  const [dx, dy] = [b.x - a.x, b.y - a.y];
  const length = dx * dx + dy * dy;
  const t = length ? Math.min(1, Math.max(0, ((x - a.x) * dx + (y - a.y) * dy) / length)) : 0;
  return Math.hypot(a.x + t * dx - x, a.y + t * dy - y);
}
