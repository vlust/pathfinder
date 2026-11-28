/* The mechanism: a side view of the machine's bodies, drawn to scale and
 * moving with the plant.
 *
 * It answers the Layout question for a scope a mechanism stands in: where
 * its parts are, now. Everything it draws is read from a simulation build's
 * `view.json`: each mechanical part's kind (`ground`, `body`, `pivot`,
 * `actuator`, `sensor`), its frames with the mount each is on, where the
 * compile's solve put every frame at the start, and the slots each frame's
 * `x`, `y` and `phi` are written to while the plant runs. The ground is its
 * frames joined down to the floor, a body its frames joined in outline, a
 * pivot a pin, a cylinder a barrel from its cap eye and a rod from its rod
 * eye, the payload a block on its eye.
 *
 * Why this lives here and not in `pf build`'s page: the start pose is
 * derived, a solve over the pivots' drawn angles and any stroke a run
 * states, and only the simulation compile does that solve. A build has the
 * geometry of each body but not where the bodies are, so a page opened from
 * a file has no mechanism to draw, and the Layout of such a scope says what
 * it is missing. Served by a run's gateway, the page has the run's tables
 * and draws it, still or moving.
 *
 * The drawing is built once per sheet, and again for a click that changes
 * what is selected, from what the bus reads at that moment, so nothing on
 * it jumps. Each frame of the stream moves what is drawn (points, ends of
 * lines, places of labels) and rebuilds nothing, so it keeps up with the
 * stream's rate however long the run.
 */
const PFMechanism = (() => {
  const within = (path, scope) => path === scope || String(path).startsWith(scope + "/");
  const DRAWN = ["ground", "body", "pivot", "actuator", "sensor"];
  // The mechanism parts in a scope, in path order.
  function partsIn(view, scope) {
    return Object.entries(view?.mechanism || {}).filter(([path, part]) => within(path, scope) && DRAWN.includes(part.kind))
      .sort(([a], [b]) => a.localeCompare(b));
  }
  // A scope has a mechanism to draw where something in it is fixed to the
  // ground or is a body, and the run says where it starts.
  const has = (view, scope) => partsIn(view, scope).some(([, part]) =>
    ["ground", "body"].includes(part.kind) && Object.values(part.frames || {}).some(frame => frame.start || frame.at));
  // Where a scope's mechanism stands directly in it: its ground is a child.
  const grounded = (view, scope) => partsIn(view, scope).some(([path, part]) =>
    part.kind === "ground" && path.slice(scope.length + 1).indexOf("/") < 0);

  // Every frame's place in the world, by its port: what the bus reads, or
  // where the solve put it while the bus has nothing yet. A ground's frames
  // are where its sheet states them.
  function places(view, scope, read) {
    const at = new Map();
    for (const [, part] of partsIn(view, scope)) for (const frame of Object.values(part.frames || {})) {
      const values = view.ports?.[frame.port]?.values || {};
      const live = ["x", "y", "phi"].map(name => values[name] ? read(values[name]) : NaN);
      const start = frame.start || (part.kind === "ground" && frame.at ? [...frame.at, 0] : null);
      const known = Number.isFinite(live[0]) && Number.isFinite(live[1]);
      const place = known ? {x: live[0], y: live[1], phi: Number.isFinite(live[2]) ? live[2] : start?.[2] ?? 0, live: true}
        : start ? {x: start[0], y: start[1], phi: start[2] ?? 0, live: false} : null;
      if (place) at.set(frame.port, place);
    }
    return at;
  }
  // The convex outline round a set of points, counter-clockwise.
  function hull(points) {
    const pts = [...points].sort((a, b) => a[0] - b[0] || a[1] - b[1]);
    if (pts.length < 3) return pts;
    const cross = (o, a, b) => (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
    const lower = [], upper = [];
    for (const p of pts) { while (lower.length >= 2 && cross(lower.at(-2), lower.at(-1), p) <= 0) lower.pop(); lower.push(p); }
    for (const p of [...pts].reverse()) { while (upper.length >= 2 && cross(upper.at(-2), upper.at(-1), p) <= 0) upper.pop(); upper.push(p); }
    return [...lower.slice(0, -1), ...upper.slice(0, -1)];
  }
  // A cylinder between its eyes, `a` the cap's and `b` the rod's, at
  // stroke `s` of a length `L0` retracted: the barrel from the cap eye, the
  // piston where the rod's far end is, the rod out to its eye. Retracted,
  // the piston stands a tenth of the retracted length off the cap eye; the
  // barrel is long enough for any stroke up to three quarters of it, which
  // is how a cylinder is built.
  function cylinder(a, b, s) {
    const L = Math.hypot(b.x - a.x, b.y - a.y) || 1e-9, u = [(b.x - a.x) / L, (b.y - a.y) / L];
    const L0 = Number.isFinite(s) ? Math.max(1e-3, L - s) : L;
    const rod = .9 * L0, barrel = Math.max(.85 * L0, L - rod + .02 * L0);
    const along = d => ({x: a.x + u[0] * d, y: a.y + u[1] * d});
    return {L, L0, u, barrelEnd: along(Math.min(barrel, L)), piston: along(L - rod)};
  }
  // What a scope's mechanism is, placed: everything the drawing needs, in
  // metres in the world, y up.
  function geometry(view, scope, read = () => NaN, pose = []) {
    const at = places(view, scope, read), point = port => at.get(port);
    const result = {grounds: [], bodies: [], pivots: [], actuators: [], sensors: []};
    for (const [path, part] of partsIn(view, scope)) {
      const frames = Object.entries(part.frames || {}).map(([name, frame]) => ({name, port: frame.port, ...point(frame.port)}))
        .filter(frame => Number.isFinite(frame.x));
      if (part.kind === "ground") result.grounds.push({path, frames});
      else if (part.kind === "body") result.bodies.push({path, frames, payload: Object.keys(part.frames || {}).length === 1,
        outline: hull(frames.map(frame => [frame.x, frame.y]))});
      else if (part.kind === "pivot" && frames.length) result.pivots.push({path, x: frames[0].x, y: frames[0].y, frames});
      else if (part.kind === "actuator" && frames.length === 2) {
        const stroke = view.instances?.[path]?.show?.stroke;
        const s = stroke ? read(stroke) : NaN;
        const stated = pose.find(one => one.instance === path && one.variable === "s");
        result.actuators.push({path, a: frames[0], b: frames[1], ...cylinder(frames[0], frames[1], Number.isFinite(s) ? s : stated?.value ?? NaN)});
      } else if (part.kind === "sensor" && frames.length) result.sensors.push({path, frames, class: part.class});
    }
    return result;
  }
  // The box the mechanism can reach: where it starts, widened by how far
  // its bodies reach from the ground, so it stays on the sheet as it moves.
  function bounds(geo) {
    const xs = [], ys = [];
    const add = p => { xs.push(p.x); ys.push(p.y); };
    for (const one of [...geo.grounds, ...geo.bodies]) one.frames.forEach(add);
    for (const one of geo.actuators) { add(one.a); add(one.b); }
    if (!xs.length) return {minX: -1, maxX: 1, minY: 0, maxY: 2, floor: 0};
    const floor = Math.min(0, ...ys);
    let [minX, maxX, minY, maxY] = [Math.min(...xs), Math.max(...xs), floor, Math.max(...ys)];
    const reach = Math.max(.5, .3 * Math.max(maxX - minX, maxY - minY));
    return {minX: minX - reach, maxX: maxX + reach, minY: floor - .15, maxY: maxY + reach, floor};
  }

  // --- The drawing ----------------------------------------------------------------
  let shown = null;
  const PAD = 60;
  function render(ctx, ticket) {
    const {svg, activate, localName, said} = PFUI;
    const canvas = PFUI.$("canvas");
    const view = PFLive.view, scope = ctx.scope;
    const start = geometry(view, scope, () => NaN, PFLive.report?.pose || []);
    const box = bounds(start), scale = Math.min(1100 / (box.maxX - box.minX), 680 / (box.maxY - box.minY));
    const X = x => PAD + (x - box.minX) * scale, Y = y => PAD + (box.maxY - y) * scale;
    const width = 2 * PAD + (box.maxX - box.minX) * scale + 260, height = 2 * PAD + (box.maxY - box.minY) * scale;
    canvas.replaceChildren();
    canvas.setAttribute("aria-label", `Mechanism of ${scope}`);
    // A part by its own name: a cylinder is C-1, whatever its sensor is tagged.
    const tag = path => localName(path);
    const chosen = path => ctx.selected.kind === "instances" && ctx.selected.id === path;
    const group = (path, kind) => {
      const one = svg("g", {"data-part": path, "data-mech": path, "data-mech-kind": kind, class: `mech ${kind} ${chosen(path) ? "selected" : ""}`});
      activate(one, () => ctx.pick("instances", path));
      one.appendChild(svg("title", {}, said(path, kind)));
      return one;
    };
    // The floor, hatched below, and each ground standing on it.
    const floor = svg("g", {class: "mech-floor"});
    floor.append(svg("path", {d: `M ${X(box.minX)} ${Y(box.floor)} H ${X(box.maxX)}`, class: "mech-floor-line"}));
    for (let x = box.minX; x < box.maxX; x += 30 / scale)
      floor.append(svg("path", {d: `M ${X(x)} ${Y(box.floor) + 12} l 12 -12`, class: "mech-hatch"}));
    canvas.appendChild(floor);
    const elements = {grounds: [], bodies: new Map(), pivots: new Map(), actuators: new Map(), sensors: new Map(), labels: []};
    for (const ground of start.grounds) {
      const g = group(ground.path, "ground");
      const points = hull([...ground.frames.map(f => [f.x, f.y]), ...ground.frames.map(f => [f.x - .12, box.floor]), ...ground.frames.map(f => [f.x + .12, box.floor])]);
      g.append(svg("polygon", {points: points.map(([x, y]) => `${X(x)},${Y(y)}`).join(" "), class: "mech-ground"}));
      for (const frame of ground.frames) g.append(svg("circle", {cx: X(frame.x), cy: Y(frame.y), r: 4, class: "mech-frame", "data-port-id": frame.port}));
      g.append(svg("text", {x: X(Math.min(...ground.frames.map(f => f.x))) - 10, y: Y(box.floor) - 8, "text-anchor": "end", class: "mech-name"}, tag(ground.path)));
      canvas.appendChild(g);
    }
    for (const body of start.bodies) {
      const g = group(body.path, body.payload ? "payload" : "body");
      const fill = svg(body.payload ? "rect" : "polygon", {class: body.payload ? "mech-payload" : "mech-body-fill"});
      const line = body.payload ? svg("path", {class: "mech-sling"}) : svg("polygon", {class: "mech-body-line"});
      g.append(fill, line);
      const dots = body.frames.map(frame => {
        const dot = svg("circle", {r: 3.5, class: "mech-frame", "data-port-id": frame.port});
        dot.appendChild(svg("title", {}, `${frame.port} · a mount: x, y, phi and the force on it`));
        g.append(dot); return dot;
      });
      const name = svg("text", {class: "mech-name", "text-anchor": "middle"}, tag(body.path));
      g.append(name);
      canvas.appendChild(g);
      elements.bodies.set(body.path, {fill, line, dots, name, payload: body.payload});
    }
    for (const one of start.actuators) {
      const g = group(one.path, "actuator");
      const barrel = svg("line", {class: "mech-barrel"}), rod = svg("line", {class: "mech-rod"});
      const piston = svg("line", {class: "mech-piston"});
      const eyes = [svg("circle", {r: 6, class: "mech-eye", "data-port-id": one.a.port}), svg("circle", {r: 6, class: "mech-eye", "data-port-id": one.b.port})];
      const arrow = svg("path", {class: "mech-force"}), arrowLabel = svg("text", {class: "mech-force-label", "text-anchor": "middle"});
      const name = svg("text", {class: "mech-name", "text-anchor": "middle"}, tag(one.path));
      g.append(rod, barrel, piston, ...eyes, arrow, arrowLabel, name);
      canvas.appendChild(g);
      elements.actuators.set(one.path, {barrel, rod, piston, eyes, arrow, arrowLabel, name});
    }
    for (const one of start.sensors) {
      const g = group(one.path, "sensor");
      const dial = svg("circle", {r: 9, class: "mech-sensor"}), needle = svg("path", {class: "mech-needle"});
      const name = svg("text", {class: "mech-name sensor", "text-anchor": "start"}, tag(one.path));
      g.append(dial, needle, name);
      canvas.appendChild(g);
      elements.sensors.set(one.path, {dial, needle, name});
    }
    for (const one of start.pivots) {
      const g = group(one.path, "pivot");
      const pin = svg("circle", {r: 7, class: "mech-pin"}), dot = svg("circle", {r: 2, class: "mech-pin-dot"});
      const name = svg("text", {class: "mech-name pivot", "text-anchor": "start"}, tag(one.path));
      g.append(pin, dot, name);
      canvas.appendChild(g);
      elements.pivots.set(one.path, {pin, dot, name});
    }
    // What an operator reads off the machine, at its side: each cylinder's
    // stroke and force, each joint's angle, each sensor's reading, where the
    // load is. Each value is a live slot, rewritten every frame.
    const card = svg("g", {class: "mech-readouts", transform: `translate(${width - 250},${PAD})`});
    const rows = [];
    const row = (label, slot, path) => { if (slot && PFLive.known(slot)) rows.push({label, slot, path}); };
    for (const one of start.actuators) { const show = view.instances?.[one.path]?.show || {}; row(`${tag(one.path)} stroke`, show.stroke, one.path); row(`${tag(one.path)} force`, show.force, one.path); }
    for (const one of start.pivots) row(`${tag(one.path)} angle`, view.instances?.[one.path]?.show?.angle, one.path);
    for (const one of start.sensors) row(`${tag(one.path)} reads`, view.instances?.[one.path]?.signals?.actual, one.path);
    for (const body of start.bodies.filter(one => one.payload)) {
      const pose = view.mechanism[body.path].pose || {};
      row(`${tag(body.path)} x`, pose.x, body.path); row(`${tag(body.path)} y`, pose.y, body.path);
    }
    card.append(svg("rect", {x: 0, y: 0, width: 236, height: 30 + rows.length * 18, class: "mech-card"}),
      svg("text", {x: 12, y: 19, class: "mech-card-head"}, "The machine, now"));
    rows.forEach((one, n) => {
      const line = svg("g", {class: `mech-reading ${chosen(one.path) ? "selected" : ""}`, "data-mech-reading": one.slot});
      line.append(svg("text", {x: 12, y: 40 + n * 18, class: "mech-key"}, one.label),
        svg("text", {x: 224, y: 40 + n * 18, "text-anchor": "end", class: "mech-value", "data-live-slot": one.slot}));
      activate(line, () => ctx.pick("instances", one.path));
      card.append(line);
    });
    canvas.appendChild(card);
    shown = {scope, view, X, Y, scale, elements, start, forces: 1};
    ctx.setLayout({width, height});
    apply(true);
    ctx.finish(ticket, {view: "layout", provider: "mechanism", availability: "ready"});
  }
  // A drawn segment from one place to another.
  const set = (node, attrs) => { for (const [k, v] of Object.entries(attrs)) node.setAttribute(k, typeof v === "number" ? v.toFixed(1) : v); };
  // The plant's state onto the drawing: attributes only.
  function apply(drawing = false) {
    const canvas = PFUI.$("canvas");
    if (!shown || (!drawing && (canvas.dataset.view !== "layout" || canvas.dataset.provider !== "mechanism"))) return;
    const {X, Y, elements} = shown;
    const running = Number(PFLive.value("sim/time")) > 0;
    const geo = geometry(shown.view, shown.scope, running ? PFLive.value : () => NaN, PFLive.report?.pose || []);
    for (const body of geo.bodies) {
      const drawn = elements.bodies.get(body.path);
      if (!drawn) continue;
      if (drawn.payload) {
        const eye = body.frames[0], size = 13;
        set(drawn.fill, {x: X(eye.x) - size, y: Y(eye.y) + 22, width: 2 * size, height: 2 * size});
        set(drawn.line, {d: `M ${X(eye.x).toFixed(1)} ${Y(eye.y).toFixed(1)} V ${(Y(eye.y) + 22).toFixed(1)}`});
        set(drawn.name, {x: X(eye.x), y: Y(eye.y) + 22 + 2 * size + 14});
      } else {
        const points = body.outline.map(([x, y]) => `${X(x).toFixed(1)},${Y(y).toFixed(1)}`).join(" ");
        set(drawn.fill, {points}); set(drawn.line, {points});
        const cx = body.outline.reduce((a, p) => a + p[0], 0) / body.outline.length, cy = body.outline.reduce((a, p) => a + p[1], 0) / body.outline.length;
        set(drawn.name, {x: X(cx), y: Y(cy) - 16});
      }
      body.frames.forEach((frame, n) => drawn.dots[n] && set(drawn.dots[n], {cx: X(frame.x), cy: Y(frame.y)}));
    }
    for (const one of geo.actuators) {
      const drawn = elements.actuators.get(one.path);
      if (!drawn) continue;
      set(drawn.barrel, {x1: X(one.a.x), y1: Y(one.a.y), x2: X(one.barrelEnd.x), y2: Y(one.barrelEnd.y)});
      set(drawn.rod, {x1: X(one.piston.x), y1: Y(one.piston.y), x2: X(one.b.x), y2: Y(one.b.y)});
      // The piston across the barrel.
      const n = [-one.u[1], one.u[0]], half = 7 / shown.scale;
      set(drawn.piston, {x1: X(one.piston.x + n[0] * half), y1: Y(one.piston.y + n[1] * half), x2: X(one.piston.x - n[0] * half), y2: Y(one.piston.y - n[1] * half)});
      set(drawn.eyes[0], {cx: X(one.a.x), cy: Y(one.a.y)}); set(drawn.eyes[1], {cx: X(one.b.x), cy: Y(one.b.y)});
      // Its name beside the barrel, off the side the body is not.
      const mid = {x: (one.a.x + one.barrelEnd.x) / 2, y: (one.a.y + one.barrelEnd.y) / 2}, off = 22 / shown.scale;
      set(drawn.name, {x: X(mid.x + n[0] * off), y: Y(mid.y + n[1] * off) + 4});
      // The force it puts on its rod eye, along the rod: out while it
      // pushes, in while it pulls, longer the harder.
      const slot = shown.view.instances?.[one.path]?.show?.force, F = slot ? PFLive.value(slot) : NaN;
      if (Number.isFinite(F) && running && Math.abs(F) > 1) {
        shown.forces = Math.max(shown.forces, Math.abs(F));
        const length = 14 + 46 * Math.abs(F) / shown.forces, way = Math.sign(F);
        const [ux, uy] = [one.u[0] * way, -one.u[1] * way], [bx, by] = [X(one.b.x) + ux * 9, Y(one.b.y) + uy * 9];
        const [tx, ty] = [bx + ux * length, by + uy * length], [px, py] = [-uy, ux];
        set(drawn.arrow, {d: `M ${bx.toFixed(1)} ${by.toFixed(1)} L ${tx.toFixed(1)} ${ty.toFixed(1)} M ${(tx - ux * 7 + px * 4).toFixed(1)} ${(ty - uy * 7 + py * 4).toFixed(1)} L ${tx.toFixed(1)} ${ty.toFixed(1)} L ${(tx - ux * 7 - px * 4).toFixed(1)} ${(ty - uy * 7 - py * 4).toFixed(1)}`});
        set(drawn.arrowLabel, {x: tx + ux * 10 + px * 12, y: ty + uy * 10 + py * 12 + 3});
        drawn.arrowLabel.textContent = PFLive.text(slot);
        drawn.arrow.removeAttribute("visibility"); drawn.arrowLabel.removeAttribute("visibility");
      } else { drawn.arrow.setAttribute("visibility", "hidden"); drawn.arrowLabel.setAttribute("visibility", "hidden"); }
    }
    for (const one of geo.pivots) {
      const drawn = elements.pivots.get(one.path);
      if (!drawn) continue;
      set(drawn.pin, {cx: X(one.x), cy: Y(one.y)}); set(drawn.dot, {cx: X(one.x), cy: Y(one.y)});
      set(drawn.name, {x: X(one.x) + 11, y: Y(one.y) + 18});
    }
    for (const one of geo.sensors) {
      const drawn = elements.sensors.get(one.path);
      if (!drawn) continue;
      // An angle sensor's dial stands on its housing's frame, beside the
      // pin, its needle along its shaft's frame.
      const [a, b] = [one.frames[0], one.frames[1] || one.frames[0]];
      const [cx, cy] = [X(a.x) - 16, Y(a.y) - 16];
      set(drawn.dial, {cx, cy});
      set(drawn.needle, {d: `M ${cx.toFixed(1)} ${cy.toFixed(1)} l ${(8 * Math.cos(b.phi)).toFixed(1)} ${(-8 * Math.sin(b.phi)).toFixed(1)}`});
      set(drawn.name, {x: cx - 12, y: cy - 13});
    }
  }
  return {render, apply, has, grounded, geometry, places, hull, cylinder, bounds, partsIn};
})();
if (typeof module !== "undefined") module.exports = PFMechanism;
