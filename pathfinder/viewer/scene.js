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
const PFScene = (() => {
  // --- Pure: decoding, cameras and colours, tested without a browser -------

  // A base64 array of little-endian numbers, as the build writes them.
  function decode(text, Type) {
    let bytes;
    if (typeof atob === "function") {
      const raw = atob(text);
      bytes = new Uint8Array(raw.length);
      for (let i = 0; i < raw.length; i++) bytes[i] = raw.charCodeAt(i);
    } else bytes = new Uint8Array(Buffer.from(text, "base64"));
    return new Type(bytes.buffer, bytes.byteOffset, bytes.byteLength / Type.BYTES_PER_ELEMENT);
  }

  // 4 by 4 matrices, column-major, as WebGL takes them.
  function multiply(a, b) {
    const out = new Array(16);
    for (let c = 0; c < 4; c++) for (let r = 0; r < 4; r++)
      out[c * 4 + r] = a[r] * b[c * 4] + a[4 + r] * b[c * 4 + 1] + a[8 + r] * b[c * 4 + 2] + a[12 + r] * b[c * 4 + 3];
    return out;
  }
  function perspective(fovy, aspect, near, far) {
    const f = 1 / Math.tan(fovy / 2), d = near - far;
    return [f / aspect, 0, 0, 0, 0, f, 0, 0, 0, 0, (far + near) / d, -1, 0, 0, 2 * far * near / d, 0];
  }
  const sub = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
  const add = (a, b) => [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
  const scale = (a, k) => [a[0] * k, a[1] * k, a[2] * k];
  const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
  const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
  const unit = a => { const l = Math.hypot(...a) || 1; return scale(a, 1 / l); };
  function lookAt(eye, target, up) {
    const z = unit(sub(eye, target)), x = unit(cross(up, z)), y = cross(z, x);
    return [x[0], y[0], z[0], 0, x[1], y[1], z[1], 0, x[2], y[2], z[2], 0, -dot(x, eye), -dot(y, eye), -dot(z, eye), 1];
  }
  const transformPoint = (m, [x, y, z]) => {
    const w = m[3] * x + m[7] * y + m[11] * z + m[15];
    return [(m[0] * x + m[4] * y + m[8] * z + m[12]) / w, (m[1] * x + m[5] * y + m[9] * z + m[13]) / w,
      (m[2] * x + m[6] * y + m[10] * z + m[14]) / w];
  };

  // The camera orbits a target: `yaw` turns about the scene's z (up),
  // `pitch` raises it, from -90° (from below) to 90° (from above), and
  // `distance` is how far it stands. Its up is its own, so it never
  // turns over at the poles.
  const FOV = 30 * Math.PI / 180;
  function camera({target, distance, yaw, pitch}) {
    const cp = Math.cos(pitch), sp = Math.sin(pitch), cy = Math.cos(yaw), sy = Math.sin(yaw);
    const eye = add(target, scale([cp * cy, cp * sy, sp], distance));
    const up = [-sp * cy, -sp * sy, cp];
    const forward = unit(sub(target, eye)), right = unit(cross(forward, up));
    return {eye, up, right, forward};
  }
  // The matrix from the scene to the screen, for a view `aspect` wide.
  function viewProjection(state, aspect, radius) {
    const {eye, up} = camera(state);
    const near = Math.max(state.distance / 100, 0.01), far = state.distance + 4 * Math.max(radius, 1);
    return multiply(perspective(FOV, aspect, near, far), lookAt(eye, state.target, up));
  }
  // The middle and the half-diagonal of the box `bounds` gives.
  function sphere(bounds) {
    const [lo, hi] = bounds;
    return {centre: scale(add(lo, hi), .5), radius: Math.max(Math.hypot(...sub(hi, lo)) / 2, 1)};
  }
  // The views a reader asks for by name. Top reads the board as the Layout
  // does, its top edge up; bottom turns it over about its up-down axis, as
  // the Layout's back does; the rest stands off its front edge, raised.
  const PRESETS = {
    top: {yaw: -Math.PI / 2, pitch: Math.PI / 2},
    bottom: {yaw: Math.PI / 2, pitch: -Math.PI / 2},
    reset: {yaw: -Math.PI / 2 - 0.45, pitch: 0.62},
  };
  // A camera that shows the whole scene, from where `preset` looks.
  function fit(bounds, aspect, preset = PRESETS.reset) {
    const {centre, radius} = sphere(bounds);
    const half = Math.min(FOV / 2, Math.atan(Math.tan(FOV / 2) * aspect));
    return {target: centre, distance: radius / Math.sin(half) * .86, yaw: preset.yaw, pitch: preset.pitch};
  }
  const PITCH = Math.PI / 2;
  function orbit(state, dx, dy) {
    return {...state, yaw: state.yaw - dx * .008, pitch: Math.max(-PITCH, Math.min(PITCH, state.pitch + dy * .008))};
  }
  // Moving the scene with the pointer: `dx` and `dy` in pixels of a view
  // `height` pixels tall.
  function pan(state, dx, dy, height) {
    const {right, up} = camera(state), k = 2 * state.distance * Math.tan(FOV / 2) / Math.max(height, 1);
    return {...state, target: add(state.target, add(scale(right, -dx * k), scale(up, dy * k)))};
  }
  // Zooming by `factor` towards the point under (nx, ny), in -1..1 across
  // the view: that point stays where it is.
  function zoom(state, factor, nx = 0, ny = 0, aspect = 1) {
    const {right, up} = camera(state);
    const h = state.distance * Math.tan(FOV / 2), w = h * aspect;
    const towards = add(scale(right, nx * w), scale(up, ny * h));
    return {...state, distance: state.distance * factor, target: add(state.target, scale(towards, 1 - factor))};
  }

  // An item's number as a colour of the picking pass, and back: 0 is
  // nothing.
  const idColour = id => [(id & 255) / 255, ((id >> 8) & 255) / 255, ((id >> 16) & 255) / 255, 1];
  const idOf = (r, g, b) => r | (g << 8) | (b << 16);

  // How each item is drawn, from the shell's state: lit in the followed
  // node's ink when it is copper on a followed node, marked when it is a
  // part selected, and stepped back when something is followed and it is
  // not on it. `within(path, scope)` says whether a part is in what is
  // selected, so selecting a module marks every part of it.
  function looks(scene, {followed = new Set(), selected = null, hovered = -1, within = (a, b) => a === b}) {
    const following = followed.size > 0;
    return scene.items.map((item, n) => {
      const lit = item.kind === "copper" && item.node && followed.has(item.node);
      const marked = !!(selected && item.instance && within(item.instance, selected));
      return {lit, marked, hovered: n === hovered, back: following && !lit ? (marked ? .45 : .78) : 0};
    });
  }

  // The edges where a solid turns sharply, or ends: what a line drawing of
  // it would draw. Faces are matched by where their corners are, since a
  // mesh with flat normals repeats its corners for each face.
  function featureEdges(positions, indices, threshold = Math.cos(28 * Math.PI / 180)) {
    const key = i => `${Math.round(positions[3 * i] * 1e4)},${Math.round(positions[3 * i + 1] * 1e4)},${Math.round(positions[3 * i + 2] * 1e4)}`;
    const ids = new Map(), corner = new Uint32Array(positions.length / 3);
    for (let i = 0; i < corner.length; i++) {
      const k = key(i);
      if (!ids.has(k)) ids.set(k, i);
      corner[i] = ids.get(k);
    }
    const p = i => [positions[3 * i], positions[3 * i + 1], positions[3 * i + 2]];
    const edges = new Map();
    for (let t = 0; t < indices.length; t += 3) {
      const [a, b, c] = [corner[indices[t]], corner[indices[t + 1]], corner[indices[t + 2]]];
      if (a === b || b === c || a === c) continue;
      const normal = unit(cross(sub(p(b), p(a)), sub(p(c), p(a))));
      for (const [u, v] of [[a, b], [b, c], [c, a]]) {
        const k = u < v ? `${u}|${v}` : `${v}|${u}`;
        if (!edges.has(k)) edges.set(k, {u, v, normals: []});
        edges.get(k).normals.push(normal);
      }
    }
    const out = [];
    for (const {u, v, normals} of edges.values()) {
      const sharp = normals.length === 1 || normals.some((one, i) => normals.slice(i + 1).some(other => dot(one, other) < threshold));
      if (sharp) out.push(...p(u), ...p(v));
    }
    return new Float32Array(out);
  }

  // A colour of the page, as the stylesheet sets it, in 0..1.
  function cssColour(name, fallback = [0, 0, 0]) {
    if (typeof document === "undefined") return fallback;
    const value = getComputedStyle(document.documentElement).getPropertyValue(name).trim();
    const hex = value.match(/^#([0-9a-f]{6})$/i);
    if (hex) return [0, 2, 4].map(i => parseInt(hex[1].slice(i, i + 2), 16) / 255);
    const rgb = value.match(/rgba?\(([^)]+)\)/);
    return rgb ? rgb[1].split(",").slice(0, 3).map(part => parseFloat(part) / 255) : fallback;
  }
  const mix = (a, b, t) => [0, 1, 2].map(i => a[i] * (1 - t) + b[i] * t);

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
  const IDENTITY = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];

  let gl = null, program = null, uniforms = null, failed = null;
  let shown = null;        // {scene, gpu, ctx}
  const gpus = new WeakMap();
  const cameras = new Map();  // the reader's camera, by assembly
  let picking = null, pickStale = true, frame = 0, hovered = -1;

  function context(canvas) {
    if (gl || failed) return gl;
    gl = canvas.getContext("webgl2", {antialias: true, preserveDrawingBuffer: false});
    if (!gl) { failed = "This browser offers no WebGL2, which the 3D view is drawn with."; return null; }
    const compile = (type, source) => {
      const shader = gl.createShader(type);
      gl.shaderSource(shader, source); gl.compileShader(shader);
      if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(shader));
      return shader;
    };
    program = gl.createProgram();
    gl.attachShader(program, compile(gl.VERTEX_SHADER, VERTEX));
    gl.attachShader(program, compile(gl.FRAGMENT_SHADER, FRAGMENT));
    gl.bindAttribLocation(program, 0, "position"); gl.bindAttribLocation(program, 1, "normal");
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) { failed = gl.getProgramInfoLog(program); gl = null; return null; }
    uniforms = Object.fromEntries(["viewProjection", "model", "colour", "light", "shade"].map(name => [name, gl.getUniformLocation(program, name)]));
    canvas.addEventListener("webglcontextlost", event => { event.preventDefault(); gl = null; failed = "The 3D view lost its drawing context; open it again."; });
    return gl;
  }
  // A scene's meshes on the GPU, made the first time it is shown.
  function upload(scene) {
    if (gpus.has(scene)) return gpus.get(scene);
    const meshes = scene.meshes.map(mesh => {
      const positions = decode(mesh.positions, Float32Array), normals = decode(mesh.normals, Float32Array);
      const indices = decode(mesh.indices, Uint32Array);
      const vao = gl.createVertexArray(), buffers = [gl.createBuffer(), gl.createBuffer(), gl.createBuffer()];
      gl.bindVertexArray(vao);
      for (const [slot, data] of [[0, positions], [1, normals]]) {
        gl.bindBuffer(gl.ARRAY_BUFFER, buffers[slot]);
        gl.bufferData(gl.ARRAY_BUFFER, data, gl.STATIC_DRAW);
        gl.enableVertexAttribArray(slot);
        gl.vertexAttribPointer(slot, 3, gl.FLOAT, false, 0, 0);
      }
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, buffers[2]);
      gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, indices, gl.STATIC_DRAW);
      gl.bindVertexArray(null);
      const lo = [Infinity, Infinity, Infinity], hi = [-Infinity, -Infinity, -Infinity];
      for (let i = 0; i < positions.length; i += 3) for (let k = 0; k < 3; k++) {
        lo[k] = Math.min(lo[k], positions[i + k]); hi[k] = Math.max(hi[k], positions[i + k]);
      }
      return {vao, buffers, count: indices.length, colour: mesh.color, positions, indices, box: [lo, hi], edges: null};
    });
    const gpu = {meshes};
    gpus.set(scene, gpu);
    return gpu;
  }
  function release(scene) {
    const gpu = gpus.get(scene);
    if (!gpu || !gl) return;
    for (const mesh of gpu.meshes) {
      gl.deleteVertexArray(mesh.vao);
      for (const buffer of mesh.buffers) gl.deleteBuffer(buffer);
      if (mesh.edges) { gl.deleteVertexArray(mesh.edges.vao); gl.deleteBuffer(mesh.edges.buffer); }
    }
    gpus.delete(scene);
  }
  // The feature edges of a mesh as lines on the GPU, made when first drawn.
  function edgesOf(mesh) {
    if (mesh.edges) return mesh.edges;
    const lines = featureEdges(mesh.positions, mesh.indices);
    const vao = gl.createVertexArray(), buffer = gl.createBuffer();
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

  const stageOf = () => document.getElementById("scene");
  // The canvas at the size it is shown, in device pixels.
  function size(canvas) {
    const ratio = window.devicePixelRatio || 1;
    const width = Math.max(1, Math.round(canvas.clientWidth * ratio)), height = Math.max(1, Math.round(canvas.clientHeight * ratio));
    if (canvas.width !== width || canvas.height !== height) { canvas.width = width; canvas.height = height; pickStale = true; }
    return [width, height];
  }
  function cameraOf(scene) {
    if (!cameras.has(scene.assembly)) {
      const canvas = stageOf();
      cameras.set(scene.assembly, fit(scene.bounds, canvas.clientWidth / Math.max(canvas.clientHeight, 1)));
    }
    return cameras.get(scene.assembly);
  }
  function setCamera(next) {
    if (!shown) return;
    cameras.set(shown.scene.assembly, next);
    pickStale = true;
    request();
  }
  function request() {
    if (frame) return;
    frame = requestAnimationFrame(() => { frame = 0; draw(); });
  }

  // The state each item is drawn in, from the shell's.
  function state() {
    const ctx = shown.ctx, idx = ctx.merged;
    const selected = ctx.selected.kind === "instances" && ctx.selected.id !== shown.scene.assembly ? ctx.selected.id
      : ctx.selected.kind === "ports" ? idx.ports.get(ctx.selected.id)?.instance || null : null;
    return looks(shown.scene, {followed: PF.followedNodes(idx, ctx.highlight), selected, hovered, within: PF.within});
  }
  function draw() {
    if (!shown || !gl) return;
    const canvas = stageOf(), [width, height] = size(canvas), scene = shown.scene, gpu = shown.gpu;
    const view = cameraOf(scene), radius = sphere(scene.bounds).radius;
    const matrix = viewProjection(view, width / height, radius);
    const ground = cssColour("--paper"), followed = cssColour("--run", [.85, .95, .29]);
    const selectedInk = cssColour("--ink-strong", [1, 1, 1]), hoverInk = cssColour("--ink", [.93, .93, .93]);
    const edgeInk = cssColour("--frame", [.6, .6, .6]);
    const {right, up, forward} = camera(view);
    const light = unit(add(scale(forward, -1), add(scale(up, .55), scale(right, -.35))));
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.viewport(0, 0, width, height);
    gl.clearColor(...ground, 1);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    gl.enable(gl.DEPTH_TEST); gl.disable(gl.CULL_FACE); gl.disable(gl.BLEND);
    gl.useProgram(program);
    gl.uniformMatrix4fv(uniforms.viewProjection, false, matrix);
    gl.uniform3fv(uniforms.light, light);
    const styles = state();
    // The body first, pushed back a little so what lies on it never fights
    // it for depth.
    const order = scene.items.map((item, n) => n).sort((a, b) => (scene.items[a].kind === "body" ? 0 : 1) - (scene.items[b].kind === "body" ? 0 : 1));
    for (const n of order) {
      const item = scene.items[n], look = styles[n];
      gl.uniformMatrix4fv(uniforms.model, false, item.transform);
      if (item.kind === "body") { gl.enable(gl.POLYGON_OFFSET_FILL); gl.polygonOffset(2, 2); } else gl.disable(gl.POLYGON_OFFSET_FILL);
      for (const m of item.meshes) {
        const mesh = gpu.meshes[m];
        let colour = mesh.colour.slice(0, 3);
        if (look.lit) colour = followed;
        else {
          if (look.marked) colour = mix(colour, selectedInk, .3);
          if (look.hovered) colour = mix(colour, hoverInk, .25);
          if (look.back) colour = mix(colour, ground, look.back);
        }
        gl.uniform4f(uniforms.colour, ...colour, 1);
        gl.uniform1f(uniforms.shade, 1);
        gl.bindVertexArray(mesh.vao);
        gl.drawElements(gl.TRIANGLES, mesh.count, gl.UNSIGNED_INT, 0);
      }
    }
    gl.disable(gl.POLYGON_OFFSET_FILL);
    // The body's edges as hairlines, so a dark board reads on a dark ground;
    // then each marked part's, over everything, in the ink of selection.
    gl.uniform1f(uniforms.shade, 0);
    const lines = (n, ink) => {
      const item = scene.items[n];
      gl.uniformMatrix4fv(uniforms.model, false, item.transform);
      gl.uniform4f(uniforms.colour, ...ink, 1);
      for (const m of item.meshes) {
        const edges = edgesOf(gpu.meshes[m]);
        gl.bindVertexArray(edges.vao);
        gl.drawArrays(gl.LINES, 0, edges.count);
      }
    };
    scene.items.forEach((item, n) => { if (item.kind === "body") lines(n, edgeInk); });
    gl.disable(gl.DEPTH_TEST);
    styles.forEach((look, n) => { if (look.marked) lines(n, selectedInk); });
    gl.enable(gl.DEPTH_TEST);
    gl.bindVertexArray(null);
    shown.matrix = matrix;
    const canvasData = canvas.dataset;
    canvasData.drawn = String(Number(canvasData.drawn || 0) + 1);
  }
  // The picking pass: each item in the colour of its number, the body and
  // the marking in the colour of nothing, so a part is not picked through
  // the board. Drawn again only when the camera or the size has changed.
  function pickPass() {
    const canvas = stageOf(), [width, height] = size(canvas);
    if (!picking || picking.width !== width || picking.height !== height) {
      if (picking) { gl.deleteFramebuffer(picking.buffer); gl.deleteTexture(picking.colour); gl.deleteRenderbuffer(picking.depth); }
      const buffer = gl.createFramebuffer(), colour = gl.createTexture(), depthBuffer = gl.createRenderbuffer();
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
      const scene = shown.scene, view = cameraOf(scene);
      gl.viewport(0, 0, width, height);
      gl.clearColor(0, 0, 0, 1);
      gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
      gl.enable(gl.DEPTH_TEST); gl.disable(gl.BLEND);
      gl.useProgram(program);
      gl.uniformMatrix4fv(uniforms.viewProjection, false, viewProjection(view, width / height, sphere(scene.bounds).radius));
      gl.uniform1f(uniforms.shade, 0);
      scene.items.forEach((item, n) => {
        const choosable = item.kind === "part" || (item.kind === "copper" && item.node);
        if (item.kind === "body") { gl.enable(gl.POLYGON_OFFSET_FILL); gl.polygonOffset(2, 2); } else gl.disable(gl.POLYGON_OFFSET_FILL);
        gl.uniformMatrix4fv(uniforms.model, false, item.transform);
        gl.uniform4f(uniforms.colour, ...idColour(choosable ? n + 1 : 0));
        for (const m of item.meshes) {
          gl.bindVertexArray(shown.gpu.meshes[m].vao);
          gl.drawElements(gl.TRIANGLES, shown.gpu.meshes[m].count, gl.UNSIGNED_INT, 0);
        }
      });
      gl.disable(gl.POLYGON_OFFSET_FILL);
      gl.bindVertexArray(null);
      pickStale = false;
    }
  }
  // The item under a point of the screen, by its number, or -1.
  function pickAt(clientX, clientY) {
    if (!shown || !gl) return -1;
    pickPass();
    const canvas = stageOf(), box = canvas.getBoundingClientRect();
    const x = Math.floor((clientX - box.left) / box.width * picking.width);
    const y = Math.floor((1 - (clientY - box.top) / box.height) * picking.height);
    if (x < 0 || y < 0 || x >= picking.width || y >= picking.height) return -1;
    const pixel = new Uint8Array(4);
    gl.readPixels(x, y, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, pixel);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    return idOf(pixel[0], pixel[1], pixel[2]) - 1;
  }

  // --- The view ------------------------------------------------------------

  const available = (idx, scope) => !!idx.scenes?.has(scope);

  function render(ctx, ticket) {
    const {$} = PFUI;
    const canvas = stageOf(), scene = ctx.merged.scenes.get(ctx.scope);
    hovered = -1;
    if (!scene) { shown = null; ctx.finish(ticket, {view: "scene", provider: "none"}); return; }
    let ready = null;
    try { ready = context(canvas); } catch (error) { failed = String(error.message || error); }
    if (!ready) {
      const note = $("view-note");
      note.replaceChildren(PFUI.el("h2", "No 3D here"), PFUI.el("p", failed));
      note.hidden = false;
      shown = null;
      ctx.finish(ticket, {view: "scene", provider: "unavailable"});
      return;
    }
    const fresh = !shown || shown.scene !== scene;
    // A scene built again replaces the one before it, whose buffers go.
    if (shown && fresh && shown.scene.assembly === scene.assembly) release(shown.scene);
    shown = {scene, gpu: upload(scene), ctx};
    if (fresh) pickStale = true;
    canvas.setAttribute("aria-label", `3D scene of ${ctx.scope}`);
    canvas.dataset.scope = scene.assembly;
    controls(ctx, scene);
    // A frame now, so what was chosen elsewhere is seen at once.
    draw();
    ctx.finish(ticket, {view: "scene", provider: "scene", items: String(scene.items.length)});
  }

  // Fit, the three named views, and the scene's notes, tucked into a corner.
  function controls(ctx, scene) {
    const {$, el, button} = PFUI;
    const card = $("view-controls");
    const row = el("div", undefined, "view-controls-switch");
    row.setAttribute("role", "group"); row.setAttribute("aria-label", "Camera");
    for (const [name, label, title] of [["top", "Top", "Look down on the front"], ["bottom", "Bottom", "Turn it over and look at the back"],
      ["reset", "Reset", "Stand off the front edge, raised"]]) {
      const choice = button(label, () => preset(name), "view-controls-choice");
      choice.dataset.sceneControl = name; choice.title = title;
      row.appendChild(choice);
    }
    card.replaceChildren(row);
    card.hidden = false;
    const notes = $("view-notes");
    if (scene.notes?.length) {
      const details = el("details"), summary = el("summary", `${scene.notes.length} note${scene.notes.length === 1 ? "" : "s"} on this scene`);
      const list = el("ul");
      list.append(...scene.notes.map(note => el("li", note)));
      details.append(summary, list);
      notes.replaceChildren(details);
      notes.hidden = false;
    }
  }
  function preset(name) {
    if (!shown) return;
    const canvas = stageOf();
    setCamera(fit(shown.scene.bounds, canvas.clientWidth / Math.max(canvas.clientHeight, 1), PRESETS[name]));
  }
  // The toolbar's zoom and fit act on the camera while this view is shown.
  function zoomBy(factor) { if (shown) setCamera(zoom(cameraOf(shown.scene), factor)); }
  function fitView() {
    if (!shown) return;
    const canvas = stageOf(), view = cameraOf(shown.scene);
    setCamera(fit(shown.scene.bounds, canvas.clientWidth / Math.max(canvas.clientHeight, 1), view));
  }
  // Where an item stands on the screen: the middle of its box, in client
  // pixels. What a reader is pointed to, and what a test clicks.
  function locate({instance, node}) {
    if (!shown || !shown.matrix) return null;
    const canvas = stageOf(), box = canvas.getBoundingClientRect();
    const n = shown.scene.items.findIndex(item => (instance && item.instance === instance) || (node && item.node === node && item.kind === "copper"));
    if (n < 0) return null;
    const item = shown.scene.items[n];
    const [lo, hi] = shown.gpu.meshes[item.meshes[0]].box;
    const middle = transformPoint(item.transform, scale(add(lo, hi), .5));
    const [x, y] = transformPoint(shown.matrix, middle);
    return {x: box.left + (x + 1) / 2 * box.width, y: box.top + (1 - y) / 2 * box.height, item: n};
  }

  // What a pick does: a part selects its instance, copper follows its node,
  // anything else clears the selection.
  function act(n) {
    const ctx = shown.ctx, item = shown.scene.items[n];
    if (!item) { ctx.clearSelection(); return; }
    if (item.kind === "part" && item.instance) ctx.pick("instances", item.instance);
    else if (item.node) { const net = PF.netOfNode(ctx.merged, item.node); if (net) ctx.followNet(net); }
  }
  function say(event, n) {
    const tip = document.getElementById("view-tip");
    if (!tip) return;
    const item = shown?.scene.items[n];
    if (!item) { tip.hidden = true; return; }
    const ctx = shown.ctx, idx = ctx.merged;
    const below = path => path.startsWith(shown.scene.assembly + "/") ? path.slice(shown.scene.assembly.length + 1) : path;
    const lines = item.kind === "part"
      ? [below(item.instance), idx.instances.get(item.instance)?.type || "Part"]
      : [(() => { const net = PF.netOfNode(idx, item.node); return net ? ctx.netLabel(net) : item.node; })(), `Copper${item.layer ? ` · ${item.layer}` : ""}`];
    tip.replaceChildren(...lines.filter(Boolean).map((line, i) => PFUI.el("div", line, i ? "view-tip-line" : "view-tip-title")));
    tip.dataset.kind = item.kind;
    tip.hidden = false;
    const drawing = tip.parentElement.getBoundingClientRect();
    tip.style.left = `${Math.min(event.clientX - drawing.left + 14, drawing.width - tip.offsetWidth - 8)}px`;
    tip.style.top = `${Math.min(event.clientY - drawing.top + 16, drawing.height - tip.offsetHeight - 8)}px`;
  }

  // The pointer: a drag turns the scene about its middle, a drag with the
  // right or middle button, or with shift, moves it, and the wheel zooms
  // about the pointer. A press that does not move is a click. On a touch
  // screen one finger turns and two pinch and move.
  if (typeof document !== "undefined" && document.getElementById("scene")) {
    const canvas = document.getElementById("scene");
    const pointers = new Map();
    let drag = null, hovering = null;
    const aspect = () => canvas.clientWidth / Math.max(canvas.clientHeight, 1);
    canvas.addEventListener("contextmenu", event => event.preventDefault());
    canvas.addEventListener("pointerdown", event => {
      if (!shown) return;
      canvas.focus({preventScroll: true});
      pointers.set(event.pointerId, {x: event.clientX, y: event.clientY});
      try { canvas.setPointerCapture(event.pointerId); } catch (_) { /* The pointer may already be gone. */ }
      if (pointers.size === 1) drag = {x: event.clientX, y: event.clientY, moved: false,
        pan: event.button === 1 || event.button === 2 || event.shiftKey, button: event.button};
      else drag = {...drag, moved: true, pinch: null};
      if (event.button === 1) event.preventDefault();
    });
    canvas.addEventListener("pointermove", event => {
      if (!shown) return;
      if (!pointers.has(event.pointerId)) {
        // Hovering: what is under the pointer is lifted and said, once a
        // frame however fast the pointer moves.
        if (!hovering) requestAnimationFrame(() => {
          const last = hovering; hovering = null;
          if (!shown || !last) return;
          const n = pickAt(last.clientX, last.clientY);
          if (n !== hovered) { hovered = n; request(); }
          say(last, n);
        });
        hovering = event;
        return;
      }
      const last = pointers.get(event.pointerId);
      const dx = event.clientX - last.x, dy = event.clientY - last.y;
      pointers.set(event.pointerId, {x: event.clientX, y: event.clientY});
      if (!drag) return;
      if (!drag.moved && Math.hypot(event.clientX - drag.x, event.clientY - drag.y) < 4) return;
      drag.moved = true;
      document.getElementById("view-tip").hidden = true;
      const view = cameraOf(shown.scene);
      if (pointers.size === 2) {
        const [a, b] = [...pointers.values()];
        const spread = Math.hypot(a.x - b.x, a.y - b.y), middle = {x: (a.x + b.x) / 2, y: (a.y + b.y) / 2};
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
    const release = event => {
      if (!pointers.has(event.pointerId)) return;
      pointers.delete(event.pointerId);
      if (pointers.size) return;
      const was = drag; drag = null;
      if (event.type === "pointerup" && was && !was.moved && was.button === 0 && shown) act(pickAt(event.clientX, event.clientY));
    };
    canvas.addEventListener("pointerup", release);
    canvas.addEventListener("pointercancel", release);
    canvas.addEventListener("pointerleave", () => {
      if (pointers.size) return;
      document.getElementById("view-tip").hidden = true;
      if (hovered !== -1) { hovered = -1; request(); }
    });
    canvas.addEventListener("wheel", event => {
      if (!shown || !event.deltaY) return;
      event.preventDefault();
      const box = canvas.getBoundingClientRect(), unitSize = event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? box.height : 1;
      const nx = (event.clientX - box.left) / box.width * 2 - 1, ny = 1 - (event.clientY - box.top) / box.height * 2;
      setCamera(zoom(cameraOf(shown.scene), Math.exp(event.deltaY * unitSize * .0015), nx, ny, aspect()));
    }, {passive: false});
    // The keys turn it, as a drag does, and zoom it.
    canvas.addEventListener("keydown", event => {
      if (!shown) return;
      const view = cameraOf(shown.scene), step = event.shiftKey ? 40 : 12;
      const turns = {ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step]};
      if (turns[event.key]) { event.preventDefault(); setCamera(orbit(view, ...turns[event.key])); }
      else if (event.key === "+" || event.key === "=") setCamera(zoom(view, 1 / 1.25));
      else if (event.key === "-") setCamera(zoom(view, 1.25));
    });
    // A new size or a new theme is a new frame.
    new ResizeObserver(() => { pickStale = true; if (shown && !canvas.hidden) request(); }).observe(canvas);
    new MutationObserver(() => { if (shown && !canvas.hidden) request(); })
      .observe(document.documentElement, {attributes: true, attributeFilter: ["data-theme"]});
  }

  // A selection or a follow made elsewhere is drawn the next time the view
  // is rendered, which the shell does on every change.
  return {render, available, zoomBy, fit: fitView, locate, decode, multiply, perspective, lookAt, camera, viewProjection, fitCamera: fit,
    orbit, pan, zoom, idColour, idOf, looks, featureEdges, transformPoint, PRESETS};
})();
if (typeof module !== "undefined") module.exports = PFScene;
