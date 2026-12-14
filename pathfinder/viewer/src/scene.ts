/* The 3D view: an assembly's scene, as triangles the reader turns.
 *
 * A scene is derived by the build (pf-scene): meshes of one colour each,
 * placed by items, every item knowing the instance or the node it is. This
 * draws it with WebGL2 written here, needing no library and no network, and
 * decodes the meshes the first time the view is opened, since a reader who
 * never opens it should not pay for it.
 *
 * It is the same design as every other view, seen in space: a part is
 * selected and a node followed through the shell's own state. The followed
 * node's copper is lit in the ink of what is followed and everything else
 * steps back towards the ground, so the trace reads through the board; the
 * selected part is outlined in the ink of selection, through whatever
 * stands in front of it.
 *
 * Nothing moves on its own: a frame is drawn when the camera, the size, the
 * theme or the state changes, and never otherwise. What is under the
 * pointer is found by drawing each item in a colour that is its number,
 * off the screen, and reading the pixel.
 */
import type {Instance, Scene, SceneItem} from "./design.gen.ts";
import * as PF from "./model.ts";
import type {Selection} from "./state.ts";
import * as PFUI from "./ui.ts";

/** A point or a direction in the scene: x, y and z (up), in mm. */
type Vec3 = [number, number, number];
/** The box around something: its lowest corner and its highest. */
type Bounds = [Vec3, Vec3];
/** A colour as red, green and blue, each 0 to 1. */
type Rgb = [number, number, number];
/** Where the reader's camera stands: the point it turns about, how far
 * off it is, and how it is turned. */
interface Camera {
  target: Vec3;
  distance: number;
  yaw: number;
  pitch: number;
}
/** How an item is drawn now: lit on the trace, marked as selected, lifted
 * under the pointer, and how far it steps back towards the ground. */
interface Look {
  lit: boolean;
  marked: boolean;
  hovered: boolean;
  back: number;
}
/** Where an item stands on the screen, in client pixels, and its number. */
interface Located {
  x: number;
  y: number;
  item: number;
}
/** What is asked to be found on the screen: a part, or a node's copper. */
interface Wanted {
  instance?: string;
  node?: string;
}
declare global {
  interface HTMLCanvasElement {
    /** Where a part, or a node's copper, is on a canvas a scene is drawn
     * on: what a reader is pointed to, and what a test clicks. */
    locate?: (where: Wanted) => Located | null;
  }
}
// Node's, where the page's `atob` is missing: the tests decode there.
declare const Buffer: {from(text: string, encoding: "base64"): Uint8Array};

// --- Pure: decoding, cameras and colours, tested without a browser -------

// A base64 array of little-endian numbers, as the build writes them.
function decode<T>(
  text: string,
  Type: {new (buffer: ArrayBufferLike, byteOffset: number, length: number): T; BYTES_PER_ELEMENT: number},
): T {
  let bytes: Uint8Array;
  if (typeof atob === "function") {
    const raw = atob(text);
    bytes = new Uint8Array(raw.length);
    for (let i = 0; i < raw.length; i++) bytes[i] = raw.charCodeAt(i);
  } else bytes = new Uint8Array(Buffer.from(text, "base64"));
  return new Type(bytes.buffer, bytes.byteOffset, bytes.byteLength / Type.BYTES_PER_ELEMENT);
}

// 4 by 4 matrices, column-major, as WebGL takes them.
function multiply(a: readonly number[], b: readonly number[]): number[] {
  const out = new Array<number>(16);
  for (let c = 0; c < 4; c++)
    for (let r = 0; r < 4; r++)
      out[c * 4 + r] = a[r] * b[c * 4] + a[4 + r] * b[c * 4 + 1] + a[8 + r] * b[c * 4 + 2] + a[12 + r] * b[c * 4 + 3];
  return out;
}
function perspective(fovy: number, aspect: number, near: number, far: number): number[] {
  const f = 1 / Math.tan(fovy / 2),
    d = near - far;
  return [f / aspect, 0, 0, 0, 0, f, 0, 0, 0, 0, (far + near) / d, -1, 0, 0, (2 * far * near) / d, 0];
}
const sub = (a: Vec3, b: Vec3): Vec3 => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const add = (a: Vec3, b: Vec3): Vec3 => [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
const scale = (a: Vec3, k: number): Vec3 => [a[0] * k, a[1] * k, a[2] * k];
const dot = (a: Vec3, b: Vec3) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const cross = (a: Vec3, b: Vec3): Vec3 => [
  a[1] * b[2] - a[2] * b[1],
  a[2] * b[0] - a[0] * b[2],
  a[0] * b[1] - a[1] * b[0],
];
const unit = (a: Vec3) => {
  const l = Math.hypot(...a) || 1;
  return scale(a, 1 / l);
};
function lookAt(eye: Vec3, target: Vec3, up: Vec3): number[] {
  const z = unit(sub(eye, target)),
    x = unit(cross(up, z)),
    y = cross(z, x);
  return [x[0], y[0], z[0], 0, x[1], y[1], z[1], 0, x[2], y[2], z[2], 0, -dot(x, eye), -dot(y, eye), -dot(z, eye), 1];
}
const transformPoint = (m: readonly number[], [x, y, z]: readonly number[]): Vec3 => {
  const w = m[3] * x + m[7] * y + m[11] * z + m[15];
  return [
    (m[0] * x + m[4] * y + m[8] * z + m[12]) / w,
    (m[1] * x + m[5] * y + m[9] * z + m[13]) / w,
    (m[2] * x + m[6] * y + m[10] * z + m[14]) / w,
  ];
};

// The camera orbits a target: `yaw` turns about the scene's z (up),
// `pitch` raises it, from -90° (from below) to 90° (from above), and
// `distance` is how far it stands. Its up is its own, so it never
// turns over at the poles.
const FOV = (30 * Math.PI) / 180;
function camera({target, distance, yaw, pitch}: Camera) {
  const cp = Math.cos(pitch),
    sp = Math.sin(pitch),
    cy = Math.cos(yaw),
    sy = Math.sin(yaw);
  const eye = add(target, scale([cp * cy, cp * sy, sp], distance));
  const up: Vec3 = [-sp * cy, -sp * sy, cp];
  const forward = unit(sub(target, eye)),
    right = unit(cross(forward, up));
  return {eye, up, right, forward};
}
// The matrix from the scene to the screen, for a view `aspect` wide.
function viewProjection(state: Camera, aspect: number, radius: number): number[] {
  const {eye, up} = camera(state);
  const near = Math.max(state.distance / 100, 0.01),
    far = state.distance + 4 * Math.max(radius, 1);
  return multiply(perspective(FOV, aspect, near, far), lookAt(eye, state.target, up));
}
// The middle and the half-diagonal of the box `bounds` gives.
function sphere(bounds: Bounds) {
  const [lo, hi] = bounds;
  return {centre: scale(add(lo, hi), 0.5), radius: Math.max(Math.hypot(...sub(hi, lo)) / 2, 1)};
}
// The views a reader asks for by name. Top reads the board as the Layout
// does, its top edge up; bottom turns it over about its up-down axis, as
// the Layout's back does; the rest stands off its front edge, raised.
const PRESETS: Record<"top" | "bottom" | "reset", {yaw: number; pitch: number}> = {
  top: {yaw: -Math.PI / 2, pitch: Math.PI / 2},
  bottom: {yaw: Math.PI / 2, pitch: -Math.PI / 2},
  reset: {yaw: -Math.PI / 2 - 0.45, pitch: 0.62},
};
// A camera that shows the whole scene, from where `preset` looks.
// `room` stands it further off, by that much, for what is drawn around it.
function fit(bounds: Bounds, aspect: number, preset: {yaw: number; pitch: number} = PRESETS.reset, room = 1): Camera {
  const {centre, radius} = sphere(bounds);
  const half = Math.min(FOV / 2, Math.atan(Math.tan(FOV / 2) * aspect));
  return {target: centre, distance: (radius / Math.sin(half)) * 0.86 * room, yaw: preset.yaw, pitch: preset.pitch};
}
const PITCH = Math.PI / 2;
function orbit(state: Camera, dx: number, dy: number): Camera {
  return {...state, yaw: state.yaw - dx * 0.008, pitch: Math.max(-PITCH, Math.min(PITCH, state.pitch + dy * 0.008))};
}
// Moving the scene with the pointer: `dx` and `dy` in pixels of a view
// `height` pixels tall.
function pan(state: Camera, dx: number, dy: number, height: number): Camera {
  const {right, up} = camera(state),
    k = (2 * state.distance * Math.tan(FOV / 2)) / Math.max(height, 1);
  return {...state, target: add(state.target, add(scale(right, -dx * k), scale(up, dy * k)))};
}
// Zooming by `factor` towards the point under (nx, ny), in -1..1 across
// the view: that point stays where it is.
function zoom(state: Camera, factor: number, nx = 0, ny = 0, aspect = 1): Camera {
  const {right, up} = camera(state);
  const h = state.distance * Math.tan(FOV / 2),
    w = h * aspect;
  const towards = add(scale(right, nx * w), scale(up, ny * h));
  return {...state, distance: state.distance * factor, target: add(state.target, scale(towards, 1 - factor))};
}

// An item's number as a colour of the picking pass, and back: 0 is
// nothing.
const idColour = (id: number): [number, number, number, number] => [
  (id & 255) / 255,
  ((id >> 8) & 255) / 255,
  ((id >> 16) & 255) / 255,
  1,
];
const idOf = (r: number, g: number, b: number) => r | (g << 8) | (b << 16);

// How each item is drawn, from the shell's state: lit in the followed
// node's ink when it is copper on a followed node, marked when it is a
// part selected, and stepped back when something is followed and it is
// not on it. `within(path, scope)` says whether a part is in what is
// selected, so selecting a module marks every part of it.
function looks(
  scene: Pick<Scene, "items">,
  {
    followed = new Set(),
    selected = null,
    hovered = -1,
    within = (a, b) => a === b,
  }: {
    followed?: ReadonlySet<string>;
    selected?: string | null;
    hovered?: number;
    within?: (path: string, scope: string) => boolean;
  },
): Look[] {
  const following = followed.size > 0;
  return scene.items.map((item, n) => {
    const lit = item.kind === "copper" && !!item.node && followed.has(item.node);
    const marked = !!(selected && item.instance && within(item.instance, selected));
    return {lit, marked, hovered: n === hovered, back: following && !lit ? (marked ? 0.45 : 0.78) : 0};
  });
}

// The edges where a solid turns sharply, or ends: what a line drawing of
// it would draw. Faces are matched by where their corners are, since a
// mesh with flat normals repeats its corners for each face.
function featureEdges(positions: Float32Array, indices: Uint32Array, threshold = Math.cos((28 * Math.PI) / 180)) {
  const key = (i: number) =>
    `${Math.round(positions[3 * i] * 1e4)},${Math.round(positions[3 * i + 1] * 1e4)},${Math.round(positions[3 * i + 2] * 1e4)}`;
  const ids = new Map<string, number>(),
    corner = new Uint32Array(positions.length / 3);
  for (let i = 0; i < corner.length; i++) {
    const k = key(i);
    if (!ids.has(k)) ids.set(k, i);
    corner[i] = ids.get(k)!;
  }
  const p = (i: number): Vec3 => [positions[3 * i], positions[3 * i + 1], positions[3 * i + 2]];
  const edges = new Map<string, {u: number; v: number; normals: Vec3[]}>();
  for (let t = 0; t < indices.length; t += 3) {
    const [a, b, c] = [corner[indices[t]], corner[indices[t + 1]], corner[indices[t + 2]]];
    if (a === b || b === c || a === c) continue;
    const normal = unit(cross(sub(p(b), p(a)), sub(p(c), p(a))));
    for (const [u, v] of [
      [a, b],
      [b, c],
      [c, a],
    ]) {
      const k = u < v ? `${u}|${v}` : `${v}|${u}`;
      let edge = edges.get(k);
      if (!edge) edges.set(k, (edge = {u, v, normals: []}));
      edge.normals.push(normal);
    }
  }
  const out: number[] = [];
  for (const {u, v, normals} of edges.values()) {
    const sharp =
      normals.length === 1 || normals.some((one, i) => normals.slice(i + 1).some(other => dot(one, other) < threshold));
    if (sharp) out.push(...p(u), ...p(v));
  }
  return new Float32Array(out);
}

// A colour of the page, as the stylesheet sets it, in 0..1.
// A computed colour has its three channels.
function cssColour(name: string, fallback: Rgb = [0, 0, 0]): Rgb {
  if (typeof document === "undefined") return fallback;
  const value = getComputedStyle(document.documentElement).getPropertyValue(name).trim();
  const hex = value.match(/^#([0-9a-f]{6})$/i);
  if (hex) return [0, 2, 4].map(i => parseInt(hex[1].slice(i, i + 2), 16) / 255) as Rgb;
  const rgb = value.match(/rgba?\(([^)]+)\)/);
  return rgb
    ? (rgb[1]
        .split(",")
        .slice(0, 3)
        .map(part => parseFloat(part) / 255) as Rgb)
    : fallback;
}
const mix = (a: Rgb, b: Rgb, t: number) => [0, 1, 2].map(i => a[i] * (1 - t) + b[i] * t) as Rgb;
// A part's edges: its own colour taken towards the ink of the page, light
// on a dark ground and dark on a light one, so they read in either theme.
const lightness = (c: Rgb) => 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
const edgeOf = (colour: Rgb, ground: Rgb): Rgb =>
  lightness(ground) < 0.5 ? mix(colour, [1, 1, 1], 0.55) : (colour.map(c => c * 0.3) as Rgb);

// --- The drawing ---------------------------------------------------------

const VERTEX = `#version 300 es
  in vec3 position; in vec3 normal;
  uniform mat4 viewProjection, model;
  out vec3 facing;
  void main() {
    facing = mat3(model) * normal;
    gl_Position = viewProjection * model * vec4(position, 1.0);
  }`;
// Flat light from beside the reader, on both sides of a face: copper and
// marking are single faces, seen from above and from below.
const FRAGMENT = `#version 300 es
  precision highp float;
  in vec3 facing;
  uniform vec4 colour; uniform vec3 light; uniform float shade;
  out vec4 result;
  void main() {
    vec3 n = length(facing) > 0.0 ? normalize(facing) : vec3(0.0);
    if (!gl_FrontFacing) n = -n;
    float lit = mix(1.0, 0.46 + 0.54 * max(dot(n, light), 0.0), shade);
    result = vec4(colour.rgb * lit, colour.a);
  }`;

// What a mesh is, decoded once however many views draw it: its triangles,
// its box, and the edges a line drawing of it draws, found when first
// drawn.
interface MeshData {
  positions: Float32Array;
  normals: Float32Array;
  indices: Uint32Array;
  box: Bounds;
  edges: Float32Array | null;
}
const decoded = new WeakMap<Scene["meshes"][number], MeshData>();
function meshData(mesh: Scene["meshes"][number]): MeshData {
  const known = decoded.get(mesh);
  if (known) return known;
  const positions = decode(mesh.positions, Float32Array),
    normals = decode(mesh.normals, Float32Array);
  const indices = decode(mesh.indices, Uint32Array);
  const lo: Vec3 = [Infinity, Infinity, Infinity],
    hi: Vec3 = [-Infinity, -Infinity, -Infinity];
  for (let i = 0; i < positions.length; i += 3)
    for (let k = 0; k < 3; k++) {
      lo[k] = Math.min(lo[k], positions[i + k]);
      hi[k] = Math.max(hi[k], positions[i + k]);
    }
  const data: MeshData = {positions, normals, indices, box: [lo, hi], edges: null};
  decoded.set(mesh, data);
  return data;
}
/** A mesh put on a drawing context: its triangles, and its feature edges
 * as lines once they are first drawn. */
interface GpuMesh {
  vao: WebGLVertexArrayObject;
  buffers: WebGLBuffer[];
  count: number;
  colour: Scene["meshes"][number]["color"];
  data: MeshData;
  edges: {vao: WebGLVertexArrayObject; buffer: WebGLBuffer; count: number} | null;
}
/** A scene's meshes on one context, by their number in the scene. */
interface Gpu {
  meshes: (GpuMesh | undefined)[];
}
/** What a canvas shows: some items of a scene, the box they stand in, the
 * camera's key, how each is drawn now, and the matrix it was drawn with. */
interface Shown {
  scene: Scene;
  items: readonly SceneItem[];
  bounds: Bounds;
  key: string;
  styles: () => Partial<Look>[];
  gpu: Gpu;
  matrix?: number[];
}
// The box `items` stand in, from their meshes' boxes where they stand.
function boundsOf(scene: Scene, items: readonly SceneItem[]): Bounds {
  const lo: Vec3 = [Infinity, Infinity, Infinity],
    hi: Vec3 = [-Infinity, -Infinity, -Infinity];
  for (const item of items)
    for (const m of item.meshes) {
      const [a, b] = meshData(scene.meshes[m]).box;
      for (const corner of [0, 1, 2, 3, 4, 5, 6, 7].map(n => [
        n & 1 ? b[0] : a[0],
        n & 2 ? b[1] : a[1],
        n & 4 ? b[2] : a[2],
      ])) {
        const p = transformPoint(item.transform, corner);
        for (let k = 0; k < 3; k++) {
          lo[k] = Math.min(lo[k], p[k]);
          hi[k] = Math.max(hi[k], p[k]);
        }
      }
    }
  return Number.isFinite(lo[0])
    ? [lo, hi]
    : [
        [0, 0, 0],
        [1, 1, 1],
      ];
}

// A canvas a scene is drawn on: its own drawing context, the meshes it
// has drawn on that context, a camera per thing it has shown, and its
// picking pass. The 3D view is one, and the sidebar's view another, so
// a part looks the same in both. `show` puts a scene's `items` (all of
// them unless said) on it; `styles` says how each is drawn now; `pick`,
// where given, is what a click on an item does and `hover` what pointing
// at one does, and without them the canvas is only turned and zoomed.
function viewport(
  canvas: HTMLCanvasElement,
  {
    pick = null,
    hover = null,
    drawn = null,
    room = 1,
  }: {
    pick?: ((n: number) => void) | null;
    hover?: ((event: PointerEvent | null, n: number, dragging?: boolean) => void) | null;
    /** Told each frame drawn: what is shown, where it stands, and the
     * canvas's size in client pixels, for what is drawn over it. */
    drawn?: ((frame: Drawn) => void) | null;
    /** How much further off than its fit the camera stands, for what is
     * drawn around the model. */
    room?: number;
  } = {},
) {
  let gl: WebGL2RenderingContext | null = null,
    program: WebGLProgram | null = null,
    uniforms: Record<string, WebGLUniformLocation | null> = {},
    failed: string | null = null;
  let shown: Shown | null = null;
  let gpus = new WeakMap<Scene, Gpu>();
  const cameras = new Map<string, Camera>(); // the reader's camera, by what is shown
  let picking: {
      buffer: WebGLFramebuffer;
      colour: WebGLTexture;
      depth: WebGLRenderbuffer;
      width: number;
      height: number;
    } | null = null,
    pickStale = true,
    frame = 0;
  // The context, for what runs only once `context()` has made it.
  const live = () => gl!;

  function context() {
    if (gl || failed) return gl;
    gl = canvas.getContext("webgl2", {antialias: true, preserveDrawingBuffer: false});
    if (!gl) {
      failed = "This browser offers no WebGL2, which the 3D view is drawn with.";
      return null;
    }
    const compile = (type: number, source: string) => {
      const gl = live();
      const shader = gl.createShader(type)!;
      gl.shaderSource(shader, source);
      gl.compileShader(shader);
      if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) throw new Error(String(gl.getShaderInfoLog(shader)));
      return shader;
    };
    program = gl.createProgram()!;
    gl.attachShader(program, compile(gl.VERTEX_SHADER, VERTEX));
    gl.attachShader(program, compile(gl.FRAGMENT_SHADER, FRAGMENT));
    gl.bindAttribLocation(program, 0, "position");
    gl.bindAttribLocation(program, 1, "normal");
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
      failed = gl.getProgramInfoLog(program);
      gl = null;
      return null;
    }
    uniforms = Object.fromEntries(
      ["viewProjection", "model", "colour", "light", "shade"].map(name => [
        name,
        live().getUniformLocation(program!, name),
      ]),
    );
    canvas.addEventListener("webglcontextlost", event => {
      event.preventDefault();
      gl = null;
      gpus = new WeakMap();
      picking = null;
      failed = "The 3D view lost its drawing context; open it again.";
    });
    return gl;
  }
  // A scene's meshes on this context, each put there the first time an
  // item drawn here needs it.
  function gpuOf(scene: Scene): Gpu {
    let gpu = gpus.get(scene);
    if (!gpu) gpus.set(scene, (gpu = {meshes: []}));
    return gpu;
  }
  function meshOf(gpu: Gpu, scene: Scene, m: number): GpuMesh {
    const made = gpu.meshes[m];
    if (made) return made;
    const gl = live();
    const data = meshData(scene.meshes[m]);
    const vao = gl.createVertexArray(),
      buffers = [gl.createBuffer(), gl.createBuffer(), gl.createBuffer()];
    gl.bindVertexArray(vao);
    for (const [slot, values] of [
      [0, data.positions],
      [1, data.normals],
    ] as const) {
      gl.bindBuffer(gl.ARRAY_BUFFER, buffers[slot]);
      gl.bufferData(gl.ARRAY_BUFFER, values, gl.STATIC_DRAW);
      gl.enableVertexAttribArray(slot);
      gl.vertexAttribPointer(slot, 3, gl.FLOAT, false, 0, 0);
    }
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, buffers[2]);
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, data.indices, gl.STATIC_DRAW);
    gl.bindVertexArray(null);
    const mesh: GpuMesh = {vao, buffers, count: data.indices.length, colour: scene.meshes[m].color, data, edges: null};
    gpu.meshes[m] = mesh;
    return mesh;
  }
  function release(scene: Scene) {
    const gpu = gpus.get(scene);
    if (!gpu || !gl) return;
    for (const mesh of gpu.meshes) {
      if (!mesh) continue;
      gl.deleteVertexArray(mesh.vao);
      for (const buffer of mesh.buffers) gl.deleteBuffer(buffer);
      if (mesh.edges) {
        gl.deleteVertexArray(mesh.edges.vao);
        gl.deleteBuffer(mesh.edges.buffer);
      }
    }
    gpus.delete(scene);
  }
  // The feature edges of a mesh as lines on this context, made when first
  // drawn.
  function edgesOf(mesh: GpuMesh) {
    if (mesh.edges) return mesh.edges;
    const gl = live();
    const lines = (mesh.data.edges ||= featureEdges(mesh.data.positions, mesh.data.indices));
    const vao = gl.createVertexArray(),
      buffer = gl.createBuffer();
    gl.bindVertexArray(vao);
    gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
    gl.bufferData(gl.ARRAY_BUFFER, lines, gl.STATIC_DRAW);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 0, 0);
    gl.vertexAttrib3f(1, 0, 0, 0);
    gl.bindVertexArray(null);
    mesh.edges = {vao, buffer, count: lines.length / 3};
    return mesh.edges;
  }

  // The canvas at the size it is shown, in device pixels.
  function size() {
    const ratio = window.devicePixelRatio || 1;
    const width = Math.max(1, Math.round(canvas.clientWidth * ratio)),
      height = Math.max(1, Math.round(canvas.clientHeight * ratio));
    if (canvas.width !== width || canvas.height !== height) {
      canvas.width = width;
      canvas.height = height;
      pickStale = true;
    }
    return [width, height];
  }
  const aspect = () => canvas.clientWidth / Math.max(canvas.clientHeight, 1);
  // The camera of what is shown, which is asked for only while something is.
  function cameraOf(): Camera {
    const {key, bounds} = shown!;
    let camera = cameras.get(key);
    if (!camera) cameras.set(key, (camera = fit(bounds, aspect(), PRESETS.reset, room)));
    return camera;
  }
  function setCamera(next: Camera) {
    if (!shown) return;
    cameras.set(shown.key, next);
    pickStale = true;
    request();
  }
  function request() {
    if (frame) return;
    frame = requestAnimationFrame(() => {
      frame = 0;
      draw();
    });
  }

  // Puts `items` of `scene` on the canvas, standing in `bounds`, under
  // `key`, which keeps the camera the reader left there. False where this
  // browser cannot draw it, with `failed` saying why.
  function show(
    scene: Scene,
    {
      items = scene.items,
      bounds = null,
      key = scene.assembly,
      styles = () => items.map(() => ({})),
    }: {
      items?: readonly SceneItem[];
      bounds?: Bounds | null;
      key?: string;
      styles?: () => Partial<Look>[];
    } = {},
  ) {
    let ready = null;
    try {
      ready = context();
    } catch (error) {
      // What making the context throws is an Error.
      failed = String((error as Error).message || error);
    }
    if (!ready) {
      shown = null;
      return false;
    }
    const fresh = !shown || shown.scene !== scene || shown.items !== items;
    // A scene built again replaces the one before it, whose buffers go.
    if (shown && shown.scene !== scene && shown.scene.assembly === scene.assembly) release(shown.scene);
    shown = {
      scene,
      items,
      bounds: bounds || (items === scene.items && scene.bounds) || boundsOf(scene, items),
      key,
      styles,
      gpu: gpuOf(scene),
    };
    if (fresh) pickStale = true;
    return true;
  }
  function hide() {
    shown = null;
  }

  function draw() {
    if (!shown || !gl || !canvas.isConnected) return;
    const [width, height] = size(),
      {scene, items, gpu} = shown;
    const view = cameraOf(),
      radius = sphere(shown.bounds).radius;
    const matrix = viewProjection(view, width / height, radius);
    const ground = cssColour("--paper"),
      followed = cssColour("--run", [0.85, 0.95, 0.29]);
    const selectedInk = cssColour("--picked", [1, 1, 1]),
      hoverInk = cssColour("--ink", [0.93, 0.93, 0.93]);
    const edgeInk = cssColour("--frame", [0.6, 0.6, 0.6]);
    const {right, up, forward} = camera(view);
    const light = unit(add(scale(forward, -1), add(scale(up, 0.55), scale(right, -0.35))));
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.viewport(0, 0, width, height);
    gl.clearColor(...ground, 1);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    gl.enable(gl.DEPTH_TEST);
    gl.disable(gl.CULL_FACE);
    gl.disable(gl.BLEND);
    gl.useProgram(program);
    gl.uniformMatrix4fv(uniforms.viewProjection, false, matrix);
    gl.uniform3fv(uniforms.light, light);
    const styles = shown.styles();
    // The body first, pushed back a little so what lies on it never fights
    // it for depth.
    const order = items
      .map((_item, n) => n)
      .sort((a, b) => (items[a].kind === "body" ? 0 : 1) - (items[b].kind === "body" ? 0 : 1));
    for (const n of order) {
      const item = items[n],
        look = styles[n];
      gl.uniformMatrix4fv(uniforms.model, false, item.transform);
      // Pushed back a little, the body more, so the edges drawn after
      // them lie on their faces rather than in them.
      gl.enable(gl.POLYGON_OFFSET_FILL);
      if (item.kind === "body") gl.polygonOffset(2, 2);
      else gl.polygonOffset(1, 1);
      for (const m of item.meshes) {
        const mesh = meshOf(gpu, scene, m);
        let colour = mesh.colour.slice(0, 3) as Rgb;
        if (look.lit) colour = followed;
        else {
          if (look.marked) colour = mix(colour, selectedInk, 0.3);
          if (look.hovered) colour = mix(colour, hoverInk, 0.25);
          if (look.back) colour = mix(colour, ground, look.back);
        }
        gl.uniform4f(uniforms.colour, ...colour, 1);
        gl.uniform1f(uniforms.shade, 1);
        gl.bindVertexArray(mesh.vao);
        gl.drawElements(gl.TRIANGLES, mesh.count, gl.UNSIGNED_INT, 0);
      }
    }
    gl.disable(gl.POLYGON_OFFSET_FILL);
    // The body's edges as hairlines, so a dark board reads on a dark ground,
    // and each part's in a shade of its own colour, so where one solid ends
    // and the next begins reads as a line drawing does; then each marked
    // part's, over everything, in the ink of selection.
    gl.uniform1f(uniforms.shade, 0);
    const lines = (n: number, ink: (colour: Rgb) => Rgb) => {
      const gl = live();
      const item = items[n];
      gl.uniformMatrix4fv(uniforms.model, false, item.transform);
      for (const m of item.meshes) {
        const mesh = meshOf(gpu, scene, m);
        gl.uniform4f(uniforms.colour, ...ink(mesh.colour.slice(0, 3) as Rgb), 1);
        const edges = edgesOf(mesh);
        gl.bindVertexArray(edges.vao);
        gl.drawArrays(gl.LINES, 0, edges.count);
      }
    };
    items.forEach((item, n) => {
      if (item.kind === "body") lines(n, () => edgeInk);
      else if (item.kind === "part" && !styles[n].lit)
        lines(n, colour => mix(edgeOf(colour, ground), ground, styles[n].back || 0));
    });
    gl.disable(gl.DEPTH_TEST);
    styles.forEach((look, n) => {
      if (look.marked) lines(n, () => selectedInk);
    });
    gl.enable(gl.DEPTH_TEST);
    gl.bindVertexArray(null);
    shown.matrix = matrix;
    const canvasData = canvas.dataset;
    canvasData.drawn = String(Number(canvasData.drawn || 0) + 1);
    drawn?.({
      bounds: shown.bounds,
      matrix,
      eye: camera(view).eye,
      width: canvas.clientWidth,
      height: canvas.clientHeight,
    });
  }
  // The picking pass: each item in the colour of its number, the body and
  // the marking in the colour of nothing, so a part is not picked through
  // the board. Drawn again only when the camera or the size has changed.
  // Asked for only while something is shown on a live context.
  function pickPass() {
    const gl = live();
    const [width, height] = size();
    if (!picking || picking.width !== width || picking.height !== height) {
      if (picking) {
        gl.deleteFramebuffer(picking.buffer);
        gl.deleteTexture(picking.colour);
        gl.deleteRenderbuffer(picking.depth);
      }
      const buffer = gl.createFramebuffer()!,
        colour = gl.createTexture()!,
        depthBuffer = gl.createRenderbuffer()!;
      gl.bindTexture(gl.TEXTURE_2D, colour);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, width, height, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
      gl.bindRenderbuffer(gl.RENDERBUFFER, depthBuffer);
      gl.renderbufferStorage(gl.RENDERBUFFER, gl.DEPTH_COMPONENT24, width, height);
      gl.bindFramebuffer(gl.FRAMEBUFFER, buffer);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, colour, 0);
      gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.RENDERBUFFER, depthBuffer);
      picking = {buffer, colour, depth: depthBuffer, width, height};
      pickStale = true;
    }
    gl.bindFramebuffer(gl.FRAMEBUFFER, picking.buffer);
    if (pickStale) {
      const {scene, items, gpu} = shown!,
        view = cameraOf();
      gl.viewport(0, 0, width, height);
      gl.clearColor(0, 0, 0, 1);
      gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
      gl.enable(gl.DEPTH_TEST);
      gl.disable(gl.BLEND);
      gl.useProgram(program);
      gl.uniformMatrix4fv(
        uniforms.viewProjection,
        false,
        viewProjection(view, width / height, sphere(shown!.bounds).radius),
      );
      gl.uniform1f(uniforms.shade, 0);
      items.forEach((item, n) => {
        const choosable = item.kind === "part" || (item.kind === "copper" && item.node);
        if (item.kind === "body") {
          gl.enable(gl.POLYGON_OFFSET_FILL);
          gl.polygonOffset(2, 2);
        } else gl.disable(gl.POLYGON_OFFSET_FILL);
        gl.uniformMatrix4fv(uniforms.model, false, item.transform);
        gl.uniform4f(uniforms.colour, ...idColour(choosable ? n + 1 : 0));
        for (const m of item.meshes) {
          const mesh = meshOf(gpu, scene, m);
          gl.bindVertexArray(mesh.vao);
          gl.drawElements(gl.TRIANGLES, mesh.count, gl.UNSIGNED_INT, 0);
        }
      });
      gl.disable(gl.POLYGON_OFFSET_FILL);
      gl.bindVertexArray(null);
      pickStale = false;
    }
  }
  // The item under a point of the screen, by its number, or -1.
  function pickAt(clientX: number, clientY: number) {
    if (!shown || !gl) return -1;
    pickPass();
    // The pass has made its buffer.
    const {width, height} = picking!;
    const box = canvas.getBoundingClientRect();
    const x = Math.floor(((clientX - box.left) / box.width) * width);
    const y = Math.floor((1 - (clientY - box.top) / box.height) * height);
    if (x < 0 || y < 0 || x >= width || y >= height) return -1;
    const pixel = new Uint8Array(4);
    gl.readPixels(x, y, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, pixel);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    return idOf(pixel[0], pixel[1], pixel[2]) - 1;
  }

  // A camera that shows all of what is shown, from where it looks now or
  // from `preset`.
  function fitTo(preset: {yaw: number; pitch: number} | null = null) {
    if (shown) setCamera(fit(shown.bounds, aspect(), preset || cameraOf(), room));
  }
  function zoomBy(factor: number) {
    if (shown) setCamera(zoom(cameraOf(), factor));
  }
  // Where an item stands on the screen: the middle of its box, in client
  // pixels.
  function locate(match: (item: SceneItem) => unknown): Located | null {
    if (!shown?.matrix) return null;
    const box = canvas.getBoundingClientRect();
    const n = shown.items.findIndex(match);
    if (n < 0) return null;
    const item = shown.items[n];
    const [lo, hi] = meshData(shown.scene.meshes[item.meshes[0]]).box;
    const middle = transformPoint(item.transform, scale(add(lo, hi), 0.5));
    const [x, y] = transformPoint(shown.matrix, middle);
    return {x: box.left + ((x + 1) / 2) * box.width, y: box.top + ((1 - y) / 2) * box.height, item: n};
  }

  // The pointer: a drag turns the scene about its middle, a drag with the
  // right or middle button, or with shift, moves it, and the wheel zooms
  // about the pointer. A press that does not move is a click. On a touch
  // screen one finger turns and two pinch and move.
  const pointers = new Map<number, {x: number; y: number}>();
  let drag: {
      x: number;
      y: number;
      moved: boolean;
      pan: boolean;
      button: number;
      pinch?: {spread: number; middle: {x: number; y: number}} | null;
    } | null = null,
    hovering: PointerEvent | null = null;
  canvas.addEventListener("contextmenu", event => event.preventDefault());
  canvas.addEventListener("pointerdown", event => {
    if (!shown) return;
    canvas.focus({preventScroll: true});
    pointers.set(event.pointerId, {x: event.clientX, y: event.clientY});
    try {
      canvas.setPointerCapture(event.pointerId);
    } catch (_) {
      /* The pointer may already be gone. */
    }
    if (pointers.size === 1)
      drag = {
        x: event.clientX,
        y: event.clientY,
        moved: false,
        pan: event.button === 1 || event.button === 2 || event.shiftKey,
        button: event.button,
      };
    // A second finger lands on the drag the first began.
    else drag = {...drag!, moved: true, pinch: null};
    if (event.button === 1) event.preventDefault();
  });
  canvas.addEventListener("pointermove", event => {
    if (!shown) return;
    if (!pointers.has(event.pointerId)) {
      // Hovering: what is under the pointer is lifted and said, once a
      // frame however fast the pointer moves.
      if (!hover) return;
      if (!hovering)
        requestAnimationFrame(() => {
          const last = hovering;
          hovering = null;
          if (!shown || !last) return;
          hover(last, pickAt(last.clientX, last.clientY));
        });
      hovering = event;
      return;
    }
    const last = pointers.get(event.pointerId)!;
    const dx = event.clientX - last.x,
      dy = event.clientY - last.y;
    pointers.set(event.pointerId, {x: event.clientX, y: event.clientY});
    if (!drag) return;
    if (!drag.moved && Math.hypot(event.clientX - drag.x, event.clientY - drag.y) < 4) return;
    drag.moved = true;
    hover?.(null, -1, true);
    const view = cameraOf();
    if (pointers.size === 2) {
      const [a, b] = [...pointers.values()];
      const spread = Math.hypot(a.x - b.x, a.y - b.y),
        middle = {x: (a.x + b.x) / 2, y: (a.y + b.y) / 2};
      if (drag.pinch) {
        let next = zoom(view, drag.pinch.spread / Math.max(spread, 1));
        next = pan(next, middle.x - drag.pinch.middle.x, middle.y - drag.pinch.middle.y, canvas.clientHeight);
        setCamera(next);
      }
      drag.pinch = {spread, middle};
      return;
    }
    setCamera(drag.pan ? pan(view, dx, dy, canvas.clientHeight) : orbit(view, dx, dy));
  });
  const lift = (event: PointerEvent) => {
    if (!pointers.has(event.pointerId)) return;
    pointers.delete(event.pointerId);
    if (pointers.size) return;
    const was = drag;
    drag = null;
    if (event.type === "pointerup" && was && !was.moved && was.button === 0 && shown && pick)
      pick(pickAt(event.clientX, event.clientY));
  };
  canvas.addEventListener("pointerup", lift);
  canvas.addEventListener("pointercancel", lift);
  canvas.addEventListener("pointerleave", () => {
    if (!pointers.size) hover?.(null, -1);
  });
  canvas.addEventListener(
    "wheel",
    event => {
      if (!shown || !event.deltaY) return;
      event.preventDefault();
      const box = canvas.getBoundingClientRect(),
        unitSize = event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? box.height : 1;
      const nx = ((event.clientX - box.left) / box.width) * 2 - 1,
        ny = 1 - ((event.clientY - box.top) / box.height) * 2;
      setCamera(zoom(cameraOf(), Math.exp(event.deltaY * unitSize * 0.0015), nx, ny, aspect()));
    },
    {passive: false},
  );
  // The keys turn it, as a drag does, and zoom it.
  canvas.addEventListener("keydown", event => {
    if (!shown) return;
    const view = cameraOf(),
      step = event.shiftKey ? 40 : 12;
    const turns: Record<string, [number, number] | undefined> = {
      ArrowLeft: [-step, 0],
      ArrowRight: [step, 0],
      ArrowUp: [0, -step],
      ArrowDown: [0, step],
    };
    const turn = turns[event.key];
    if (turn) {
      event.preventDefault();
      setCamera(orbit(view, ...turn));
    } else if (event.key === "+" || event.key === "=") setCamera(zoom(view, 1 / 1.25));
    else if (event.key === "-") setCamera(zoom(view, 1.25));
  });
  // A new size or a new theme is a new frame.
  new ResizeObserver(() => {
    pickStale = true;
    if (shown && !canvas.hidden) request();
  }).observe(canvas);
  new MutationObserver(() => {
    if (shown && !canvas.hidden) request();
  }).observe(document.documentElement, {attributes: true, attributeFilter: ["data-theme"]});

  // Where a part, or a node's copper, is on screen: the canvas answers it
  // for whoever drives the page.
  canvas.locate = ({instance, node}) =>
    locate(
      item => (instance && item.instance === instance) || (node && item.node === node && item.kind === "copper"),
    ) || null;
  return {
    canvas,
    show,
    hide,
    draw,
    request,
    fit: fitTo,
    zoomBy,
    locate,
    get shown() {
      return shown;
    },
    get failed() {
      return failed;
    },
  };
}

// --- The view ------------------------------------------------------------

/** A canvas a scene is drawn on, and what it is asked. */
type Viewport = ReturnType<typeof viewport>;
/** What the 3D view reads of the shell. The viewer hands it the whole
 * context; the library explorer, a part's footprint or solid as one
 * scope. */
export interface SceneContext {
  readonly scope: string;
  readonly merged: Pick<PF.Index, "scenes" | "ports" | "nodes" | "netNode"> & {
    readonly instances: ReadonlyMap<string, Pick<Instance, "type">>;
  };
  readonly selected: Selection;
  readonly highlight: {readonly nets: Iterable<string>};
  finish(ticket: number, data?: Record<string, string>, refresh?: () => void): void;
  pick(kind: "instances", id: string): void;
  clearSelection(): void;
  followNet(net: string): void;
  netLabel(net: string): string;
}

const available = (idx: Pick<PF.Index, "scenes">, scope: string) => !!idx.scenes?.has(scope);

// The 3D view's canvas, made the first time it is drawn on. A part
// picked selects its instance and copper follows its node; what is
// under the pointer is lifted and said.
let main: Viewport | null = null,
  ctxShown: SceneContext | null = null,
  hovered = -1;
// The page's 3D view is a canvas.
const stageOf = () => document.getElementById("scene") as HTMLCanvasElement | null;
// Made only on a page that has the 3D view.
function mainView(): Viewport {
  return (main ||= viewport(stageOf()!, {
    pick: act,
    hover(event, n, dragging) {
      // Every page with a 3D view has its tip.
      const tip = document.getElementById("view-tip")!;
      if (dragging) {
        tip.hidden = true;
        return;
      }
      if (n !== hovered) {
        hovered = n;
        main!.request();
      }
      if (event) say(event, n);
      else tip.hidden = true;
    },
  }));
}
// The state each item is drawn in, from the shell's.
// Asked for only while the view shows a scene, so with its context.
function state(scene: Scene) {
  const ctx = ctxShown!,
    idx = ctx.merged;
  const selected =
    ctx.selected.kind === "instances" && ctx.selected.id !== scene.assembly
      ? ctx.selected.id
      : ctx.selected.kind === "ports"
        ? idx.ports.get(ctx.selected.id)?.instance || null
        : null;
  return looks(scene, {followed: PF.followedNodes(idx, ctx.highlight), selected, hovered, within: PF.within});
}

function render(ctx: SceneContext, ticket: number) {
  const {$} = PFUI;
  const view = mainView(),
    canvas = view.canvas,
    scene = ctx.merged.scenes.get(ctx.scope);
  hovered = -1;
  if (!scene) {
    view.hide();
    ctx.finish(ticket, {view: "scene", provider: "none"});
    return;
  }
  ctxShown = ctx;
  if (!view.show(scene, {styles: () => state(scene)})) {
    const note = $("view-note");
    note.replaceChildren(PFUI.el("h2", "No 3D here"), PFUI.el("p", view.failed));
    note.hidden = false;
    ctx.finish(ticket, {view: "scene", provider: "unavailable"});
    return;
  }
  canvas.setAttribute("aria-label", `3D scene of ${ctx.scope}`);
  canvas.dataset.scope = scene.assembly;
  controls(ctx, scene);
  // A frame now, so what was chosen elsewhere is seen at once.
  view.draw();
  ctx.finish(ticket, {view: "scene", provider: "scene", items: String(scene.items.length)}, view.request);
}

// Fit, the three named views, and the scene's notes, tucked into a corner.
function controls(_ctx: SceneContext, scene: Scene) {
  const {$, el, button} = PFUI;
  const card = $("view-controls");
  const row = el("div", undefined, "view-controls-switch");
  row.setAttribute("role", "group");
  row.setAttribute("aria-label", "Camera");
  for (const [name, label, title] of [
    ["top", "Top", "Look down on the front"],
    ["bottom", "Bottom", "Turn it over and look at the back"],
    ["reset", "Reset", "Stand off the front edge, raised"],
  ] as const) {
    const choice = button(label, () => main!.fit(PRESETS[name]), "view-controls-choice");
    choice.dataset.sceneControl = name;
    choice.title = title;
    row.appendChild(choice);
  }
  card.replaceChildren(row);
  card.hidden = false;
  const notes = $("view-notes");
  if (scene.notes?.length) {
    const details = el("details"),
      summary = el("summary", `${scene.notes.length} note${scene.notes.length === 1 ? "" : "s"} on this scene`);
    const list = el("ul");
    list.append(...scene.notes.map(note => el("li", note)));
    details.append(summary, list);
    notes.replaceChildren(details);
    notes.hidden = false;
  }
}
// The toolbar's zoom and fit act on the camera while this view is shown.
const zoomBy = (factor: number) => main?.zoomBy(factor);
const fitView = () => main?.fit();
// The cameras `pf render` draws a scene from, each fitted to all of it.
// Front looks square at what the assembly is built on: a cabinet or a rack
// level from its door side, the open door edge-on at its left; a board
// from above, as its Layout draws it. Iso stands off the front right
// corner, raised as an isometric is: from the right, since a cabinet's door
// opens to the left and would hide its plate from there.
const ISO = {yaw: -Math.PI / 4, pitch: Math.atan(Math.SQRT1_2)};
const CAMERAS = {
  front: (board: boolean) => (board ? PRESETS.top : {yaw: -Math.PI / 2, pitch: 0}),
  iso: (_board: boolean) => ISO,
};
type CameraName = keyof typeof CAMERAS;
/** Fit the scene shown to one of the named cameras. */
const look = (name: CameraName, board: boolean) => main?.fit(CAMERAS[name](board));
// Where an item stands on the screen: what a reader is pointed to, and
// what a test clicks.
const locate = (where: Wanted) => main?.canvas.locate?.(where) || null;

// What a pick does: a part selects its instance, copper follows its node,
// anything else clears the selection.
// A pick is made only on a scene shown, so with its context.
function act(n: number) {
  const ctx = ctxShown!,
    item = main!.shown?.items[n];
  if (!item) {
    ctx.clearSelection();
    return;
  }
  if (item.kind === "part" && item.instance) ctx.pick("instances", item.instance);
  else if (item.node) {
    const net = PF.netOfNode(ctx.merged, item.node);
    if (net) ctx.followNet(net);
  }
}
function say(event: PointerEvent, n: number) {
  const tip = document.getElementById("view-tip");
  if (!tip) return;
  const scene = main!.shown?.scene,
    item = main!.shown?.items[n];
  if (!item || !scene) {
    tip.hidden = true;
    return;
  }
  const ctx = ctxShown!,
    idx = ctx.merged;
  const below = (path: string) =>
    path.startsWith(`${scene.assembly}/`) ? path.slice(scene.assembly.length + 1) : path;
  const lines =
    item.kind === "part"
      ? // A part is an instance.
        [below(item.instance!), idx.instances.get(item.instance!)?.type || "Part"]
      : [
          (() => {
            // Only copper on a node is pointed at.
            const net = PF.netOfNode(idx, item.node!);
            return net ? ctx.netLabel(net) : item.node;
          })(),
          `Copper${item.layer ? ` · ${item.layer}` : ""}`,
        ];
  tip.replaceChildren(
    ...lines.filter(Boolean).map((line, i) => PFUI.el("div", line, i ? "view-tip-line" : "view-tip-title")),
  );
  tip.dataset.kind = item.kind;
  tip.hidden = false;
  const drawing = tip.parentElement!.getBoundingClientRect();
  tip.style.left = `${Math.min(event.clientX - drawing.left + 14, drawing.width - tip.offsetWidth - 8)}px`;
  tip.style.top = `${Math.min(event.clientY - drawing.top + 16, drawing.height - tip.offsetHeight - 8)}px`;
}
if (typeof document !== "undefined" && stageOf()) mainView();

// --- Dimensions --------------------------------------------------------------
// A model's size, drawn over it as a drawing dimensions a part: along each
// of the box's three directions, on the edge of its outline nearest the
// reader's foot, a line set off from the box with a witness line to each
// end of that edge, and the length on it in mm. A direction seen end on
// has no length to read and is left out.

/** A frame drawn: what stands in it, where it is seen from, and the
 * canvas's size in client pixels. */
interface Drawn {
  bounds: Bounds;
  matrix: readonly number[];
  eye: Vec3;
  width: number;
  height: number;
}
/** A point on the canvas, in client pixels from its top left. */
type Point = [number, number];
/** One dimension: the line with its two ends, the witness lines from the
 * box to it, its length, and where its text stands and how it is turned,
 * in degrees, so it reads from below or from the right. */
interface Dimension {
  axis: 0 | 1 | 2;
  length: number;
  from: Point;
  to: Point;
  witness: [Point, Point][];
  text: string;
  at: Point;
  angle: number;
}
// How far a dimension stands off the box, and how far its witness lines
// run past it, in client pixels; the shortest line still drawn.
const OFFSET = 18,
  OVERSHOOT = 4,
  SHORTEST = 12;
const lengthText = (mm: number) => `${Number(mm.toFixed(mm < 10 ? 2 : 1))} mm`;
function measure({bounds, matrix, width, height}: Pick<Drawn, "bounds" | "matrix" | "width" | "height">): Dimension[] {
  const [lo, hi] = bounds;
  const corner = (n: number): Vec3 => [n & 1 ? hi[0] : lo[0], n & 2 ? hi[1] : lo[1], n & 4 ? hi[2] : lo[2]];
  const screen = (p: Vec3): Point | null => {
    const m = matrix,
      w = m[3] * p[0] + m[7] * p[1] + m[11] * p[2] + m[15];
    if (w <= 0) return null;
    const [x, y] = transformPoint(m, p);
    return [((x + 1) / 2) * width, ((1 - y) / 2) * height];
  };
  const corners = [0, 1, 2, 3, 4, 5, 6, 7].map(corner).map(screen);
  if (corners.some(one => !one)) return [];
  const seen = corners as Point[];
  const middle: Point = [seen.reduce((a, p) => a + p[0], 0) / 8, seen.reduce((a, p) => a + p[1], 0) / 8];
  const out: Dimension[] = [];
  for (const axis of [0, 1, 2] as const) {
    const length = hi[axis] - lo[axis];
    // The four edges along this axis, each by its two corners.
    const bit = 1 << axis;
    const edges = [0, 1, 2, 3, 4, 5, 6, 7].filter(n => !(n & bit)).map(n => [seen[n], seen[n | bit]] as [Point, Point]);
    const mid = ([a, b]: [Point, Point]): Point => [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2];
    const far = (edge: [Point, Point]) => Math.hypot(mid(edge)[0] - middle[0], mid(edge)[1] - middle[1]);
    // The outline's two edges are the farthest from the middle; of those,
    // the lower, and the left where both are as low.
    const [first, second] = [...edges].sort((a, b) => far(b) - far(a));
    const lower = (e: [Point, Point]) => mid(e)[1] - mid(e)[0] * 0.01;
    const edge = lower(first) >= lower(second) ? first : second;
    const [a, b] = edge,
      along = Math.hypot(b[0] - a[0], b[1] - a[1]);
    if (!(length > 0) || along < SHORTEST) continue;
    // Set off square to the edge, away from the box.
    let normal: Point = [-(b[1] - a[1]) / along, (b[0] - a[0]) / along];
    const m = mid(edge);
    if (normal[0] * (m[0] - middle[0]) + normal[1] * (m[1] - middle[1]) < 0) normal = [-normal[0], -normal[1]];
    const off = (p: Point, k: number): Point => [p[0] + normal[0] * k, p[1] + normal[1] * k];
    const from = off(a, OFFSET),
      to = off(b, OFFSET);
    // Text reads left to right, or from the bottom up.
    let angle = (Math.atan2(b[1] - a[1], b[0] - a[0]) * 180) / Math.PI;
    if (angle > 90) angle -= 180;
    if (angle <= -90) angle += 180;
    out.push({
      axis,
      length,
      from,
      to,
      witness: [
        [off(a, 3), off(a, OFFSET + OVERSHOOT)],
        [off(b, 3), off(b, OFFSET + OVERSHOOT)],
      ],
      text: lengthText(length),
      at: off(m, OFFSET),
      angle,
    });
  }
  return out;
}

// What the sidebar's view draws in 3D for an instance: a part, alone, as
// it stands on its own footprint, with what is fitted to it; or an
// assembly, the whole of its scene. A part drawn as a box has no frame of
// its own, and then it and what is fitted to it stand as they do in the
// scene, together. Null where the build made it no solid.
function ownScene(idx: Pick<PF.Index, "scenes">, path: string): {scene: Scene; items: SceneItem[]} | null {
  for (const scene of idx.scenes?.values() || []) {
    if (scene.assembly === path) return {scene, items: scene.items};
    const items = scene.items.filter(item => item.kind === "part" && item.instance === path);
    if (items.length && items.every(item => item.own))
      return {scene, items: items.map(item => ({...item, transform: item.own || item.transform}))};
    if (items.length) return {scene, items};
  }
  return null;
}

// A selection or a follow made elsewhere is drawn the next time the view
// is rendered, which the shell does on every change.

export type {Dimension, Drawn};
export {
  render,
  available,
  zoomBy,
  fitView as fit,
  look,
  CAMERAS,
  type CameraName,
  locate,
  viewport,
  ownScene,
  measure,
  boundsOf,
  decode,
  multiply,
  perspective,
  lookAt,
  camera,
  viewProjection,
  fit as fitCamera,
  orbit,
  pan,
  zoom,
  idColour,
  idOf,
  looks,
  featureEdges,
  transformPoint,
  PRESETS,
};
