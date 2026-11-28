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
 * A frame never rebuilds a drawing. After each drawing is finished, `drawn`
 * decorates what was drawn, finding each part by its `data-instance`
 * (Schematic) or `data-part` (Layout) and each line by its
 * `data-connections`, and keeps the elements it added; every frame then
 * changes only their attributes and text. A Schematic redrawn for a click
 * (a selection, a node followed) is laid over the one shown rather than
 * replacing it (`PFUI.morph`), so its parts and lines are the same elements
 * as before: what was laid on them stays, a flowing line's animation runs
 * on, and only what is new is decorated. The same goes for the sidebar: a
 * value anywhere on the page is an element carrying `data-live-slot`, and
 * a frame rewrites its text.
 *
 * Truth is not signal. `sig/` and `ch/` are what a real station has; `model/`
 * exists only because this is a simulation. Every value from `model/` is
 * written after the one mark ◇, and every state drawn from it (a vessel's
 * level) is hatched, so the screen never suggests an operator would know it.
 *
 * The control loops a run has (`ctl/<name>.*`, from the experiment's
 * control file, `control.json`) are listed in the live card when nothing is
 * selected, and with the part they drive or measure when that is: each
 * loop's state and why, its setpoint with an entry bounded by what it
 * measures, its working setpoint, error and output, its enable, and a trend
 * of what it measures against what it is set to. While a loop runs, the
 * manual control of its drive says the loop owns it and is shut.
 *
 * A command is given in what it commands: an on/off drive by two buttons, a
 * command over a range (a proportional valve's spool, a drive's reference)
 * by a slider and a number bounded by its range, a contact the world works
 * by hand (a button, a fouled filter, a drive's fault) held or latched.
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
    sequence: null, result: null, file: null, control: null, frame: null, participants: [], state: "connecting", heard: 0,
    source: null, dropped: 0, notSimulated: new Map()};
  // What each loop measured and was set to, over the last minute, for its
  // trend: kept here so a sidebar rebuilt for a click draws it whole again.
  const trends = new Map();
  const TREND = 60;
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
    [run.view, run.report, run.experiment, run.file, run.sequence, run.result, run.control] = await Promise.all(
      ["view.json", "report.json", "experiment.json", "run.json", "sequence.json", "result.json", "control.json"].map(table));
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
    again = true;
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
      trend(frame.time);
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
  // pressure said gauge or absolute, a fraction in per cent, a length in
  // millimetres, an angle in degrees, a hydraulic flow in litres a minute.
  // What a slot is a reading of is `view.json`'s; where it says nothing,
  // the bus's unit says it.
  // A slot in bar with nothing said of it (a loop's setpoint) is no
  // pressure whose reference is known, and keeps its own unit.
  const BY_UNIT = {Pa: "pressure", m: "length", mm: "length", rad: "angle", deg: "angle", "rad/s": "angular speed",
    rpm: "angular speed", "m/s": "speed", "m3/s": "volume flow", "l/min": "volume flow", "kg/s": "mass flow", N: "force",
    kN: "force", "N.m": "torque", Hz: "frequency", A: "current"};
  // A rotating machine's speed is read in rpm; a joint's in degrees a second.
  const turning = name => run.view?.mechanism?.[String(name).replace(/^model\//, "").replace(/[.:][^/]*$/, "")]?.kind === "shaft";
  function scaled(name, v = value(name)) {
    const slot = run.slots.get(name), about = run.view?.slots?.[name], unit = slot?.unit || "";
    const quantity = about?.quantity || (slot?.kind === "bool" ? "state" : "") || BY_UNIT[unit] || "";
    const big = (x, at) => Math.abs(x) >= at;
    if (quantity === "pressure") {
      const bar = unit === "Pa" ? v / 1e5 : v;
      return {value: bar, unit: about?.reference === "gauge" ? "bar g" : "bar a", digits: big(bar, 100) ? 1 : 3};
    }
    if (quantity === "level" || quantity === "position") return {value: v * 100, unit: "%", digits: 1};
    if (quantity === "state") return {value: v, unit: "state", digits: 0};
    if (quantity === "command" || quantity === "spool") return {value: v, unit: "", digits: 2, signed: (about?.range?.[0] ?? -1) < 0};
    if (quantity === "current" && Math.abs(v) < 1) return {value: v * 1e3, unit: "mA", digits: 2};
    if (quantity === "length") { const mm = unit === "m" ? v * 1e3 : v; return {value: mm, unit: "mm", digits: big(mm, 100) ? 1 : 2}; }
    if (quantity === "angle") return {value: unit === "rad" ? v * 180 / Math.PI : v, unit: "°", digits: 1};
    if (quantity === "angular speed") {
      if (unit === "rpm") return {value: v, unit: "rpm", digits: 0};
      return turning(name) ? {value: v * 30 / Math.PI, unit: "rpm", digits: 0} : {value: v * 180 / Math.PI, unit: "°/s", digits: 1};
    }
    if (quantity === "speed") return {value: unit === "m/s" ? v * 1e3 : v, unit: "mm/s", digits: 1};
    if (quantity === "volume flow") return {value: unit === "m3/s" ? v * 6e4 : v, unit: "l/min", digits: 2};
    if (quantity === "mass flow" && about?.density) return {value: v / about.density * 6e4, unit: "l/min", digits: 2};
    // One unit per quantity, whatever the value: a plot keeps its axis.
    if (quantity === "force") return {value: v / 1e3, unit: "kN", digits: 2};
    if (quantity === "torque") return {value: v, unit: "N·m", digits: 1};
    if (quantity === "frequency") return {value: v, unit: "Hz", digits: 1};
    if (unit === "K") return {value: v, unit: "K", digits: 1};
    if (unit === "V") return {value: v, unit: "V", digits: 2};
    if (unit === "ohm") return {value: v, unit: "Ω", digits: 2};
    if (unit === "W") return {value: v, unit: "W", digits: 1};
    return {value: v, unit, digits: 3};
  }
  // Where a contact a hand works rests, as the run starts it: closed for
  // an emergency stop's NC contact, open for a push button's NO one.
  const rests = slot => (run.slots?.get(slot)?.initial ?? 0) >= .5 ? 1 : 0;
  // A hand presses a button away from where its contact rests, so an NC
  // contact closed reads released, and an NO one closed reads pressed.
  const contactWords = slot => rests(slot) ? ["RELEASED", "PRESSED"] : ["PRESSED", "RELEASED"];
  // The words a two-state value reads as, by what it belongs to: what the
  // world does by hand by its variable (a contact `closed` is pressed and
  // released, a fault or a fouling set and cleared), the signal of a part
  // a hand presses as pressed, a valve's as open or shut.
  function wordsFor(name) {
    for (const one of Object.values(run.view?.instances || {})) {
      const variable = Object.entries(one.world || {}).find(([, slot]) => slot === name)?.[0];
      if (variable) return variable === "closed" ? contactWords(name) : ["SET", "CLEAR"];
    }
    const path = Object.values(run.view?.instances || {}).find(one =>
      Object.values(one.signals || {}).includes(name) || Object.values(one.show || {}).includes(name));
    if (path?.world?.closed && Object.values(path.signals || {}).includes(name)) return contactWords(path.world.closed);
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
    // A command either way of its rest reads with its sign: +0.50, −0.50.
    const signed = s.signed && Number(shown) > 0 ? `+${shown}` : shown;
    return `${mark}${signed}${s.unit === "°" ? "°" : ` ${s.unit}`}`.trim();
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
    // A button pressed reads back as its contact's signal; a fouling or a
    // fault set by hand is read back as itself, since what it does to a
    // signal is the plant's to decide.
    for (const one of Object.values(run.view?.instances || {}))
      if (one.world?.closed === slot && one.signals?.actual) return one.signals.actual;
    return slot;
  }
  function settle() {
    for (const [slot, one] of pending) {
      const back = value(readBack(slot));
      // A command over a range reads back through its channel's scaling,
      // to within a part in ten thousand.
      if (Number.isFinite(back) && Math.abs(back - one.value) < 1e-4 * Math.max(1, Math.abs(one.value))) pending.delete(slot);
    }
  }
  // The commands a part takes: each of its signals that is set, a part
  // with several circuits one per circuit (`sig/U1.run.set`), each on/off
  // or over the range its view states.
  function commands(one = {}) {
    return Object.entries(one.signals || {}).filter(([field]) => field === "set" || field.endsWith(".set")).map(([field, slot]) => {
      const about = run.view?.slots?.[slot] || {};
      const circuit = field === "set" ? null : field.slice(0, -".set".length);
      return {field, slot, circuit, analog: about.quantity === "command", range: about.range || [0, 1],
        actual: one.signals[circuit ? `${circuit}.actual` : "actual"] || null};
    });
  }
  const commandable = path => {
    const one = run.view?.instances?.[path];
    return !!(commands(one).length || Object.keys(one?.world || {}).length);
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
    if (role === "alarm") return one.show?.alarm || one.signals?.actual || null;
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
  let clips = 0, again = false;
  // After a drawing is finished: what is new on it is decorated, what was
  // decorated and is still there keeps its decoration. A drawing that was
  // replaced has nothing left, and is decorated whole.
  function drawn() {
    if (!on) return;
    const canvas = $("canvas");
    if (again) {
      again = false;
      for (const node of canvas.querySelectorAll("[data-live-added]")) node.remove();
      for (const node of canvas.querySelectorAll("[data-live-decorated]")) delete node.dataset.liveDecorated;
      decorated = {instances: [], edges: [], marks: []};
    }
    defs(canvas);
    decorated.instances = decorated.instances.filter(entry => canvas.contains(entry.group));
    for (const edge of decorated.edges) {
      const hit = edge.group.querySelector("path.edge-hit");
      // A line that was routed again is decorated again.
      if (!canvas.contains(edge.group) || hit?.getAttribute("d") !== edge.overlay.getAttribute("d")) {
        edge.overlay.remove(); delete edge.group.dataset.liveDecorated; edge.gone = true;
      }
    }
    decorated.edges = decorated.edges.filter(edge => !edge.gone);
    for (const group of canvas.querySelectorAll("g[data-instance], g[data-part]")) decorateInstance(group);
    if (ctx.view === "schematic") for (const group of canvas.querySelectorAll("g[data-edge-id]")) decorateEdge(group);
    for (const mark of decorated.marks) mark.remove();
    decorated.marks = PFProbe.marks(canvas);
    sheetNote();
    apply();
  }
  const domainOf = group => group.dataset.domain || ctx.domain;
  // The parts a role is drawn on: every path of the symbol that names it.
  const partsOf = (art, name) => name ? [...art.querySelectorAll(`[data-symbol-part="${CSS.escape(name)}"]`)] : [];
  function decorateInstance(group) {
    const path = group.dataset.instance || group.dataset.part;
    if (!path || group.dataset.liveDecorated || group.dataset.mech) return;
    const one = run.view.instances[path];
    const left = run.notSimulated.get(`${path}|${domainOf(group)}`);
    if (!one && !left) return;
    group.dataset.liveDecorated = "true";
    const entry = {group, path, one, parts: {}, moves: {}, texts: {}, level: null, chip: null};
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
        const parts = partsOf(art, spec.part);
        if (parts.length) { entry.parts[role] = parts; for (const part of parts) part.dataset.liveRole = role; }
        if (role === "level" && parts.length && spec.fill) {
          const [x, y, w, h] = spec.fill, id = `pf-live-clip-${++clips}`;
          const clip = svg("clipPath", {id, "data-live-added": ""});
          clip.appendChild(svg("path", {d: parts[0].getAttribute("d")}));
          const fill = svg("rect", {x, y: y + h, width: w, height: 0, "clip-path": `url(#${id})`,
            class: `live-level ${isTruth(slot) ? "truth" : ""}`, "data-live-added": ""});
          const outline = svg("path", {d: parts[0].getAttribute("d"), class: "live-outline", "data-live-added": ""});
          parts[0].after(clip, fill, outline);
          entry.level = {fill, y, h, slot};
        }
        // A part that moves with its state: a spool shifting across its
        // envelopes, a piston along its barrel with its rod stretched behind
        // it to the eye.
        if ((role === "spool" || role === "stroke") && parts.length && spec.travel) {
          for (const part of parts) part.dataset.liveOwns = "transform";
          const stretch = partsOf(art, spec.stretch).map(node => {
            node.dataset.liveOwns = "transform";
            const box = node.getBBox();
            return {node, x0: box.x, x1: box.x + box.width};
          });
          entry.moves[role] = {parts, travel: spec.travel, stretch, slot};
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
      const slot = one.signals?.actual || Object.values(one.signals || {}).find(name => name.endsWith(".actual")) || Object.values(one.show || {})[0];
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
  // A line that is a net nothing builds (a fixing, a manifold's gallery):
  // the flow into the first port on it that has one.
  function netFlow(net) {
    const port = ctx.merged.design.ports.find(one => one.net === net && run.view.ports[one.id]?.flow && known(run.view.ports[one.id].flow));
    return port ? {slot: run.view.ports[port.id].flow, sign: 1, a: null, b: port.id} : null;
  }
  function decorateEdge(group) {
    if (group.dataset.liveDecorated) return;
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
    const domain = [...group.querySelectorAll(".edge")].map(node => PF.DOMAINS.find(one => node.classList.contains(one))).find(Boolean) || ctx.domain;
    const electrical = domain === "electrical";
    const overlay = svg("path", {d, class: `live-flow ${domain}`, "data-live-added": ""});
    hit.before(overlay);
    group.dataset.liveDecorated = "true";
    decorated.edges.push({group, overlay, slot: flow.slot, sign: flow.sign * (forward ? 1 : -1), electrical});
  }
  // What the run leaves out, said over the sheet it concerns: a domain the
  // run does not simulate says so, with the way into the whole report. A
  // stream that is gone says so over every sheet.
  function sheetNote() {
    const note = $("live-sheet-note");
    const off = run.experiment?.electrical === "off" && ctx.view === "schematic" && ctx.domain === "electrical";
    const lost = run.state === "lost";
    note.hidden = !off && !lost;
    note.dataset.state = lost ? "lost" : "off";
    if (lost) { note.textContent = `Stream lost · what is struck out is the last heard, at T ${clock(value("sim/time"))} · reconnecting`; return; }
    if (!off) return;
    const traced = (run.report?.power || []).length;
    note.replaceChildren(el("span", `Depth ${DEPTHS.off.toLowerCase()} · no wire, supply or input is simulated: every signal reaches the plant through its circuit's scaling${traced ? ` · ${traced} power ${traced === 1 ? "circuit" : "circuits"} traced, not simulated` : ""}`),
      reportButton("What this run leaves out"));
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
      const raw = value(edge.slot), m = raw * edge.sign;
      // How much flows, in what a screen reads it in: a hydraulic line in
      // l/min, a gas line in kg/s, a wire in amperes.
      const s = scaled(edge.slot, Math.abs(raw)), litres = !edge.electrical && s.unit === "l/min";
      const floor = edge.electrical ? 1e-5 : litres ? .05 : 1e-4, size = litres ? s.value : Math.abs(raw);
      const way = !Number.isFinite(m) || size < floor ? "none" : m > 0 ? "forward" : "back";
      edge.group.dataset.liveFlow = way;
      if (way !== "none") edge.overlay.style.animationDuration = `${Math.max(.35, 1.8 - .35 * Math.log10(size / floor)).toFixed(2)}s`;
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
    // A slider follows what its signal is commanded, while nobody holds it.
    for (const node of document.querySelectorAll("input[data-live-follow]")) {
      if (document.activeElement === node || node.dataset.held) continue;
      const v = value(node.dataset.liveFollow);
      if (Number.isFinite(v)) node.value = String(Number(v.toPrecision(6)));
    }
    for (const node of document.querySelectorAll("[data-live-owner]")) applyOwner(node);
    for (const node of document.querySelectorAll("[data-live-reason]")) {
      const state = text(`ctl/${node.dataset.liveReason}.state`);
      node.textContent = REASONS[state] || "";
      node.closest("tr")?.setAttribute("data-loop-state", state);
    }
    for (const node of document.querySelectorAll("[data-live-refused]"))
      node.textContent = refused.has(node.dataset.liveRefused) ? `Refused · ${refused.get(node.dataset.liveRefused)}` : "";
    for (const node of document.querySelectorAll("[data-live-trend]")) drawTrend(node);
    PFProbe.apply();
    PFMechanism.apply();
    renderClock();
  }
  // The range a stroke is shown against: its part's stroke.
  const span = slot => run.view?.slots?.[slot]?.range;
  function applyInstance({group, path, one = {}, parts, moves, texts, level, chip}) {
    if (parts.position) {
      const pos = value(roleSlot(one, "position"));
      for (const part of parts.position) part.dataset.liveState = !Number.isFinite(pos) ? "unknown" : pos > .98 ? "open" : pos < .02 ? "shut" : "moving";
    }
    const set = one.signals?.set, actual = one.signals?.actual;
    let commandState = "";
    if (set && actual) {
      const analog = run.view.slots?.[set]?.quantity === "command";
      const differs = analog ? Math.abs(value(set) - value(actual)) > 1e-3 : (value(set) >= .5) !== (value(actual) >= .5);
      commandState = pending.has(set) ? "pending" : differs ? "differs" : "agrees";
      group.dataset.liveCommand = commandState;
    }
    const paint = (role, state) => { for (const part of parts[role] || []) part.dataset.liveState = state; };
    if (parts.command) paint("command", value(set) >= .5 ? "on" : "off");
    if (parts.on) paint("on", value(roleSlot(one, "on")) >= .5 ? "on" : "off");
    if (parts.alarm) paint("alarm", value(roleSlot(one, "alarm")) >= .5 ? "alarm" : "off");
    // A machine runs while it turns; a valve passes while oil goes through.
    if (parts.speed) { const s = scaled(one.show.speed, Math.abs(value(one.show.speed))); paint("speed", !Number.isFinite(s.value) ? "unknown" : s.value > (s.unit === "rpm" ? 5 : .5) ? "running" : "stopped"); }
    if (parts.flow) { const s = scaled(one.show.flow, Math.abs(value(one.show.flow))); paint("flow", !Number.isFinite(s.value) ? "unknown" : s.value > (s.unit === "l/min" ? .05 : 1e-4) ? "passing" : "closed"); }
    for (const [role, move] of Object.entries(moves)) {
      const v = value(move.slot), range = span(move.slot);
      // A spool from -1 to 1 shifts one envelope either way; a stroke from
      // retracted to its full stroke runs the piston the barrel's length.
      const f = role === "spool" ? Math.max(-1, Math.min(1, v)) : range ? Math.max(0, Math.min(1, (v - range[0]) / (range[1] - range[0]))) : NaN;
      if (!Number.isFinite(f)) continue;
      const dx = f * move.travel;
      for (const part of move.parts) part.setAttribute("transform", `translate(${dx.toFixed(2)},0)`);
      for (const {node, x0, x1} of move.stretch) {
        const k = Math.max(0, (x1 - x0 - dx) / ((x1 - x0) || 1));
        node.setAttribute("transform", `translate(${x1},0) scale(${k.toFixed(4)},1) translate(${-x1},0)`);
      }
      if (role === "spool") for (const part of move.parts) part.dataset.liveState = f > .02 ? "a" : f < -.02 ? "b" : "centre";
    }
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
  // Whether a click in Operate is one command or a choice: a part with one
  // on/off drive is toggled; one with a command over a range, or several
  // commands (a drive's run and its reference), offers them where it was
  // clicked.
  const offers = path => commands(run.view.instances[path] || {}).some(one => one.analog) || commands(run.view.instances[path] || {}).length > 1;
  function attach() {
    const canvas = $("canvas");
    canvas.addEventListener("pointerdown", event => {
      if (!on || tool !== "operate" || event.button !== 0) return;
      const path = target(event), slot = path && worldSlot(path);
      if (!slot || offers(path) || commands(run.view.instances[path]).length) return;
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
        if (offers(path) || (worldSlot(path) && commands(run.view.instances[path]).length)) offer(path, event);
        else if (!worldSlot(path)) command(path);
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
    document.addEventListener("keydown", event => { if (event.key === "Escape") closeOffer(); });
    document.addEventListener("pointerdown", event => {
      const box = $("live-offer");
      if (box && !box.hidden && !box.contains(event.target) && !event.target.closest?.("#canvas")) closeOffer();
    }, true);
  }
  // What a part offers in Operate, beside where it was clicked: every
  // command it takes, as its live card has them.
  function offer(path, event) {
    let box = $("live-offer");
    if (!box) {
      box = el("div", undefined, "live-offer");
      box.id = "live-offer"; box.setAttribute("role", "dialog");
      document.body.appendChild(box);
    }
    const one = run.view.instances[path];
    const close = button("Close", closeOffer, "live-command");
    const head = el("div", undefined, "live-offer-head");
    head.append(el("span", one.tag || localName(path)), close);
    const rows = commandRows(path, one);
    box.replaceChildren(head, liveTable(["Command", "Now", ""], rows));
    const refusal = el("div", "", "live-refusal"); refusal.dataset.liveRefused = path;
    box.appendChild(refusal);
    box.dataset.offer = path;
    box.hidden = false;
    // Beside the part, not over it: to its right where there is room, else
    // to its left, so what is commanded stays in sight.
    const part = event.target.closest?.("g[data-instance], g[data-part]")?.getBoundingClientRect();
    const at = part || {left: event.clientX, right: event.clientX, top: event.clientY};
    const x = at.right + 16 + box.offsetWidth < window.innerWidth - 8 ? at.right + 16 : at.left - 16 - box.offsetWidth;
    const y = Math.min(window.innerHeight - box.offsetHeight - 20, at.top);
    Object.assign(box.style, {left: `${Math.max(8, x)}px`, top: `${Math.max(8, y)}px`});
    schedule();
  }
  function closeOffer() { const box = $("live-offer"); if (box) { box.hidden = true; delete box.dataset.offer; } }

  // --- Probes ---------------------------------------------------------------------
  // A probe is a name, where it sits on the drawing, and the slots it reads.
  // A mount reads where it is and what holds it there: x, y and phi, and the
  // force and torque on it; a port of one potential and one flow reads those.
  const VALUES = [["x", "x"], ["y", "y"], ["phi", "phi"], ["fx", "fx in"], ["fy", "fy in"], ["tau", "tau in"]];
  function portSeries(port) {
    if (Object.keys(port?.values || {}).length) {
      const named = VALUES.filter(([name]) => port.values[name]).map(([name, label]) => ({slot: port.values[name], label}));
      const others = Object.entries(port.values).filter(([name]) => !VALUES.some(([one]) => one === name)).map(([name, slot]) => ({slot, label: name}));
      return [...named, ...others];
    }
    const series = [];
    if (port?.potential) series.push({slot: port.potential, label: potentialWord(port.potential)});
    if (port?.flow) series.push({slot: port.flow, label: `${flowWord(port.flow)} in`});
    return series;
  }
  function probeOfEdge(group) {
    const ids = (group.dataset.connections || "").split(" ").filter(Boolean);
    const net = (group.dataset.nets || "").split(" ").filter(Boolean)[0];
    const node = net && ctx.merged.netNode.get(net)?.id;
    let series = [];
    if (node && run.view.nodes[node]) series.push({slot: run.view.nodes[node], label: potentialWord(run.view.nodes[node])});
    const flow = ids.length ? lineFlow(ids) : null;
    // Its flow is said from one end to the other, so a sign reads as a way.
    const end = id => localName(String(id).split(":")[0]);
    if (flow) series.push({slot: flow.slot, sign: flow.sign, label: `${flowWord(flow.slot)} ${end(flow.a)}→${end(flow.b)}`});
    // A line nothing builds has no node of its own on the bus: a fixing is
    // read at the first mount on it, which is where everything on it is.
    if (!series.length && net) {
      const port = ctx.merged.design.ports.find(one => one.net === net && run.view.ports[one.id]);
      if (port) series = portSeries(run.view.ports[port.id]).map(one => ({...one, label: `${localName(port.instance)}:${port.name} ${one.label}`}));
    }
    return {at: {kind: "edge", id: group.dataset.edgeId, connections: ids, net},
      label: net ? ctx.netLabel(net) : group.dataset.edgeId, series};
  }
  function probeOfPort(id) {
    return {at: {kind: "port", id}, label: `${localName(id.split(":")[0])}:${id.split(":").slice(1).join(":")}`,
      series: portSeries(run.view.ports[id])};
  }
  function probeOfInstance(path) {
    const one = run.view.instances[path] || {}, series = [];
    for (const [field, slot] of Object.entries(one.signals || {}))
      if (field.endsWith("actual") && run.view.slots?.[slot]?.quantity !== "state") series.push({slot, label: field === "actual" ? "reads" : field.replace(/\.actual$/, "")});
    for (const [role, slot] of Object.entries(one.show || {})) if (role !== "position") series.push({slot, label: role});
    return {at: {kind: "instance", id: path}, label: one.tag || localName(path), series};
  }
  function probeOfSlot(slot, label) {
    return {at: {kind: "slot", id: slot}, label, series: [{slot, label: slot.split(".").at(-1)}]};
  }
  const potentialWord = slot => ({pressure: "p", voltage: "v", temperature: "T", length: "x", "angular speed": "w"})[run.view.slots?.[slot]?.quantity] || "potential";
  const flowWord = slot => ({"mass flow": "flow", "volume flow": "flow", current: "i", "heat flow": "Q", force: "f", torque: "tau"})[run.view.slots?.[slot]?.quantity] || "flow";

  // --- The bar --------------------------------------------------------------------
  // What each depth simulates of the electrical side; the fluidics, the
  // mechanics and every part's function are simulated at all three.
  const DEPTHS = {off: "Electrical off", ideal: "Wired · ideal", resistive: "Wired · resistive"};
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
      cell("live-depth", el("span", "Depth", "live-key"), reportButton(DEPTHS[run.experiment?.electrical] || run.experiment?.electrical || "—", "live-depth-value")),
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
    const controls = el("td", undefined, "live-controls");
    tr.append(keyCell, valueCell, controls);
    tr.addEventListener("click", event => {
      if (event.target.closest("button, input")) return;
      PFProbe.add(probeOfSlot(slot, `${key}`));
    });
    // A command over a range, and three commands or more, take the width
    // of the card, on a line of their own under the value, so the name and
    // the value keep theirs.
    if (extra.some(node => node.classList?.contains("live-slider")) || extra.filter(node => node.tagName === "BUTTON").length >= 3) {
      const below = el("tr", undefined, "live-entry-row"), cell = el("td", undefined, "live-controls wide");
      cell.colSpan = 3; cell.append(...extra);
      below.appendChild(cell);
      tr.classList.add("live-row-entry");
      const both = document.createDocumentFragment();
      both.append(tr, below);
      return both;
    }
    controls.append(...extra);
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
  // Pressed while held: away from where the contact rests, and back to it
  // when let go.
  function holdButton(label, slot, about, rest = 0) {
    const pressed = 1 - rest;
    const control = button(label, () => {}, "live-command");
    control.dataset.liveWrite = slot; control.dataset.liveValue = String(pressed);
    control.addEventListener("pointerdown", () => write(slot, pressed, about));
    for (const name of ["pointerup", "pointerleave", "pointercancel"]) control.addEventListener(name, () => {
      if (pending.get(slot)?.value === pressed || (value(slot) >= .5 ? 1 : 0) === pressed) write(slot, rest, about);
    });
    control.title = "Pressed while held";
    return control;
  }
  const humanize = word => String(word).replace(/[-_]+/g, " ").replace(/^./, c => c.toUpperCase());
  // The loop that drives a slot, from the run's control table.
  const loopDriving = slot => (run.control?.loops || []).find(one => one.drive === slot) || null;
  // A drive a running loop writes is the loop's: its manual control says
  // so and is shut until the loop is put back in manual.
  function ownerNote(slot) {
    const note = el("span", "", "live-owner");
    note.dataset.liveOwner = slot; note.hidden = true;
    return note;
  }
  function applyOwner(node) {
    const loop = loopDriving(node.dataset.liveOwner);
    const owned = !!loop && value(`ctl/${loop.name}.enable`) >= .5;
    node.hidden = !owned;
    node.textContent = owned ? `Owned by loop ${loop.name}` : "";
    node.title = owned ? `Loop ${loop.name} writes this drive while it is enabled: put it in manual to command it by hand` : "";
    const holder = node.closest("tr, .live-offer");
    for (const control of holder?.querySelectorAll(`[data-live-write="${CSS.escape(node.dataset.liveOwner)}"], input[data-live-follow="${CSS.escape(node.dataset.liveOwner)}"], button[data-live-set="${CSS.escape(node.dataset.liveOwner)}"]`) || [])
      control.disabled = owned;
    holder?.classList.toggle("live-owned", owned);
  }
  // A command over a range: a slider and a number, both bounded by it, and
  // the rest it returns to. The slider commands where it is let go; the
  // number where Set or Enter is pressed. Nothing outside the range is sent.
  function analogEntry(slot, [lo, hi], about) {
    const step = (hi - lo) / 200;
    const clamp = v => Math.min(hi, Math.max(lo, v));
    const slider = el("input", undefined, "live-slider");
    Object.assign(slider, {type: "range", min: String(lo), max: String(hi), step: String(step)});
    slider.dataset.liveFollow = slot;
    slider.setAttribute("aria-label", `${about} command, ${lo} to ${hi}`);
    const number = el("input", undefined, "live-entry");
    Object.assign(number, {type: "number", min: String(lo), max: String(hi), step: String(step), placeholder: `${lo} … ${hi}`});
    number.dataset.liveFollow = slot; number.dataset.liveEntry = slot;
    number.setAttribute("aria-label", `${about} command in its range ${lo} to ${hi}`);
    const send = v => { if (Number.isFinite(v)) write(slot, Number(clamp(v).toPrecision(6)), about); };
    slider.addEventListener("pointerdown", () => { slider.dataset.held = "true"; });
    slider.addEventListener("input", () => { number.value = slider.value; });
    slider.addEventListener("change", () => { delete slider.dataset.held; send(Number(slider.value)); });
    number.addEventListener("keydown", event => { if (event.key === "Enter") send(Number(number.value)); });
    const set = button("Set", () => { if (number.value !== "") send(Number(number.value)); }, "live-command");
    set.dataset.liveSet = slot;
    const rest = lo < 0 && hi > 0 ? 0 : lo;
    return [slider, number, set, writeButton(lo < 0 && hi > 0 ? "Centre" : "Zero", slot, rest, about)];
  }
  // A part's commands as rows: each command it takes, then what the world
  // does to it by hand.
  function commandRows(path, one) {
    const rows = [], words = one.show?.position ? ["OPEN", "SHUT"] : null;
    for (const command of commands(one)) {
      const key = command.circuit ? `${humanize(command.circuit)} · set` : "Set";
      const controls = command.analog ? analogEntry(command.slot, command.range, one.tag || localName(path))
        : [writeButton(words ? "Open" : "On", command.slot, 1, path), writeButton(words ? "Shut" : "Off", command.slot, 0, path)];
      rows.push(row(key, command.slot, [...controls, ownerNote(command.slot)], command.analog ? null : words));
    }
    // A contact the world works: pressed while held, as a button is, kept
    // pressed, as a latching emergency stop is, and released; a fouled
    // element or a fault set and left, and cleared.
    for (const [variable, slot] of Object.entries(one.world || {})) {
      if (variable === "closed") {
        const rest = rests(slot);
        rows.push(row(`By hand · ${variable}`, slot, [holdButton("Press", slot, path, rest),
          writeButton("Keep pressed", slot, 1 - rest, path), writeButton("Release", slot, rest, path)], contactWords(slot)));
      } else rows.push(row(`By hand · ${variable}`, slot, [writeButton("Set", slot, 1, path), writeButton("Clear", slot, 0, path)],
        ["SET", "CLEAR"]));
    }
    return rows;
  }
  function instanceRows(path, one) {
    const signals = commandRows(path, one), truth = [];
    const words = one.show?.position ? ["OPEN", "SHUT"] : null;
    for (const [field, slot] of Object.entries(one.signals || {})) if (field === "actual" || field.endsWith(".actual"))
      signals.push(row(field === "actual" ? "Actual" : `${humanize(field.replace(/\.actual$/, ""))} · actual`, slot, [],
        run.view.slots?.[slot]?.quantity === "command" ? null : words));
    for (const [role, slot] of Object.entries(one.show || {})) truth.push(row(role, slot));
    for (const [id, port] of Object.entries(run.view.ports)) if (id.startsWith(`${path}:`)) {
      const name = id.slice(path.length + 1);
      for (const one of portSeries(port)) truth.push(row(`${name} · ${one.label}`, one.slot));
    }
    return {signals, truth};
  }
  // The control loops on the bus, by their setpoint slots.
  const loopNames = () => (run.layout?.slots || []).map(slot => slot.name.match(/^ctl\/(.+)\.setpoint$/)?.[1]).filter(Boolean);
  const loopTable = name => (run.control?.loops || []).find(one => one.name === name) || null;
  // The range a setpoint is bounded by: what its measurement can read.
  function loopRange(name) {
    const measure = loopTable(name)?.measure;
    return measure ? run.view?.slots?.[measure]?.range || null : null;
  }
  // Why a loop is in the state it is, in words.
  const REASONS = {off: "manual: its drive is the operator's", on: "in control", limited: "in control, its output at a limit",
    measure_low: "tripped: its measurement is below its valid band, its drive at the safe value",
    measure_high: "tripped: its measurement is above its valid band, its drive at the safe value",
    measure_lost: "tripped: its measurement is lost, its drive at the safe value"};
  function setpointEntry(name) {
    const slot = `ctl/${name}.setpoint`, unit = run.slots.get(slot)?.unit || "", range = loopRange(name);
    const input = el("input", undefined, "live-entry");
    Object.assign(input, {type: "number", step: "any", placeholder: range ? `${range[0]}–${range[1]}` : unit});
    if (range) Object.assign(input, {min: String(range[0]), max: String(range[1])});
    input.dataset.loopEntry = name;
    input.setAttribute("aria-label", `${name} setpoint in ${unit || "its unit"}${range ? `, ${range[0]} to ${range[1]}` : ""}`);
    const set = () => {
      const v = Number(input.value);
      if (input.value === "" || !Number.isFinite(v)) return;
      write(slot, range ? Math.min(range[1], Math.max(range[0], v)) : v, "loops");
    };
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
    // Why it is in that state, on a line of its own under it.
    const reason = el("tr", undefined, "live-reason-row"), cell = el("td");
    cell.colSpan = 3;
    const why = el("span", "", "live-reason"); why.dataset.liveReason = name;
    cell.appendChild(why); reason.appendChild(cell);
    rows.push(reason);
    if (has("setpoint")) rows.push(row("Setpoint", at("setpoint"), setpointEntry(name)));
    const drive = loopTable(name)?.drive, driven = drive && Object.values(run.view?.instances || {}).find(one => Object.values(one.signals || {}).includes(drive));
    for (const [field, key] of [["working", "Working"], ["measure", "Measure"], ["error", "Error"], ["output", driven?.tag ? `Output · ${driven.tag}` : "Output"]])
      if (has(field)) rows.push(row(key, at(field)));
    if (has("enable")) rows.push(row("Enable", at("enable"),
      [writeButton("Enable", at("enable"), 1, "loops"), writeButton("Manual", at("enable"), 0, "loops")], ["ON", "MANUAL"]));
    // A trend of what it measures against what it is set to.
    if (has("measure")) {
      const tr = el("tr", undefined, "live-trend-row"), td = el("td");
      td.colSpan = 3;
      const plot = svg("svg", {viewBox: "0 0 300 54", width: 300, height: 54, class: "live-trend", "data-live-trend": name});
      td.appendChild(plot); tr.appendChild(td);
      rows.push(tr);
    }
    return rows;
  }
  // Each frame: what each loop measured and was working to.
  function trend(time) {
    for (const name of loopNames()) {
      if (!trends.has(name)) trends.set(name, []);
      const points = trends.get(name);
      if (points.length && points.at(-1).t > time) points.splice(0);
      const working = value(`ctl/${name}.working`);
      points.push({t: time, measure: value(`ctl/${name}.measure`), set: Number.isFinite(working) ? working : value(`ctl/${name}.setpoint`)});
      while (points.length && points[0].t < time - TREND) points.shift();
    }
  }
  function drawTrend(node) {
    const points = trends.get(node.dataset.liveTrend) || [];
    const W = 300, H = 54, L = 4, R = 4;
    const values = points.flatMap(p => [p.measure, p.set]).filter(Number.isFinite);
    if (!values.length) return;
    let lo = Math.min(...values), hi = Math.max(...values);
    if (hi - lo < 1e-9) { lo -= 1; hi += 1; }
    const pad = (hi - lo) * .12; lo -= pad; hi += pad;
    const t1 = points.at(-1).t, t0 = t1 - TREND;
    const x = t => L + (t - t0) / TREND * (W - L - R), y = v => H - 12 - (v - lo) / (hi - lo) * (H - 16);
    const line = key => points.filter(p => Number.isFinite(p[key])).map((p, i) => `${i ? "L" : "M"}${x(p.t).toFixed(1)},${y(p[key]).toFixed(1)}`).join(" ");
    const unit = scaled(`ctl/${node.dataset.liveTrend}.measure`, 0).unit;
    let [set, measure, label] = ["set", "measure", "label"].map(kind => node.querySelector(`[data-trend="${kind}"]`));
    if (!set) {
      node.append(svg("rect", {x: L, y: 2, width: W - L - R, height: H - 14, class: "live-trend-frame"}),
        set = svg("path", {class: "live-trend-set", "data-trend": "set"}), measure = svg("path", {class: "live-trend-measure", "data-trend": "measure"}),
        label = svg("text", {x: L + 2, y: H - 2, class: "live-trend-label", "data-trend": "label"}));
    }
    set.setAttribute("d", line("set")); measure.setAttribute("d", line("measure"));
    label.textContent = `${TREND} s · ${Number(lo.toPrecision(4))}–${Number(hi.toPrecision(4))} ${unit} · measure, - - set`;
  }
  // The loops a part takes part in: it is a loop's drive or its measurement.
  function loopsOf(one) {
    const slots = new Set(Object.values(one?.signals || {}));
    return (run.control?.loops || []).filter(loop => slots.has(loop.drive) || slots.has(loop.measure)).map(loop => loop.name);
  }
  function loopsSection(node, names) {
    node.appendChild(el("h3", "Loops · the controller", "live-section"));
    const t = liveTable(["Loop", "Value", ""], names.flatMap(loopRows));
    t.id = "live-loops";
    node.appendChild(t);
    const refusal = el("div", "", "live-refusal");
    refusal.dataset.liveRefused = "loops";
    node.appendChild(refusal);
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
        if (v.signals?.actual) signals.push(row(v.tag, v.signals.actual, v.signals.set && !commands(v)[0]?.analog
          ? [writeButton(words ? "Open" : "On", v.signals.set, 1, one), writeButton(words ? "Shut" : "Off", v.signals.set, 0, one)] : [],
          run.view.slots?.[v.signals.actual]?.quantity === "command" ? null : words));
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
    // A device's channels as its terminal sets and reads them, from the
    // bus alone: an I/O terminal draws no symbol and states no display
    // role, and what it puts out and reads in is still on the bus.
    if (path && record?.kind !== "module") for (const slot of run.layout?.slots || []) if (slot.name.startsWith(`ch/${path}.`))
      signals.push(row(`Channel ${slot.name.slice(path.length + 4).replace(/\.(set|actual)$/, " · $1")}`, slot.name));
    const left = path && [...run.notSimulated.entries()].filter(([key]) => key.startsWith(`${path}|`));
    for (const [key, reason] of left || []) node.appendChild(el("p", `Not simulated in this run (${key.split("|")[1]}): ${reason}`, "live-left-out"));
    if (signals.length) {
      node.appendChild(el("h3", "Signals · what a station reads", "live-section"));
      node.appendChild(liveTable(["Signal", "Value", ""], signals));
    }
    // Where a mechanism stands in or under this scope: its side view is the
    // Layout of the scope its ground is a part of, which an operator at the
    // top of a plant would not find by the tree alone.
    if (selected.kind === "none") {
      const stands = [...new Set(Object.entries(run.view.mechanism || {})
        .filter(([part, one]) => one.kind === "ground" && part.startsWith(`${context.scope}/`))
        .map(([part]) => part.slice(0, part.lastIndexOf("/"))))].sort()
        .filter(scope => scope !== context.scope || context.view !== "layout");
      if (stands.length) {
        node.appendChild(el("h3", "Mechanism · side view, moving", "live-section"));
        const list = el("div", undefined, "live-mechanisms");
        for (const scope of stands) {
          const open = button(scope === context.scope ? "Show its side view" : `${localName(scope)} · side view`, () => {
            if (scope !== context.scope) context.enter(scope);
            context.setView("layout");
          }, "live-command");
          open.dataset.liveMechanism = scope; open.title = `The Layout of ${scope}: the mechanism drawn to scale, moving with the run`;
          list.appendChild(open);
        }
        node.appendChild(list);
      }
    }
    const loops = selected.kind === "none" ? loopNames() : path && run.view.instances[path] ? loopsOf(run.view.instances[path]) : [];
    if (loops.length) loopsSection(node, loops);
    if (truth.length) {
      node.appendChild(el("h3", `${TRUTH} Simulation · no real station has these`, "live-section truth"));
      node.appendChild(liveTable(["Variable", "Value", ""], truth));
    }
    if (!signals.length && !truth.length && !(left || []).length && !loops.length)
      node.appendChild(el("p", "Nothing of this is on the bus.", "live-empty"));
    node.appendChild(refusal);
    if (selected.kind === "none") node.appendChild(reportButton("What this run simulates and leaves out", "live-report-open"));
    node.appendChild(el("p", "Click a value to put a probe on it.", "live-hint"));
    schedule();
    return node;
  }

  // --- The report -----------------------------------------------------------------
  // What the compile says of the run, on the screen: what its depth leaves
  // out, what each simulated class leaves out, the power circuits traced
  // and not simulated, what was anchored to the world, where the mechanism
  // started and who said so, and the findings.
  function reportButton(label, className = "live-report-link") {
    const node = button(label, openReport, className);
    node.dataset.liveReport = "";
    node.title = "What this run simulates, what it leaves out, and what its compile found";
    return node;
  }
  // A part by its name, and the tag its signal has where that differs.
  const tagOf = path => {
    const tag = run.view?.instances?.[path]?.tag;
    return tag && tag !== localName(path) ? `${localName(path)} (${tag})` : localName(path);
  };
  function openReport() {
    let dialog = $("live-report");
    if (!dialog) {
      dialog = el("dialog", undefined, "live-report");
      dialog.id = "live-report";
      document.body.appendChild(dialog);
    }
    const report = run.report || {};
    const head = el("div", undefined, "trace-head live-report-head");
    head.append(el("span", `What this run simulates · ${DEPTHS[run.experiment?.electrical] || report.electrical || "—"}`, "probes-title"),
      button("Close", () => dialog.close(), "probes-close"));
    const section = (title, items) => {
      if (!items.length) return [];
      const list = el("ul", undefined, "live-report-list");
      for (const item of items) { const li = el("li"); li.append(...[item].flat()); list.appendChild(li); }
      return [el("h3", title, "live-section"), list];
    };
    const leaves = report.leaves_out || [];
    const depth = leaves.filter(one => one.of === "depth").map(one => one.what);
    const byClass = leaves.filter(one => one.of !== "depth").map(one =>
      [el("b", `${one.of.replace(/^PF\./, "")}`), ` (${(one.instances || []).map(tagOf).join(", ")}): ${one.what}`]);
    const power = (report.power || []).map(one => {
      const phases = Object.entries(one.phases || {}).map(([to, from]) => `${from}→${to}`).join(" ");
      return `${tagOf(one.component)} ${one.circuit} from ${tagOf(one.from)} ${one.feed}: ${phases || "no phase"} · ${one.fed ? "fed" : "not fed"} · traced, not simulated`;
    });
    const anchors = (report.anchors || []).map(one => `${one.ports.join(", ")} held to the world at x ${(one.x * 1e3).toFixed(0)} mm, y ${(one.y * 1e3).toFixed(0)} mm`);
    // A joint's angle, a stroke, and a shut-in chamber's pressure, which
    // the statics give so the pose holds from the first step.
    const posed = one => one.variable === "angle" ? `angle ${(one.value * 180 / Math.PI).toFixed(2)}°`
      : one.variable === "s" ? `stroke ${(one.value * 1e3).toFixed(1)} mm`
      : /^p[A-Z]?$/.test(one.variable) ? `${one.variable} ${(one.value / 1e5).toFixed(2)} bar a` : `${one.variable} ${one.value}`;
    const pose = (report.pose || []).map(one => `${tagOf(one.instance)} ${posed(one)} · ${{run: "stated by the run", drawn: "as the sheet draws it",
      solved: "solved from the others", statics: "what holds the pose, by the statics"}[one.stated] || one.stated}`);
    const open = [...(report.open || []), ...(report.left_out || [])].map(one => `${tagOf(one.instance)} (${one.domain}): ${one.reason || "left out of the plant"}`);
    const findings = (report.findings || []).map(one => [el("span", one.outcome, `live-outcome ${one.outcome}`), ` ${one.message}`]);
    const body = el("div", undefined, "live-report-body");
    body.append(...section("This depth leaves out", depth), ...section("Each simulated class leaves out", byClass),
      ...section("Power, traced along the wiring and not simulated", power), ...section("Held to the world", anchors),
      ...section("Where the mechanism started", pose), ...section("Not simulated", open), ...section(`Findings · ${findings.length}`, findings));
    if (!body.children.length) body.appendChild(el("p", "This run's report says nothing is left out.", "live-empty"));
    dialog.replaceChildren(head, body);
    if (!dialog.open) dialog.show();
  }

  function boot(context) {
    attach();
    PFProbe.init({value, scaled, text, isTruth, known, url, color: () => document.documentElement.dataset.theme,
      changed: () => { renderBar(); if (on) drawn(); }, select: (kind, id) => ctx.pick(kind, id), clock});
    start(context);
  }
  return {boot, drawn, tab, value, text, known, scaled, get on() { return on; }, get state() { return run.state; },
    get view() { return run.view; }, get report() { return run.report; }};
})();
if (typeof module !== "undefined") module.exports = PFLive;
