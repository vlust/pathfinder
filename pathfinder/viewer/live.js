/* The live layer: the viewer as an operator screen, when an operator gateway
 * serves it (`pf sim run`, `pf bus serve`).
 *
 * The page is the same file `pf build` writes. At load it asks the server
 * for `live/layout`; only when that answers is anything here switched on:
 * the run's tables beside the page are read (`view.json`, what is shown
 * where; `report.json`, what the run left out; `experiment.json`,
 * `run.json`, `sequence.json` and `result.json`), the stream is opened, and
 * the latest frame is kept. Opened from a file, or from a server with no
 * gateway, nothing here runs and nothing of it shows.
 *
 * The drawings are rebuilt whole on every change of what is selected,
 * followed or shown. A frame never rebuilds them: after each drawing is
 * finished, `drawn` decorates what was drawn, finding each part by its
 * `data-instance` (Schematic) or `data-part` (Layout) and each line by its
 * `data-connections`, and keeps the elements it added; every frame then
 * changes only their attributes and text. The same goes for the sidebar:
 * a value anywhere on the page is an element carrying `data-live-slot`, and
 * a frame rewrites its text.
 *
 * Truth is not signal. `sig/` and `ch/` are what a real station has; `model/`
 * exists only because this is a simulation. Every value from `model/` is
 * written after the one mark ◇, and every state drawn from it (a vessel's
 * level) is hatched, so the screen never suggests an operator would know it.
 *
 * The control loops a run has (`ctl/<name>.*`, from the experiment's
 * control file) are listed in the live card when nothing is selected: each
 * loop's state, its setpoint with an entry to command it, what it measures
 * and outputs, and its enable.
 *
 * Three tools, one effect per click. Select is the viewer's own. Operate
 * commands what a click lands on, where it can be commanded: a valve is
 * opened or shut, a button pressed while held. Measure puts a probe on what
 * a click lands on: a line, a port, a part. Anything else selects, as ever.
 */
const PFLive = (() => {
  const {$, el, button, svg, localName} = PFUI;
  const TRUTH = "◇";
  const NS = "http://www.w3.org/2000/svg";
  let ctx = null, on = false;
  const run = {layout: null, index: new Map(), slots: new Map(), view: null, report: null, experiment: null,
    sequence: null, result: null, file: null, frame: null, participants: [], state: "connecting", heard: 0,
    source: null, dropped: 0, notSimulated: new Map()};
  let tool = "select";
  // Commands given from this screen and not yet read back, by slot.
  const pending = new Map();
  // Writes the gateway refused, by what they were for: the message it gave.
  const refused = new Map();
  // What the last drawing was decorated with.
  let decorated = {instances: [], edges: [], marks: []};
  const url = rel => new URL(rel, location.href);

  // --- Joining a run --------------------------------------------------------------
  async function start(context) {
    ctx = context;
    if (!/^https?:$/.test(location.protocol)) return;
    let layout;
    try {
      const response = await fetch(url("live/layout"), {cache: "no-store"});
      if (!response.ok || !response.headers.get("content-type")?.includes("application/json")) return;
      layout = await response.json();
    } catch (_) { return; }
    if (!Array.isArray(layout?.slots)) return;
    setLayout(layout);
    await readTables();
    on = true;
    document.documentElement.dataset.live = "on";
    // The run's own row, over the bottom bar: a region only an operator
    // screen has.
    const bar = el("footer", undefined, "live-bar");
    Object.assign(bar, {id: "live-bar", hidden: true});
    bar.dataset.region = "run"; bar.setAttribute("aria-label", "Run");
    document.querySelector(".bottom-bar").before(bar);
    renderBar();
    connect();
    setInterval(watch, 500);
    if (run.sequence) setInterval(readResult, 2000);
    ctx.redraw();
  }
  function setLayout(layout) {
    run.layout = layout;
    run.index = new Map(layout.slots.map(slot => [slot.name, slot.index]));
    run.slots = new Map(layout.slots.map(slot => [slot.name, slot]));
  }
  async function table(name) {
    try {
      const response = await fetch(url(name), {cache: "no-store"});
      return response.ok ? await response.json() : null;
    } catch (_) { return null; }
  }
  async function readTables() {
    [run.view, run.report, run.experiment, run.file, run.sequence, run.result] = await Promise.all(
      ["view.json", "report.json", "experiment.json", "run.json", "sequence.json", "result.json"].map(table));
    run.view ||= {instances: {}, ports: {}, nodes: {}, slots: {}};
    run.notSimulated = new Map();
    for (const one of [...(run.report?.open || []), ...(run.report?.left_out || [])])
      run.notSimulated.set(`${one.instance}|${one.domain}`, one.reason || "left out of the plant");
  }
  async function readResult() {
    if (run.result) return;
    run.result = await table("result.json");
    if (run.result) renderBar();
  }
  async function reload() {
    try {
      const response = await fetch(url("live/layout"), {cache: "no-store"});
      if (response.ok) setLayout(await response.json());
    } catch (_) { return; }
    await readTables();
    ctx.redraw();
  }
  function connect() {
    run.source?.close();
    const source = new EventSource(url("live/stream?hz=20"));
    run.source = source;
    source.addEventListener("hello", event => {
      const hello = JSON.parse(event.data);
      if (hello.hash !== run.layout.hash) reload();
    });
    source.addEventListener("frame", event => {
      const frame = JSON.parse(event.data);
      const resumed = run.state === "lost";
      run.frame = frame; run.heard = performance.now();
      setState("live");
      PFProbe.frame(frame);
      if (resumed) PFProbe.refill();
      schedule();
    });
    // What was written while the clock held still: a pause asked for, a
    // valve commanded while paused. The values change; the time does not.
    source.addEventListener("writes", event => {
      const writes = JSON.parse(event.data);
      if (!run.frame) return;
      run.frame = {...run.frame, v: writes.v};
      run.heard = performance.now();
      if (run.state !== "lost") setState("live");
      schedule();
    });
    source.addEventListener("participants", event => {
      const before = names(run.participants);
      run.participants = JSON.parse(event.data);
      if (names(run.participants) !== before) renderBar();
    });
    source.addEventListener("layout", () => reload());
    source.addEventListener("lost", event => { run.dropped += JSON.parse(event.data).periods || 0; });
    source.onerror = () => {
      setState("lost");
      // A stream the server ended for good is not retried by the browser.
      if (source.readyState === EventSource.CLOSED) setTimeout(() => { if (run.source === source) connect(); }, 2000);
    };
  }
  const names = list => list.map(one => one.name).sort().join(" ");
  // A stream that says nothing while the clock should be running has gone
  // stale; a paused clock sends no frames, and that is no fault.
  function watch() {
    if (run.state === "live" && value("sim/run") >= .5 && performance.now() - run.heard > 2500) setState("stale");
    for (const [slot, one] of pending) if (performance.now() - one.since > 10000) { one.late = true; schedule(); }
  }
  function setState(next) {
    if (run.state === next) return;
    run.state = next;
    document.documentElement.dataset.liveStream = next;
    renderBar(); sheetNote(); schedule();
  }

  // --- Values ---------------------------------------------------------------------
  function value(name) {
    const at = run.index.get(name);
    const v = at === undefined || !run.frame ? null : run.frame.v[at];
    return v === null || v === undefined ? NaN : v;
  }
  const known = name => run.index.has(name);
  const isTruth = name => String(name).startsWith("model/");
  // A value as a screen shows it: in the unit an operator reads it in, a
  // pressure said gauge or absolute, a fraction in per cent.
  function scaled(name, v = value(name)) {
    const slot = run.slots.get(name), about = run.view?.slots?.[name], unit = slot?.unit || "";
    const quantity = about?.quantity || (slot?.kind === "bool" ? "state" : "");
    if (quantity === "pressure") return {value: unit === "Pa" ? v / 1e5 : v, unit: about?.reference === "gauge" ? "bar g" : "bar a", digits: 3};
    if (quantity === "level" || quantity === "position") return {value: v * 100, unit: "%", digits: 1};
    if (quantity === "state") return {value: v, unit: "state", digits: 0};
    if (quantity === "current" && Math.abs(v) < 1) return {value: v * 1e3, unit: "mA", digits: 2};
    if (unit === "K") return {value: v, unit: "K", digits: 1};
    if (unit === "V") return {value: v, unit: "V", digits: 2};
    if (unit === "ohm") return {value: v, unit: "Ω", digits: 2};
    if (unit === "W") return {value: v, unit: "W", digits: 1};
    return {value: v, unit, digits: 3};
  }
  // The words a two-state value reads as, by what it belongs to.
  function wordsFor(name) {
    const path = Object.entries(run.view?.instances || {}).find(([, one]) =>
      Object.values(one.signals || {}).includes(name) || Object.values(one.world || {}).includes(name) ||
      Object.values(one.show || {}).includes(name))?.[1];
    if (path?.world && Object.keys(path.world).length) return ["PRESSED", "RELEASED"];
    if (path?.show?.position) return ["OPEN", "SHUT"];
    if (name === "sim/run") return ["RUNNING", "PAUSED"];
    return ["ON", "OFF"];
  }
  function text(name, v = value(name), words = null) {
    const mark = isTruth(name) ? `${TRUTH} ` : "";
    if (!Number.isFinite(v)) return `${mark}—`;
    // A slot that is one of several states reads as its label.
    const labels = run.slots.get(name)?.kind?.enum?.labels;
    if (labels) return `${mark}${labels[Math.round(v)] ?? "—"}`;
    const s = scaled(name, v);
    if (s.unit === "state") { const [yes, no] = words || wordsFor(name); return `${mark}${v >= .5 ? yes : no}`; }
    // A value that rounds to nothing is no value below it: never "-0.000".
    const shown = s.value.toFixed(s.digits).replace(/^-(0\.?0*)$/, "$1");
    return `${mark}${shown} ${s.unit}`.trim();
  }
  const fraction = slot => Math.min(1, Math.max(0, value(slot)));

  // --- Writing --------------------------------------------------------------------
  // A command is pending from the moment it is given until what it commands
  // reads back as commanded; a refused one says why, where it was given.
  async function write(slot, v, about = slot) {
    refused.delete(about);
    let answer, body;
    try {
      answer = await fetch(url("live/write"), {method: "POST", headers: {"Content-Type": "application/json"},
        body: JSON.stringify({slot, value: v})});
      body = await answer.json().catch(() => ({}));
    } catch (error) { answer = null; body = {error: String(error)}; }
    if (!answer || !answer.ok) {
      refused.set(about, `${answer ? answer.status : "no answer"}: ${body.error || "refused"}`);
      pending.delete(slot);
      renderBar(); schedule();
      return false;
    }
    pending.set(slot, {value: v, since: performance.now(), about});
    schedule();
    return true;
  }
  // What a written slot is read back through: a command's actual, a hand's
  // signal, the slot itself.
  function readBack(slot) {
    if (slot.startsWith("sig/") && slot.endsWith(".set")) return slot.replace(/\.set$/, ".actual");
    for (const one of Object.values(run.view?.instances || {}))
      if (Object.values(one.world || {}).includes(slot) && one.signals?.actual) return one.signals.actual;
    return slot;
  }
  function settle() {
    for (const [slot, one] of pending) {
      const back = value(readBack(slot));
      if (Number.isFinite(back) && Math.abs(back - one.value) < 1e-6) pending.delete(slot);
    }
  }
  const commandable = path => {
    const one = run.view?.instances?.[path];
    return !!(one?.signals?.set || Object.keys(one?.world || {}).length);
  };
  // A click in Operate: a drive is toggled against what it was commanded.
  function command(path) {
    const one = run.view.instances[path];
    if (!one.signals?.set) return false;
    write(one.signals.set, value(one.signals.set) >= .5 ? 0 : 1, path);
    return true;
  }
  const worldSlot = path => Object.values(run.view?.instances?.[path]?.world || {})[0];

  // --- Drawing --------------------------------------------------------------------
  // What a role of a symbol is shown from, for an instance: its truth for a
  // valve's travel or a vessel's level, its signal for a command or a reading.
  function roleSlot(one, role) {
    if (!one) return null;
    if (role === "command") return one.signals?.set || null;
    if (role === "reading") return one.signals?.actual || null;
    if (role === "on") return one.show?.on || one.signals?.actual || null;
    return one.show?.[role] || null;
  }
  function defs(canvas) {
    if (canvas.querySelector("#pf-live-defs")) return;
    const node = svg("defs", {id: "pf-live-defs", "data-live-added": ""});
    // The hatch of a state only the simulation knows.
    const hatch = svg("pattern", {id: "pf-live-truth", width: 6, height: 6, patternUnits: "userSpaceOnUse", patternTransform: "rotate(45)"});
    hatch.append(svg("rect", {width: 6, height: 6, class: "live-hatch-ground"}), svg("path", {d: "M 0 0 V 6", class: "live-hatch-line"}));
    node.appendChild(hatch);
    canvas.prepend(node);
  }
  let clips = 0;
  function drawn() {
    if (!on) return;
    const canvas = $("canvas");
    decorated = {instances: [], edges: [], marks: []};
    // Decorating again what is already decorated starts from the drawing.
    for (const node of canvas.querySelectorAll("[data-live-added]")) node.remove();
    for (const node of canvas.querySelectorAll("[data-live-decorated]")) delete node.dataset.liveDecorated;
    defs(canvas);
    for (const group of canvas.querySelectorAll("g[data-instance], g[data-part]")) decorateInstance(group);
    if (ctx.view === "schematic") for (const group of canvas.querySelectorAll("g[data-edge-id]")) decorateEdge(group);
    decorated.marks = PFProbe.marks(canvas);
    sheetNote();
    apply();
  }
  const domainOf = group => group.dataset.domain || ctx.domain;
  function decorateInstance(group) {
    const path = group.dataset.instance || group.dataset.part;
    if (!path || group.dataset.liveDecorated) return;
    const one = run.view.instances[path];
    const left = run.notSimulated.get(`${path}|${domainOf(group)}`);
    if (!one && !left) return;
    group.dataset.liveDecorated = "true";
    const entry = {group, path, one, parts: {}, texts: {}, level: null, chip: null};
    if (left) {
      group.dataset.liveSim = "none";
      const box = group.querySelector(":scope > rect");
      const width = Number(box?.getAttribute("width")) || 0, height = Number(box?.getAttribute("height")) || 0;
      const at = box?.getAttribute("x") ? [Number(box.getAttribute("x")), Number(box.getAttribute("y"))] : [0, 0];
      const label = svg("text", {x: at[0] + width / 2, y: at[1] + height + 14, "text-anchor": "middle", class: "live-not-simulated", "data-live-added": ""}, "NOT SIMULATED");
      label.appendChild(svg("title", {}, `Not simulated in this run: ${left}`));
      group.appendChild(label);
    }
    const art = group.querySelector(":scope > g.symbol");
    if (art && one) {
      const def = PF.symbolFor(ctx.merged, ctx.merged.instances.get(path), domainOf(group))?.def;
      for (const [role, spec] of Object.entries(def?.shows || {})) {
        const slot = roleSlot(one, role);
        if (!slot || !known(slot)) continue;
        const part = spec.part ? art.querySelector(`[data-symbol-part="${CSS.escape(spec.part)}"]`) : null;
        if (part) { entry.parts[role] = part; part.dataset.liveRole = role; }
        if (role === "level" && part && spec.fill) {
          const [x, y, w, h] = spec.fill, id = `pf-live-clip-${++clips}`;
          const clip = svg("clipPath", {id, "data-live-added": ""});
          clip.appendChild(svg("path", {d: part.getAttribute("d")}));
          const fill = svg("rect", {x, y: y + h, width: w, height: 0, "clip-path": `url(#${id})`,
            class: `live-level ${isTruth(slot) ? "truth" : ""}`, "data-live-added": ""});
          const outline = svg("path", {d: part.getAttribute("d"), class: "live-outline", "data-live-added": ""});
          part.after(clip, fill, outline);
          entry.level = {fill, y, h, slot};
        }
        if (spec.at) {
          const below = spec.at[1] >= def.height - .5;
          const label = svg("text", {x: spec.at[0], y: spec.at[1] + (below ? 13 : 4), "text-anchor": spec.anchor || "middle",
            class: `live-readout ${role} ${isTruth(slot) ? "truth" : ""}`, "data-live-added": ""});
          art.appendChild(label);
          entry.texts[role] = {label, slot};
        }
      }
    } else if (one) {
      // A part drawn as a card: its state on a plate in the card's head.
      const box = group.querySelector(":scope > rect.box");
      const slot = one.signals?.actual || Object.values(one.show || {})[0];
      if (box && slot && known(slot)) {
        const chip = svg("text", {x: Number(box.getAttribute("width")) - 12, y: 24, "text-anchor": "end", class: `live-chip ${isTruth(slot) ? "truth" : ""}`, "data-live-added": ""});
        group.appendChild(chip);
        entry.chip = {label: chip, slot};
      }
    }
    if (commandable(path)) group.dataset.liveCommandable = "true";
    decorated.instances.push(entry);
  }
  // The point a line's drawn path starts at, and where a port is drawn, on
  // the screen: which end of a line is which is read off the drawing.
  function onScreen(node, x, y) {
    const m = node.getScreenCTM();
    return m ? {x: m.a * x + m.c * y + m.e, y: m.b * x + m.d * y + m.f} : null;
  }
  function portAt(id) {
    const node = $("canvas").querySelector(`[data-port-id="${CSS.escape(id)}"]`);
    if (!node) return null;
    const box = node.getBBox();
    return onScreen(node, box.x + box.width / 2, box.y + box.height / 2);
  }
  // A line's flow, a→b along its first connection: what flows into the part
  // at b, or out of the part at a.
  function lineFlow(ids) {
    const one = ctx.merged.conductors.get(ids[0]);
    const a = one?.a?.lands?.[0], b = one?.b?.lands?.[0];
    const at = id => id && run.view.ports[id]?.flow && known(run.view.ports[id].flow) ? run.view.ports[id].flow : null;
    if (at(b)) return {slot: at(b), sign: 1, a, b};
    if (at(a)) return {slot: at(a), sign: -1, a, b};
    return null;
  }
  function decorateEdge(group) {
    const ids = (group.dataset.connections || "").split(" ").filter(Boolean);
    if (!ids.length) return;
    const flow = lineFlow(ids);
    const hit = group.querySelector("path.edge-hit");
    if (!flow || !hit) return;
    const d = hit.getAttribute("d"), start = d.match(/^M\s*(-?[\d.]+)[ ,](-?[\d.]+)/);
    const length = hit.getTotalLength();
    const end = hit.getPointAtLength(length);
    const from = start && onScreen(hit, Number(start[1]), Number(start[2])), to = onScreen(hit, end.x, end.y);
    const [pa, pb] = [portAt(flow.a), portAt(flow.b)];
    const near = (p, q) => p && q ? Math.hypot(p.x - q.x, p.y - q.y) : Infinity;
    // Which end of the drawn path end a is at.
    const forward = pa ? near(from, pa) <= near(to, pa) : pb ? near(to, pb) <= near(from, pb) : null;
    if (forward === null) return;
    const electrical = group.querySelector(".electrical") !== null;
    const overlay = svg("path", {d, class: `live-flow ${electrical ? "electrical" : "fluidic"}`, "data-live-added": ""});
    hit.before(overlay);
    decorated.edges.push({group, overlay, slot: flow.slot, sign: flow.sign * (forward ? 1 : -1), electrical});
  }
  // A sheet of a domain the run does not simulate says so over the sheet.
  // A stream that is gone says so over every sheet.
  function sheetNote() {
    const note = $("live-sheet-note");
    const off = run.experiment?.electrical === "off" && ctx.view === "schematic" && ctx.domain === "electrical";
    const lost = run.state === "lost";
    note.hidden = !off && !lost;
    note.dataset.state = lost ? "lost" : "off";
    if (lost) note.textContent = `Stream lost · what is struck out is the last heard, at T ${clock(value("sim/time"))} · reconnecting`;
    else if (off) note.textContent = "Electrical not simulated · fluidics only: every signal reaches the plant through its scaling";
  }
  let scheduled = false;
  function schedule() {
    if (scheduled || !on) return;
    scheduled = true;
    requestAnimationFrame(() => { scheduled = false; apply(); });
  }
  // One frame onto what is drawn and written: attributes and text only.
  function apply() {
    settle();
    const canvas = $("canvas");
    canvas.dataset.liveStream = run.state;
    for (const entry of decorated.instances) applyInstance(entry);
    for (const edge of decorated.edges) {
      const m = value(edge.slot) * edge.sign, floor = edge.electrical ? 1e-5 : 1e-4;
      const way = !Number.isFinite(m) || Math.abs(m) < floor ? "none" : m > 0 ? "forward" : "back";
      edge.group.dataset.liveFlow = way;
      if (way !== "none") edge.overlay.style.animationDuration = `${Math.max(.35, 1.8 - .35 * Math.log10(Math.abs(m) / floor)).toFixed(2)}s`;
    }
    for (const node of document.querySelectorAll("[data-live-slot]")) {
      const slot = node.dataset.liveSlot, words = node.dataset.liveWords?.split("|") || null;
      node.textContent = text(slot, value(slot), words);
      node.classList.toggle("truth", isTruth(slot));
    }
    for (const node of document.querySelectorAll("[data-live-write]")) {
      const slot = node.dataset.liveWrite, v = Number(node.dataset.liveValue);
      node.setAttribute("aria-pressed", String(Math.abs(value(slot) - v) < 1e-6));
      node.classList.toggle("pending", pending.get(slot)?.value === v);
    }
    for (const node of document.querySelectorAll("[data-live-refused]"))
      node.textContent = refused.has(node.dataset.liveRefused) ? `Refused · ${refused.get(node.dataset.liveRefused)}` : "";
    PFProbe.apply();
    renderClock();
  }
  function applyInstance({group, path, one = {}, parts, texts, level, chip}) {
    if (parts.position) {
      const pos = value(roleSlot(one, "position"));
      parts.position.dataset.liveState = !Number.isFinite(pos) ? "unknown" : pos > .98 ? "open" : pos < .02 ? "shut" : "moving";
    }
    const set = one.signals?.set, actual = one.signals?.actual;
    let commandState = "";
    if (set && actual) {
      const differs = (value(set) >= .5) !== (value(actual) >= .5);
      commandState = pending.has(set) ? "pending" : differs ? "differs" : "agrees";
      group.dataset.liveCommand = commandState;
    }
    if (parts.command) parts.command.dataset.liveState = value(set) >= .5 ? "on" : "off";
    if (parts.on) parts.on.dataset.liveState = value(roleSlot(one, "on")) >= .5 ? "on" : "off";
    if (level) {
      const f = fraction(level.slot), h = Number.isFinite(f) ? f * level.h : 0;
      level.fill.setAttribute("y", level.y + level.h - h); level.fill.setAttribute("height", h);
    }
    for (const [role, {label, slot}] of Object.entries(texts)) {
      if (role === "position") {
        // What an operator reads of a valve is its read-back; the body
        // beside it is painted from the model's travel.
        const words = ["OPEN", "SHUT"];
        if (actual && set) label.textContent = commandState === "agrees" ? text(actual, value(actual), words)
          : `SET ${text(set, value(set), words)} · READS ${text(actual, value(actual), words)}`;
        else label.textContent = text(slot, value(slot), words);
        label.dataset.liveCommand = commandState;
      } else label.textContent = text(slot);
    }
    if (chip) {
      chip.label.textContent = text(chip.slot);
      if (scaled(chip.slot).unit === "state") chip.label.dataset.liveState = value(chip.slot) >= .5 ? "on" : "off";
    }
    group.classList.toggle("live-refused", refused.has(path));
  }

  // --- Clicks ---------------------------------------------------------------------
  // A press on a hand-worked part holds it for as long as the pointer is down.
  let held = null;
  function target(event) {
    const group = event.target.closest?.("g[data-instance], g[data-part]");
    return group ? group.dataset.instance || group.dataset.part : null;
  }
  function attach() {
    const canvas = $("canvas");
    canvas.addEventListener("pointerdown", event => {
      if (!on || tool !== "operate" || event.button !== 0) return;
      const path = target(event), slot = path && worldSlot(path);
      if (!slot) return;
      held = {slot, path}; write(slot, 1, path);
      event.stopPropagation();
    }, true);
    const release = () => { if (held) { write(held.slot, 0, held.path); held = null; } };
    window.addEventListener("pointerup", release, true);
    window.addEventListener("pointercancel", release, true);
    canvas.addEventListener("click", event => {
      if (!on || tool === "select" || event.button !== 0) return;
      const path = target(event);
      if (tool === "operate") {
        if (!path || !commandable(path)) return;
        event.stopPropagation(); event.preventDefault();
        if (!worldSlot(path)) command(path);
        return;
      }
      // Measure: a line, a port, a part.
      const edge = event.target.closest?.("g[data-edge-id]");
      const port = event.target.closest?.("[data-port-id]")?.dataset.portId;
      let added = false;
      if (port) added = PFProbe.add(probeOfPort(port));
      else if (edge) added = PFProbe.add(probeOfEdge(edge));
      else if (path) added = PFProbe.add(probeOfInstance(path));
      if (added !== null) { event.stopPropagation(); event.preventDefault(); }
    }, true);
  }

  // --- Probes ---------------------------------------------------------------------
  // A probe is a name, where it sits on the drawing, and the slots it reads.
  function probeOfEdge(group) {
    const ids = (group.dataset.connections || "").split(" ").filter(Boolean);
    const net = (group.dataset.nets || "").split(" ").filter(Boolean)[0];
    const node = net && ctx.merged.netNode.get(net)?.id;
    const series = [];
    if (node && run.view.nodes[node]) series.push({slot: run.view.nodes[node], label: potentialWord(run.view.nodes[node])});
    const flow = ids.length ? lineFlow(ids) : null;
    // Its flow is said from one end to the other, so a sign reads as a way.
    const end = id => localName(String(id).split(":")[0]);
    if (flow) series.push({slot: flow.slot, sign: flow.sign, label: `${flowWord(flow.slot)} ${end(flow.a)}→${end(flow.b)}`});
    return {at: {kind: "edge", id: group.dataset.edgeId, connections: ids, net},
      label: net ? ctx.netLabel(net) : group.dataset.edgeId, series};
  }
  function probeOfPort(id) {
    const port = run.view.ports[id], series = [];
    if (port?.potential) series.push({slot: port.potential, label: potentialWord(port.potential)});
    if (port?.flow) series.push({slot: port.flow, label: `${flowWord(port.flow)} in`});
    return {at: {kind: "port", id}, label: `${localName(id.split(":")[0])}:${id.split(":").slice(1).join(":")}`, series};
  }
  function probeOfInstance(path) {
    const one = run.view.instances[path] || {}, series = [];
    if (one.signals?.actual && run.view.slots?.[one.signals.actual]?.quantity !== "state") series.push({slot: one.signals.actual, label: "reads"});
    for (const [role, slot] of Object.entries(one.show || {})) if (role !== "position") series.push({slot, label: role});
    return {at: {kind: "instance", id: path}, label: one.tag || localName(path), series};
  }
  function probeOfSlot(slot, label) {
    return {at: {kind: "slot", id: slot}, label, series: [{slot, label: slot.split(".").at(-1)}]};
  }
  const potentialWord = slot => ({pressure: "p", voltage: "v", temperature: "T"})[run.view.slots?.[slot]?.quantity] || "potential";
  const flowWord = slot => ({"mass flow": "flow", current: "i", "heat flow": "Q"})[run.view.slots?.[slot]?.quantity] || "flow";

  // --- The bar --------------------------------------------------------------------
  const DEPTHS = {off: "Fluidics only", ideal: "Wired · ideal", resistive: "Wired · resistive"};
  const PACES = [0.25, 0.5, 1, 2, 5, 10, 0];
  const PARTS = [["plant", "plant"], ["sequence", "sequence"], ["io-up", "io-up"], ["signals-up", "signals-up"],
    ["control", "control"], ["signals-down", "signals-down"], ["io-down", "io-down"], ["recorder", "recorder"],
    ["gateway", "operator"]];
  const PLATES = {"signals-down": "sig↓", "signals-up": "sig↑", "io-up": "io↑", "io-down": "io↓", gateway: "gw",
    sequence: "seq", recorder: "rec", control: "ctl"};
  function cell(className, ...children) {
    const node = el("span", undefined, `live-cell ${className}`);
    node.append(...children);
    return node;
  }
  function renderBar() {
    const bar = $("live-bar");
    if (!on || !bar) return;
    bar.hidden = false;
    const state = el("span", {connecting: "Connecting", live: "Live", stale: "Stale", lost: "Stream lost"}[run.state], "live-state");
    state.id = "live-state"; state.dataset.state = run.state;
    if (run.state === "lost") state.title = "The gateway's stream is gone: every value shown is the last one heard. Reconnecting.";
    const time = el("span", "", "live-time"); time.id = "live-time";
    const running = button("", () => write("sim/run", value("sim/run") >= .5 ? 0 : 1), "live-run");
    running.id = "live-run";
    const pace = el("span", "", "live-pace-value"); pace.id = "live-pace";
    const step = dir => () => {
      const now = value("sim/pace"), at = PACES.findIndex(p => Math.abs(p - now) < 1e-9);
      const next = PACES[Math.min(PACES.length - 1, Math.max(0, (at < 0 ? 2 : at) + dir))];
      write("sim/pace", next);
    };
    const slower = button("−", step(-1), "live-step"), faster = button("+", step(1), "live-step");
    slower.setAttribute("aria-label", "Slower"); faster.setAttribute("aria-label", "Faster");
    slower.id = "live-slower"; faster.id = "live-faster";
    const present = new Set(run.participants.map(one => one.name));
    const expected = PARTS.filter(([name]) => run.file?.pids?.[name] !== undefined || (name === "plant"));
    const who = expected.map(([name, joined]) => {
      const done = name === "sequence" && run.result;
      const there = run.state === "lost" ? "unknown" : present.has(joined) ? "present" : done ? "done" : "gone";
      const plate = el("span", PLATES[name] || name, "live-who");
      plate.dataset.state = there; plate.dataset.participant = name;
      plate.title = `${name}: ${{present: "on the bus", done: "finished its sequence and left", gone: "not on the bus: it ended or died", unknown: "unknown while the stream is lost"}[there]}`;
      return plate;
    });
    const tools = el("span", undefined, "live-tools");
    tools.setAttribute("role", "group"); tools.setAttribute("aria-label", "Tool");
    for (const [name, label] of [["select", "Select"], ["operate", "Operate"], ["measure", "Measure"]]) {
      const choice = button(label, () => setTool(name), "live-tool");
      choice.dataset.tool = name; choice.setAttribute("aria-pressed", String(tool === name));
      tools.appendChild(choice);
    }
    const probes = button(`Probes ${PFProbe.count()}`, () => PFProbe.open(), "live-probes");
    probes.id = "live-probes";
    const note = el("span", [...refused.values()].at(-1) ? `Refused · ${[...refused.values()].at(-1)}` : "", "live-note");
    note.id = "live-note";
    bar.replaceChildren(cell("", state), cell("", time), cell("live-run-cell", running),
      cell("live-pace-cell", el("span", "Pace", "live-key"), slower, pace, faster),
      cell("live-depth", el("span", "Depth", "live-key"), el("span", DEPTHS[run.experiment?.electrical] || run.experiment?.electrical || "—")),
      cell("live-sequence", el("span", "Sequence", "live-key"), sequenceText()),
      cell("live-who-cell", ...who), cell("live-tools-cell", tools), cell("", probes), note);
    renderClock();
  }
  // What the clock and the sequence say now, every frame.
  function renderClock() {
    if (!on || !$("live-time")) return;
    const t = value("sim/time");
    $("live-time").textContent = `T ${Number.isFinite(t) ? clock(t) : "—"}`;
    const runs = value("sim/run") >= .5;
    $("live-run").textContent = runs ? "Pause" : "Run";
    $("live-run").dataset.running = String(runs);
    $("live-run").classList.toggle("pending", pending.has("sim/run"));
    $("live-run").title = runs ? "Running: pause the clock" : "Paused: run the clock";
    const pace = value("sim/pace");
    $("live-pace").textContent = !Number.isFinite(pace) ? "—" : pace === 0 ? "max" : `${pace}×`;
    const seq = $("live-sequence-text");
    if (seq) seq.replaceWith(sequenceText());
  }
  const clock = t => {
    const m = Math.floor(t / 60), s = t - m * 60;
    return `${String(m).padStart(2, "0")}:${s.toFixed(1).padStart(4, "0")}`;
  };
  function sequenceText() {
    const node = el("span", "", "live-sequence-text"); node.id = "live-sequence-text";
    const seq = run.sequence;
    if (!seq) { node.textContent = "none · by hand"; return node; }
    if (run.result) {
      node.textContent = `${seq.name} · ${run.result.passed ? "passed" : "failed"}`;
      node.dataset.state = run.result.passed ? "passed" : "failed";
      if (run.result.failure) node.title = run.result.failure;
      return node;
    }
    const at = value("sim/step"), steps = seq.steps || [];
    if (!Number.isFinite(at) || at < 0) { node.textContent = `${seq.name} · waiting`; return node; }
    if (at >= steps.length) { node.textContent = `${seq.name} · always ${at - steps.length + 1}/${(seq.finally || []).length}`; return node; }
    const marks = steps.slice(0, at + 1).map(one => one.mark?.text).filter(Boolean);
    const kind = Object.keys(steps[at] || {})[0] || "";
    node.textContent = `${seq.name} · ${at + 1}/${steps.length} ${kind}${marks.length ? ` · ${marks.at(-1)}` : ""}`;
    node.dataset.state = "playing";
    return node;
  }
  function setTool(name) {
    tool = name;
    document.documentElement.dataset.liveTool = name;
    renderBar();
  }

  // --- The sidebar ----------------------------------------------------------------
  // The live card of what is selected, as the first tab: its signals, what
  // can be commanded, its simulation truth apart, and a probe for any value.
  function tab(context) {
    if (!on) return {};
    return {name: "Live", label: "Live", fill: panel => panel.appendChild(card(context))};
  }
  function row(key, slot, extra = [], words = null) {
    const tr = el("tr");
    tr.dataset.probeSlot = slot;
    tr.classList.add("live-row");
    tr.title = `${slot}\nClick to put a probe on it`;
    const v = el("span", "", "live-value"); v.dataset.liveSlot = slot;
    if (words) v.dataset.liveWords = words.join("|");
    const keyCell = el("td", key), valueCell = el("td"); valueCell.appendChild(v);
    const controls = el("td", undefined, "live-controls"); controls.append(...extra);
    tr.append(keyCell, valueCell, controls);
    tr.addEventListener("click", event => {
      if (event.target.closest("button, input")) return;
      PFProbe.add(probeOfSlot(slot, `${key}`));
    });
    return tr;
  }
  function liveTable(head, rows) {
    const t = el("table", undefined, "pin-table live-table");
    const thead = el("thead"), line = el("tr");
    for (const name of head) line.appendChild(el("th", name));
    thead.appendChild(line);
    const body = el("tbody"); body.append(...rows);
    t.append(thead, body);
    return t;
  }
  function writeButton(label, slot, v, about) {
    const control = button(label, () => write(slot, v, about), "live-command");
    control.dataset.liveWrite = slot; control.dataset.liveValue = String(v);
    return control;
  }
  function holdButton(label, slot, about) {
    const control = button(label, () => {}, "live-command");
    control.dataset.liveWrite = slot; control.dataset.liveValue = "1";
    control.addEventListener("pointerdown", () => write(slot, 1, about));
    for (const name of ["pointerup", "pointerleave", "pointercancel"]) control.addEventListener(name, () => {
      if (pending.get(slot)?.value === 1 || value(slot) >= .5) write(slot, 0, about);
    });
    control.title = "Pressed while held";
    return control;
  }
  function instanceRows(path, one) {
    const signals = [], truth = [];
    const words = one.show?.position ? ["OPEN", "SHUT"] : null;
    if (one.signals?.set) signals.push(row("Set", one.signals.set,
      [writeButton(words ? "Open" : "On", one.signals.set, 1, path), writeButton(words ? "Shut" : "Off", one.signals.set, 0, path)], words));
    if (one.signals?.actual) signals.push(row("Actual", one.signals.actual, [], words));
    for (const [variable, slot] of Object.entries(one.world || {}))
      signals.push(row(`By hand · ${variable}`, slot, [holdButton("Press", slot, path)], ["PRESSED", "RELEASED"]));
    for (const [role, slot] of Object.entries(one.show || {})) truth.push(row(role, slot));
    for (const [id, port] of Object.entries(run.view.ports)) if (id.startsWith(`${path}:`)) {
      const name = id.slice(path.length + 1);
      truth.push(row(`${name} · ${potentialWord(port.potential)}`, port.potential));
      if (port.flow) truth.push(row(`${name} · ${flowWord(port.flow)} in`, port.flow));
    }
    return {signals, truth};
  }
  // The control loops on the bus, by their setpoint slots.
  const loopNames = () => (run.layout?.slots || []).map(slot => slot.name.match(/^ctl\/(.+)\.setpoint$/)?.[1]).filter(Boolean);
  function setpointEntry(name) {
    const slot = `ctl/${name}.setpoint`, unit = run.slots.get(slot)?.unit || "";
    const input = el("input", undefined, "live-entry");
    Object.assign(input, {type: "number", step: "any", placeholder: unit});
    input.dataset.loopEntry = name;
    input.setAttribute("aria-label", `${name} setpoint in ${unit || "its unit"}`);
    const set = () => { const v = Number(input.value); if (input.value !== "" && Number.isFinite(v)) write(slot, v, "loops"); };
    input.addEventListener("keydown", event => { if (event.key === "Enter") set(); });
    const go = button("Set", set, "live-command");
    go.dataset.loopSet = name;
    return [input, go];
  }
  function loopRows(name) {
    const at = field => `ctl/${name}.${field}`, has = field => known(at(field));
    const rows = [];
    const head = row(name, at("state"));
    head.classList.add("live-loop-head"); head.dataset.loop = name;
    rows.push(head);
    if (has("setpoint")) rows.push(row("Setpoint", at("setpoint"), setpointEntry(name)));
    for (const [field, key] of [["working", "Working"], ["measure", "Measure"], ["error", "Error"], ["output", "Output"]])
      if (has(field)) rows.push(row(key, at(field)));
    if (has("enable")) rows.push(row("Enable", at("enable"),
      [writeButton("Enable", at("enable"), 1, "loops"), writeButton("Manual", at("enable"), 0, "loops")], ["ON", "MANUAL"]));
    return rows;
  }
  function card(context) {
    const selected = context.selected, node = el("section", undefined, "live-card");
    const path = selected.kind === "instances" ? selected.id : selected.kind === "none" ? context.scope : null;
    const record = path && context.merged.instances.get(path);
    const head = el("div", undefined, "live-card-head");
    head.append(el("span", path ? run.view.instances[path]?.tag || localName(path) : selected.kind === "nets" ? context.netLabel(selected.id) : "Live"),
      el("span", "", "live-card-state"));
    node.appendChild(head);
    const refusal = el("div", "", "live-refusal"); refusal.dataset.liveRefused = path || "";
    let signals = [], truth = [];
    if (record?.kind === "module") {
      // A module: every tagged part in it, its signals as a station reads them.
      const parts = Object.entries(run.view.instances).filter(([one, v]) => one.startsWith(`${path}/`) && v.tag);
      for (const [one, v] of parts.sort((a, b) => a[1].tag.localeCompare(b[1].tag, undefined, {numeric: true}))) {
        const words = v.show?.position ? ["OPEN", "SHUT"] : null;
        if (v.signals?.actual) signals.push(row(v.tag, v.signals.actual, v.signals.set
          ? [writeButton(words ? "Open" : "On", v.signals.set, 1, one), writeButton(words ? "Shut" : "Off", v.signals.set, 0, one)] : [], words));
        for (const [role, slot] of Object.entries(v.show || {})) if (role === "level") truth.push(row(`${v.tag} · ${role}`, slot));
      }
      for (const [one, v] of Object.entries(run.view.instances)) if (one.startsWith(`${path}/`) && !v.tag)
        for (const [role, slot] of Object.entries(v.show || {})) truth.push(row(`${localName(one)} · ${role}`, slot));
    } else if (path && run.view.instances[path]) {
      ({signals, truth} = instanceRows(path, run.view.instances[path]));
    } else if (path) {
      ({truth} = instanceRows(path, {}));
    } else if (selected.kind === "nets" || selected.kind === "connections") {
      const net = selected.kind === "nets" ? selected.id : context.merged.connections.get(selected.id)?.net;
      const nodeId = net && context.merged.netNode.get(net)?.id;
      if (nodeId && run.view.nodes[nodeId]) truth.push(row(potentialWord(run.view.nodes[nodeId]), run.view.nodes[nodeId]));
      const flow = selected.kind === "connections" ? lineFlow([selected.id]) : null;
      if (flow) truth.push(row(`${flowWord(flow.slot)} at ${localName(flow.b?.split(":")[0] || "")}`, flow.slot));
    }
    const left = path && [...run.notSimulated.entries()].filter(([key]) => key.startsWith(`${path}|`));
    for (const [key, reason] of left || []) node.appendChild(el("p", `Not simulated in this run (${key.split("|")[1]}): ${reason}`, "live-left-out"));
    if (signals.length) {
      node.appendChild(el("h3", "Signals · what a station reads", "live-section"));
      node.appendChild(liveTable(["Signal", "Value", ""], signals));
    }
    if (truth.length) {
      node.appendChild(el("h3", `${TRUTH} Simulation · no real station has these`, "live-section truth"));
      node.appendChild(liveTable(["Variable", "Value", ""], truth));
    }
    const loops = selected.kind === "none" ? loopNames() : [];
    if (loops.length) {
      node.appendChild(el("h3", "Loops · the controller", "live-section"));
      const t = liveTable(["Loop", "Value", ""], loops.flatMap(loopRows));
      t.id = "live-loops";
      node.appendChild(t);
      const refusal = el("div", "", "live-refusal");
      refusal.dataset.liveRefused = "loops";
      node.appendChild(refusal);
    }
    if (!signals.length && !truth.length && !(left || []).length && !loops.length)
      node.appendChild(el("p", "Nothing of this is on the bus.", "live-empty"));
    node.appendChild(refusal);
    node.appendChild(el("p", "Click a value to put a probe on it.", "live-hint"));
    schedule();
    return node;
  }

  function boot(context) {
    attach();
    PFProbe.init({value, scaled, text, isTruth, known, url, color: () => document.documentElement.dataset.theme,
      changed: () => { renderBar(); if (on) drawn(); }, select: (kind, id) => ctx.pick(kind, id), clock});
    start(context);
  }
  return {boot, drawn, tab, get on() { return on; }, get state() { return run.state; }};
})();
if (typeof module !== "undefined") module.exports = PFLive;
