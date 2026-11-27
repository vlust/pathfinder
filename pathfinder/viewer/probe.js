/* Measuring: probes on a running plant, and their plot.
 *
 * A probe is put on a line, a port, a part or one value, and reads the
 * slots that thing has: a line its node's potential and the flow through
 * it, a port its potential and what flows in, a part its reading and its
 * simulated state. The panel is the trace table's sibling: it floats over
 * the drawing with registration marks, lists each probe with its value now
 * and at the cursor, and plots them over bus time.
 *
 * Quantities of different units never share an axis: there is one plot per
 * unit, a gauge pressure and an absolute one being two units, every plot
 * on the one time axis. Each probe has a colour of its own, in a fixed
 * order, and is named at the end of its line, so a line is never told by
 * its colour alone. A probe's history is what the gateway's ring still
 * holds when it is put on, then every frame the stream brings. Freezing
 * holds the picture still while the history goes on filling.
 */
const PFProbe = (() => {
  const {$, el, button, svg} = PFUI;
  // Four probes, the order their colours are given in (validated against
  // both sheets' grounds, colour-vision deficiencies included).
  const MAX = 4, KEEP = 600;
  const SPANS = [[30, "30 s"], [60, "60 s"], [120, "2 min"]];
  let live = null, frozen = null, span = 60, cursor = null, latest = NaN;
  const probes = [];

  function init(helpers) {
    live = helpers;
    const dialog = $("probes");
    dialog.addEventListener("close", () => live.changed());
  }
  const count = () => probes.length;
  const colour = probe => `var(--probe-${probe.slot + 1})`;
  const same = (a, b) => a.kind === b.kind && a.id === b.id;

  // --- Probes ---------------------------------------------------------------------
  function add(probe) {
    if (!probe?.series?.length) return null;
    probe.series = probe.series.filter(one => live.known(one.slot));
    if (!probe.series.length) return null;
    const there = probes.find(one => same(one.at, probe.at));
    if (there) { open(); return false; }
    if (probes.length >= MAX) { open(`Four probes at most: remove one to put another on.`); return false; }
    const used = new Set(probes.map(one => one.slot));
    probe.slot = [0, 1, 2, 3].find(n => !used.has(n));
    probe.n = probe.slot + 1;
    for (const one of probe.series) { one.sign ??= 1; one.t = []; one.v = []; }
    probes.push(probe);
    fill(probe);
    open();
    live.changed();
    return true;
  }
  function remove(probe) {
    probes.splice(probes.indexOf(probe), 1);
    live.changed();
    render();
  }
  // What the ring still holds of a probe's slots, over the time kept.
  async function fill(probe) {
    const slots = probe.series.map(one => one.slot);
    try {
      const response = await fetch(live.url(`live/history?slots=${slots.map(encodeURIComponent).join(",")}&seconds=${KEEP}&points=3000`), {cache: "no-store"});
      if (!response.ok) return;
      const history = await response.json();
      for (const one of probe.series) {
        const values = history.series[one.slot] || [];
        const t = [], v = [];
        history.time.forEach((time, i) => { if (time !== null && values[i] !== null) { t.push(time); v.push(values[i] * one.sign); } });
        // Frames the stream brought while the history was asked for stay.
        const after = one.t.findIndex(time => time > (t.at(-1) ?? -Infinity));
        one.t = after < 0 ? t : t.concat(one.t.slice(after));
        one.v = after < 0 ? v : v.concat(one.v.slice(after));
      }
      render();
    } catch (_) { /* The stream fills it from here on. */ }
  }
  function refill() { for (const probe of probes) fill(probe); }
  function frame(f) {
    if (Number.isFinite(latest) && f.time < latest - 1e-9) for (const probe of probes) for (const one of probe.series) { one.t = []; one.v = []; }
    latest = f.time;
    for (const probe of probes) for (const one of probe.series) {
      const v = live.value(one.slot);
      if (one.t.length && one.t.at(-1) >= f.time) continue;
      one.t.push(f.time); one.v.push(Number.isFinite(v) ? v * one.sign : NaN);
      const old = one.t.findIndex(time => time >= f.time - KEEP);
      if (old > 0) { one.t.splice(0, old); one.v.splice(0, old); }
    }
  }

  // --- On the drawing -------------------------------------------------------------
  // Each probe is marked where it was put, by its number on its colour.
  function marks(canvas) {
    const placed = [];
    for (const probe of probes) {
      let host = null, x = 0, y = 0;
      if (probe.at.kind === "edge") {
        const hit = canvas.querySelector(`g[data-edge-id="${CSS.escape(probe.at.id)}"] path.edge-hit`) ||
          [...canvas.querySelectorAll("g[data-connections]")].find(group => probe.at.connections?.length &&
            group.dataset.connections.split(" ").includes(probe.at.connections[0]))?.querySelector("path.edge-hit");
        if (hit) { const p = hit.getPointAtLength(hit.getTotalLength() / 2); host = hit.parentNode; x = p.x; y = p.y; }
      } else if (probe.at.kind === "port") {
        const node = canvas.querySelector(`[data-port-id="${CSS.escape(probe.at.id)}"]`);
        if (node) { const box = node.getBBox(); host = node.parentNode; x = box.x + box.width / 2; y = box.y; }
      } else if (probe.at.kind === "instance") {
        const group = canvas.querySelector(`g[data-instance="${CSS.escape(probe.at.id)}"], g[data-part="${CSS.escape(probe.at.id)}"]`);
        const box = group?.querySelector(":scope > rect");
        // At the part's upper right corner, clear of its caption.
        if (box) { host = group; x = Number(box.getAttribute("x") || 0) + Number(box.getAttribute("width")) + 14; y = Number(box.getAttribute("y") || 0) + 17; }
      }
      if (!host) continue;
      const mark = svg("g", {class: "live-probe-mark", "data-probe": probe.n, "data-live-added": "", transform: `translate(${x},${y})`});
      mark.append(svg("rect", {x: -12, y: -17, width: 24, height: 15, style: `fill:${colour(probe)}`}),
        svg("path", {d: "M 0 -2 V 3", style: `stroke:${colour(probe)}`}),
        svg("text", {x: 0, y: -6, "text-anchor": "middle"}, `P${probe.n}`),
        svg("title", {}, `Probe P${probe.n} · ${probe.label}`));
      mark.addEventListener("click", event => { event.stopPropagation(); open(); });
      host.appendChild(mark);
      placed.push(mark);
    }
    return placed;
  }

  // --- The panel ------------------------------------------------------------------
  function open(note = "") {
    const dialog = $("probes");
    if (!dialog.open) dialog.show();
    $("probes-note").textContent = note;
    render();
  }
  function head() {
    const bar = $("probes-head");
    const spans = el("span", undefined, "probes-spans");
    for (const [seconds, label] of SPANS) {
      const choice = button(label, () => { span = seconds; render(); }, "probes-span");
      choice.setAttribute("aria-pressed", String(span === seconds));
      spans.appendChild(choice);
    }
    const freeze = button(frozen === null ? "Freeze" : "Frozen", () => { frozen = frozen === null ? latest : null; render(); }, "probes-freeze");
    freeze.setAttribute("aria-pressed", String(frozen !== null));
    freeze.id = "probes-freeze";
    const clear = button("Clear", () => { probes.splice(0); live.changed(); render(); }, "probes-clear");
    const close = button("Close", () => $("probes").close(), "probes-close");
    bar.replaceChildren(el("span", `Measure · ${probes.length} ${probes.length === 1 ? "probe" : "probes"}`, "probes-title"),
      spans, freeze, clear, close);
  }
  // The value of a series at a time: the last sample at or before it.
  function at(one, time) {
    let lo = 0, hi = one.t.length - 1;
    if (hi < 0 || time < one.t[0]) return NaN;
    while (lo < hi) { const mid = (lo + hi + 1) >> 1; if (one.t[mid] <= time) lo = mid; else hi = mid - 1; }
    return one.v[lo];
  }
  function table() {
    const node = el("table", undefined, "pin-table probes-table");
    const line = el("tr");
    for (const name of ["Probe", "Reads", "Now", cursor === null ? "Cursor" : `At ${live.clock(cursor)}`, ""]) line.appendChild(el("th", name));
    const thead = el("thead"); thead.appendChild(line); node.appendChild(thead);
    const body = el("tbody");
    for (const probe of probes) probe.series.forEach((one, n) => {
      const tr = el("tr"); tr.dataset.probe = probe.n; tr.dataset.slot = one.slot;
      const name = el("td");
      if (!n) {
        const swatch = el("span", "", "probe-swatch"); swatch.style.background = colour(probe);
        name.append(swatch, el("span", `P${probe.n} ${probe.label}`, "probe-name"));
      }
      const now = el("td", live.text(one.slot, frozen === null ? live.value(one.slot) * one.sign : at(one, frozen)), "probe-now");
      now.dataset.probeNow = "";
      const then = el("td", cursor === null ? "" : live.text(one.slot, at(one, cursor)), "probe-cursor");
      const drop = el("td");
      if (!n) { const x = button("Remove", () => remove(probe), "probe-remove"); x.setAttribute("aria-label", `Remove probe P${probe.n}`); drop.appendChild(x); }
      tr.append(name, el("td", one.label), now, then, drop);
      body.appendChild(tr);
    });
    node.appendChild(body);
    return node;
  }
  const nice = (lo, hi, n = 4) => {
    const raw = (hi - lo) / n, mag = 10 ** Math.floor(Math.log10(raw || 1)), step = [1, 2, 2.5, 5, 10].map(k => k * mag).find(k => k >= raw) || mag * 10;
    const ticks = [];
    for (let v = Math.ceil(lo / step) * step; v <= hi + step * 1e-6; v += step) ticks.push(Number(v.toPrecision(12)));
    return {ticks, step};
  };
  // One plot per unit, on one time axis, drawn as the sheet is drawn: 1 px
  // frames and rules, mono lettering, each line named at its end.
  function plot() {
    const W = 600, LEFT = 58, RIGHT = 150, PLOT = 84, GAP = 12, AXIS = 22;
    const now = frozen ?? latest, t0 = now - span;
    const width = W - LEFT - RIGHT;
    const x = t => LEFT + (t - t0) / span * width;
    const units = [];
    for (const probe of probes) for (const one of probe.series) {
      const unit = live.scaled(one.slot, 0).unit;
      let group = units.find(u => u.unit === unit);
      if (!group) units.push(group = {unit, lines: []});
      group.lines.push({probe, one});
    }
    const height = units.length * (PLOT + GAP) + AXIS;
    const node = svg("svg", {viewBox: `0 0 ${W} ${height}`, width: W, height, class: "probes-plot", "data-units": units.map(u => u.unit).join("|")});
    if (!Number.isFinite(now)) return node;
    units.forEach((group, k) => {
      const top = k * (PLOT + GAP);
      const lines = group.lines.map(({probe, one}) => {
        const points = [];
        for (let i = 0; i < one.t.length; i++) if (one.t[i] >= t0 - span * .02 && one.t[i] <= now && Number.isFinite(one.v[i]))
          points.push([one.t[i], live.scaled(one.slot, one.v[i]).value]);
        return {probe, one, points};
      });
      const values = lines.flatMap(line => line.points.map(p => p[1]));
      const state = group.unit === "state";
      let lo = state ? 0 : Math.min(...values), hi = state ? 1 : Math.max(...values);
      if (!values.length) { lo = 0; hi = 1; }
      if (hi - lo < 1e-9) { const pad = Math.abs(hi) * .05 || .5; lo -= pad; hi += pad; }
      const pad = state ? .12 : (hi - lo) * .1; lo -= pad; hi += pad;
      const y = v => top + PLOT - (v - lo) / (hi - lo) * PLOT;
      node.appendChild(svg("rect", {x: LEFT, y: top, width, height: PLOT, class: "plot-frame"}));
      const ticks = state ? [0, 1] : nice(lo, hi, 3).ticks;
      for (const v of ticks) {
        node.appendChild(svg("path", {d: `M ${LEFT} ${y(v)} H ${LEFT + width}`, class: "plot-grid"}));
        node.appendChild(svg("text", {x: LEFT - 6, y: y(v) + 3.5, "text-anchor": "end", class: "plot-tick"},
          state ? (v ? "on" : "off") : String(Number(v.toPrecision(6)))));
      }
      node.appendChild(svg("text", {x: LEFT + 6, y: top + 12, class: "plot-unit"}, state ? "state" : group.unit));
      const ends = [];
      for (const line of lines) {
        if (!line.points.length) continue;
        const stride = Math.max(1, Math.floor(line.points.length / (width * 1.5)));
        let d = "";
        line.points.forEach((p, i) => {
          if (i % stride && i !== line.points.length - 1) return;
          const px = Math.max(LEFT, x(p[0])), py = y(p[1]);
          d += `${d ? "L" : "M"}${px.toFixed(1)},${py.toFixed(1)} `;
        });
        node.appendChild(svg("path", {d, class: "plot-line", style: `stroke:${colour(line.probe)}`, "data-probe": line.probe.n, "data-points": line.points.length}));
        const last = line.points.at(-1);
        ends.push({line, y: y(last[1]), value: last[1]});
      }
      // Each line is named at its end; names that would overlap stand apart.
      ends.sort((a, b) => a.y - b.y);
      for (let i = 1; i < ends.length; i++) ends[i].y = Math.max(ends[i].y, ends[i - 1].y + 12);
      for (const end of ends) {
        const lx = LEFT + width + 6;
        node.appendChild(svg("path", {d: `M ${lx} ${end.y} h 10`, class: "plot-key", style: `stroke:${colour(end.line.probe)}`}));
        node.appendChild(svg("text", {x: lx + 14, y: end.y + 3.5, class: "plot-name"}, `P${end.line.probe.n} ${end.line.one.label}`));
      }
      if (cursor !== null && cursor >= t0 && cursor <= now) for (const line of lines) {
        const v = at(line.one, cursor);
        if (Number.isFinite(v)) node.appendChild(svg("rect", {x: x(cursor) - 3, y: y(live.scaled(line.one.slot, v).value) - 3, width: 6, height: 6,
          class: "plot-dot", style: `fill:${colour(line.probe)}`}));
      }
    });
    // Bus time along the foot, at a step that keeps the labels apart.
    const base = units.length * (PLOT + GAP) - GAP;
    const step = [1, 2, 5, 10, 15, 30, 60].find(s => span / s <= 7) || 60;
    for (let t = Math.max(0, Math.ceil(t0 / step) * step); t <= now; t += step) {
      node.appendChild(svg("path", {d: `M ${x(t)} ${base} v 5`, class: "plot-axis"}));
      node.appendChild(svg("text", {x: x(t), y: base + 16, "text-anchor": "middle", class: "plot-tick"}, live.clock(t)));
    }
    if (cursor !== null && cursor >= t0 && cursor <= now)
      node.appendChild(svg("path", {d: `M ${x(cursor)} 0 V ${base}`, class: "plot-cursor"}));
    const hit = svg("rect", {x: LEFT, y: 0, width, height: base, class: "plot-hit"});
    hit.addEventListener("pointermove", event => {
      const box = hit.getBoundingClientRect();
      cursor = t0 + (event.clientX - box.left) / box.width * span;
      render();
    });
    hit.addEventListener("pointerleave", () => { cursor = null; render(); });
    node.appendChild(hit);
    return node;
  }
  function render() {
    const dialog = $("probes");
    if (!dialog.open) return;
    head();
    const body = $("probes-body");
    if (!probes.length) {
      body.replaceChildren(el("p", "Turn on Measure in the bar and click a line, a port or a part, or click a value in the Live tab, to put a probe on it.", "probes-empty"));
      return;
    }
    body.replaceChildren(table(), plot());
  }
  // Every frame: the panel, while it is open and not frozen.
  let shown = 0;
  function apply() {
    if (!$("probes").open || frozen !== null) return;
    const now = performance.now();
    if (now - shown < 90) return;
    shown = now;
    render();
  }
  return {init, add, frame, refill, marks, apply, open, count, get probes() { return probes; }};
})();
if (typeof module !== "undefined") module.exports = PFProbe;
