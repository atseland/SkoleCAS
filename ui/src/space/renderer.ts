// WebGL-tegning av scenen motoren leverer, og treffsøk i den. All matematikk om innholdet ligger i
// Rust; her gjøres nett og polylinjer om til three.js-objekter.
import {
  BoxGeometry,
  BufferAttribute,
  BufferGeometry,
  OctahedronGeometry,
  Color,
  DirectionalLight,
  DoubleSide,
  FrontSide,
  GreaterDepth,
  LessEqualDepth,
  ShaderMaterial,
  HemisphereLight,
  LineSegments,
  Material,
  Mesh,
  MeshBasicMaterial,
  PerspectiveCamera,
  Plane,
  Raycaster,
  Scene,
  SphereGeometry,
  Vector2,
  Vector3,
  WebGLRenderer,
} from "three";
import { mergeGeometries } from "three/examples/jsm/utils/BufferGeometryUtils.js";
import type { PatternMark, PatternShape } from "../a11y";
import { Line2 } from "three/examples/jsm/lines/Line2.js";
import { LineGeometry } from "three/examples/jsm/lines/LineGeometry.js";
import { LineMaterial } from "three/examples/jsm/lines/LineMaterial.js";
import { floats, integers, type Item3, type Scene as Content, type Vec3 } from "../spaceApi";
import { distance, FOV, outward, type Orbit } from "./camera";
import { classify, levels, SOLID_OPACITY, STEPS, SURFACE_OPACITY } from "./shading";
import { LineSegments2 } from "three/examples/jsm/lines/LineSegments2.js";
import { LineSegmentsGeometry } from "three/examples/jsm/lines/LineSegmentsGeometry.js";

/** Hvor nær pekeren må være, i piksler. */
const POINT_RADIUS = 14;
const LINE_RADIUS = 8;
/** Strektykkelse og strekmønster (piksler) for kantene på legemer. */
const EDGE_WIDTH = 1.5;
const EDGE_DASH = 5;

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
  mesh: Mesh;
  tint: Color;
  /** Farger fyllet, blandet mot fokusfargen når objektet er uthevet. */
  paint: (color: Color, focus: number) => void;
  edges?: LineSegments2;
}

/** Kantene på et legeme: heltrukket der de er synlige, stiplet bak legemet. */
interface Rim {
  center: Vec3;
  dashed: LineMaterial;
  lines: LineMaterial[];
}

// Gulvrutenettet er lyst og tones ut mot kanten.
const FLOOR_VERTEX = `
varying vec3 vWorld;
void main() {
  vWorld = position;
  gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
}`;

const FLOOR_FRAGMENT = `
uniform vec3 uColor;
uniform vec2 uCenter;
uniform vec2 uHalf;
varying vec3 vWorld;
void main() {
  vec2 d = abs(vWorld.xy - uCenter) / uHalf;
  float fade = 1.0 - smoothstep(0.45, 1.0, max(d.x, d.y));
  gl_FragColor = vec4(uColor, 0.9 * fade);
#include <colorspace_fragment>
}`;

const SPHERE_VERTEX = `
#include <clipping_planes_pars_vertex>
varying vec3 vNormal;
void main() {
  vNormal = normalize(normalMatrix * normal);
  vec4 mvPosition = modelViewMatrix * vec4(position, 1.0);
  gl_Position = projectionMatrix * mvPosition;
#include <clipping_planes_vertex>
}`;

// Radialt fyll: 14 % ved lyspunktet oppe til venstre, 42 % ved randen.
const SPHERE_FRAGMENT = `
#include <clipping_planes_pars_fragment>
uniform vec3 uColor;
varying vec3 vNormal;
void main() {
#include <clipping_planes_fragment>
  vec3 n = normalize(vNormal);
  float t = clamp(length(n.xy - vec2(-0.28, 0.36)) / 1.5, 0.0, 1.0);
  gl_FragColor = vec4(uColor, mix(0.14, 0.42, t));
#include <colorspace_fragment>
}`;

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
  private readonly shapes = new Map<PatternShape, BufferGeometry>();
  private pattern: (object: number | null) => PatternMark | undefined = () => undefined;
  private dots: Dot[] = [];
  private strokes: Stroke[] = [];
  private surfaces: Surface[] = [];
  private readonly edgeScene = new Scene();
  private rims: Rim[] = [];
  private nets: LineMaterial[] = [];
  private clip: Plane[] = [];
  private highlighted = new Set<number>();
  private focus = new Color();
  labels: LabelItem[] = [];
  points: PointItem[] = [];

  readonly canvas: HTMLCanvasElement;

  constructor(canvas: HTMLCanvasElement) {
    this.canvas = canvas;
    this.renderer = new WebGLRenderer({ canvas, antialias: true, alpha: true });
    this.renderer.autoClear = false;
    this.renderer.setClearColor(0x000000, 0);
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
    this.rims = [];
    this.nets = [];
    this.edgeScene.clear();
    this.labels = [];
    this.points = [];
  }

  /** Bytt ut innholdet. `color` oversetter fargenavn fra motoren til gjeldende tema. */
  setContent(
    content: Content,
    color: (name: string) => string,
    pattern: (object: number | null) => PatternMark | undefined = () => undefined,
  ) {
    this.clear();
    this.pattern = pattern;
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
      const [lo, hi] = [content.view.min, content.view.max];
      const material = this.keep(
        new ShaderMaterial({
          vertexShader: FLOOR_VERTEX,
          fragmentShader: FLOOR_FRAGMENT,
          transparent: true,
          depthWrite: false,
          uniforms: {
            uColor: { value: new Color(color("--grid")) },
            uCenter: { value: new Vector2((lo[0] + hi[0]) / 2, (lo[1] + hi[1]) / 2) },
            uHalf: { value: new Vector2((hi[0] - lo[0]) / 2, (hi[1] - lo[1]) / 2) },
          },
        }),
      );
      this.scene.add(new LineSegments(geometry, material));
    }
    this.applyHighlight();
  }

  private addMesh(item: Extract<Item3, { type: "mesh" }>, color: (name: string) => string) {
    const positions = floats(item.positions);
    const normals = floats(item.normals);
    const indices = integers(item.indices);
    const position = new BufferAttribute(positions, 3);
    const geometry = this.keep(new BufferGeometry());
    geometry.setAttribute("position", position);
    geometry.setAttribute("normal", new BufferAttribute(normals, 3));
    const tint = new Color(color(item.style.color));
    const shape = classify(positions, indices);
    const surface: Surface = {
      object: item.object ?? -1,
      mesh: undefined as unknown as Mesh,
      tint,
      paint: () => {},
    };
    const common = {
      transparent: true,
      depthWrite: false,
      // Kantene skal ligge oppå flaten de hører til.
      polygonOffset: true,
      polygonOffsetFactor: 1,
      polygonOffsetUnits: 1,
      clippingPlanes: this.clip,
    };
    if (shape.sphere) {
      geometry.setIndex(new BufferAttribute(indices, 1));
      const material = this.keep(
        new ShaderMaterial({
          ...common,
          vertexShader: SPHERE_VERTEX,
          fragmentShader: SPHERE_FRAGMENT,
          uniforms: { uColor: { value: tint.clone() } },
          clipping: true,
          side: FrontSide,
        }),
      );
      surface.paint = (c, mix) => material.uniforms.uColor.value.copy(c).lerp(this.focus, mix);
      surface.mesh = new Mesh(geometry, material);
    } else {
      // Ett materiale per gjennomsiktighetstrinn; trekantene sorteres etter trinn.
      const steps = levels(normals, indices, shape.closed);
      const order: number[] = [];
      const groups: [number, number, number][] = [];
      for (let step = 0; step < STEPS; step++) {
        const start = order.length;
        for (let t = 0; t < steps.length; t++) {
          if (steps[t] === step) order.push(indices[3 * t], indices[3 * t + 1], indices[3 * t + 2]);
        }
        if (order.length > start) groups.push([start, order.length - start, step]);
      }
      geometry.setIndex(new BufferAttribute(new Uint32Array(order), 1));
      const opacities = shape.closed ? SOLID_OPACITY : SURFACE_OPACITY;
      const materials = opacities.map((opacity) =>
        this.keep(
          new MeshBasicMaterial({
            ...common,
            color: tint,
            opacity,
            side: shape.closed ? FrontSide : DoubleSide,
          }),
        ),
      );
      for (const [start, count, step] of groups) geometry.addGroup(start, count, step);
      surface.paint = (c, mix) => {
        for (const m of materials) m.color.copy(c).lerp(this.focus, mix);
      };
      surface.mesh = new Mesh(geometry, materials);
    }
    this.scene.add(surface.mesh);
    this.surfaces.push(surface);
    const edges = integers(item.edges);
    if (shape.closed) this.addRim(positions, edges, shape.sphere, tint, surface.mesh.geometry);
    else if (edges.length) {
      // Nettet på flaten: glisne, tydelige streker i flatens farge.
      const net: number[] = [];
      for (const i of edges) net.push(positions[3 * i], positions[3 * i + 1], positions[3 * i + 2]);
      const wire = this.keep(new LineSegmentsGeometry());
      wire.setPositions(net);
      const ink = this.keep(
        new LineMaterial({
          color: tint.getHex(),
          linewidth: EDGE_WIDTH,
          clippingPlanes: this.clip,
        }),
      );
      ink.resolution.set(this.size.width, this.size.height);
      this.nets.push(ink);
      surface.edges = new LineSegments2(wire, ink);
      this.scene.add(surface.edges);
    }
  }

  /**
   * Kantene på et lukket legeme. De tegnes i egen scene etter en dybdeforgang med selve legemet:
   * der kanten ligger foran flaten er den heltrukket, der den ligger bak er den stiplet.
   * Kula får bare ekvator, ikke hele nettet.
   */
  private addRim(
    positions: Float32Array,
    edges: Uint32Array | Uint16Array | number[],
    sphere: { center: Vec3; radius: number } | undefined,
    tint: Color,
    geometry: BufferGeometry,
  ) {
    const segments: number[] = [];
    if (sphere) {
      const [cx, cy, cz] = sphere.center;
      const n = 72;
      for (let i = 0; i < n; i++) {
        const [a, b] = [(2 * Math.PI * i) / n, (2 * Math.PI * (i + 1)) / n];
        segments.push(
          cx + sphere.radius * Math.cos(a),
          cy + sphere.radius * Math.sin(a),
          cz,
          cx + sphere.radius * Math.cos(b),
          cy + sphere.radius * Math.sin(b),
          cz,
        );
      }
    } else {
      for (const i of edges)
        segments.push(positions[3 * i], positions[3 * i + 1], positions[3 * i + 2]);
    }
    if (!segments.length) return;
    const occluder = this.keep(
      new MeshBasicMaterial({
        colorWrite: false,
        depthWrite: true,
        side: FrontSide,
        polygonOffset: true,
        polygonOffsetFactor: 2,
        polygonOffsetUnits: 2,
        clippingPlanes: this.clip,
      }),
    );
    const depth = new Mesh(geometry, occluder);
    depth.renderOrder = -1;
    this.edgeScene.add(depth);
    const pass = (dashed: boolean) => {
      const line = this.keep(new LineSegmentsGeometry());
      line.setPositions(segments);
      const material = this.keep(
        new LineMaterial({
          color: tint.getHex(),
          linewidth: EDGE_WIDTH,
          clippingPlanes: this.clip,
          depthFunc: dashed ? GreaterDepth : LessEqualDepth,
          dashed,
        }),
      );
      material.resolution.set(this.size.width, this.size.height);
      const mesh = new LineSegments2(line, material);
      mesh.renderOrder = 1;
      if (dashed) mesh.computeLineDistances();
      this.edgeScene.add(mesh);
      return material;
    };
    const solid = pass(false);
    const dashed = pass(true);
    const [lo, hi] = [
      [Infinity, Infinity, Infinity],
      [-Infinity, -Infinity, -Infinity],
    ];
    for (let i = 0; i < positions.length; i++) {
      lo[i % 3] = Math.min(lo[i % 3], positions[i]);
      hi[i % 3] = Math.max(hi[i % 3], positions[i]);
    }
    this.rims.push({
      center: [(lo[0] + hi[0]) / 2, (lo[1] + hi[1]) / 2, (lo[2] + hi[2]) / 2],
      dashed,
      lines: [solid, dashed],
    });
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
    const mark = this.pattern(item.object);
    // Mønsteret (valget «Skill objekter med mønster og form») bytter motorens strek på kurver;
    // andre objekter beholder sin egen strek og får mønsteret bare når de ikke har noen.
    const dash = mark
      ? mark.rotating
        ? mark.dash
        : item.style.dashed
          ? [9, 5]
          : mark.dash
      : item.style.dashed
        ? [9, 5]
        : null;
    if (dash) {
      const unit = this.span / 70 / 9;
      material.dashed = true;
      material.dashSize = unit * dash[0];
      material.gapSize = unit * (dash[1] ?? dash[0]);
      line.computeLineDistances();
    }
    this.scene.add(line);
    this.strokes.push({ object: item.object ?? -1, points, line, material, width });
  }

  /** Punktmerket i 3D: kule, terning, oktaeder (rombe), gitterkule (ring) eller tre staver (kryss). */
  private shapeGeometry(shape: PatternShape): BufferGeometry {
    if (shape === "dot" || shape === "ring") return this.dot;
    let found = this.shapes.get(shape);
    if (!found) {
      if (shape === "square") found = new BoxGeometry(1.7, 1.7, 1.7);
      else if (shape === "diamond") found = new OctahedronGeometry(1.5);
      else {
        const bar = (x: number, y: number, z: number) => new BoxGeometry(x, y, z);
        found = mergeGeometries([bar(2.4, 0.6, 0.6), bar(0.6, 2.4, 0.6), bar(0.6, 0.6, 2.4)]);
      }
      this.shapes.set(shape, found);
    }
    return found;
  }

  private addPoint(item: PointItem, color: (name: string) => string) {
    const material = this.keep(
      new MeshBasicMaterial({
        color: color(item.style.color),
        transparent: item.style.opacity < 1,
        opacity: item.style.opacity,
      }),
    );
    const shape = this.pattern(item.object)?.shape ?? "dot";
    // «ring» er et gitter (tegnet som tråder), de andre er heltrukne legemer.
    if (shape === "ring") material.wireframe = true;
    const mesh = new Mesh(this.shapeGeometry(shape), material);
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
    for (const s of this.surfaces) s.paint(s.tint, on(s.object) ? 0.45 : 0);
    for (const s of this.strokes) s.material.linewidth = on(s.object) ? s.width + 3 : s.width;
    for (const d of this.dots) d.material.userData.large = on(d.item.object);
  }

  resize(width: number, height: number, ratio: number) {
    this.size = { width: Math.max(1, width), height: Math.max(1, height) };
    this.renderer.setPixelRatio(ratio);
    this.renderer.setSize(this.size.width, this.size.height, false);
    for (const s of this.strokes) s.material.resolution.set(this.size.width, this.size.height);
    for (const m of this.nets) m.resolution.set(this.size.width, this.size.height);
    for (const r of this.rims)
      for (const m of r.lines) m.resolution.set(this.size.width, this.size.height);
  }

  private place(orbit: Orbit) {
    const aspect = this.size.width / this.size.height;
    const far = distance(orbit, aspect);
    const center = new Vector3(...orbit.center);
    this.camera.aspect = aspect;
    this.camera.near = far / 100;
    this.camera.far = far * 10;
    this.camera.position
      .set(...outward(orbit))
      .multiplyScalar(far)
      .add(center);
    this.camera.lookAt(center);
    this.camera.updateProjectionMatrix();
    this.camera.updateMatrixWorld(true);
  }

  /** Verdensenheter per skjermpiksel i dybden til `at`. */
  unitsPerPx(at: Vec3): number {
    const view = this.camera.getWorldDirection(new Vector3());
    const depth = new Vector3(...at).sub(this.camera.position).dot(view);
    return (
      (Math.max(depth, this.camera.near) * 2 * Math.tan((FOV * Math.PI) / 360)) / this.size.height
    );
  }

  render(orbit: Orbit) {
    this.place(orbit);
    for (const { item, mesh, material } of this.dots) {
      const pixels = (item.style.pointSize / 2) * (material.userData.large ? 1.6 : 1);
      mesh.scale.setScalar(pixels * this.unitsPerPx(item.pos));
    }
    for (const rim of this.rims) {
      const unit = EDGE_DASH * this.unitsPerPx(rim.center);
      rim.dashed.dashSize = unit;
      rim.dashed.gapSize = unit;
    }
    this.renderer.clear();
    this.renderer.render(this.scene, this.camera);
    if (this.rims.length) {
      this.renderer.clearDepth();
      this.renderer.render(this.edgeScene, this.camera);
    }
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
      if (p.visible && away <= POINT_RADIUS)
        offer({ type: "point", object: item.object, point: item }, away);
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
    // oxlint-disable-next-line typescript/no-unnecessary-condition -- `offer` i løkka over kan ha satt `best.hit`; TS ser ikke endringen i lukningen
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
    for (const geometry of this.shapes.values()) geometry.dispose();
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
