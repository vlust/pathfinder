/* Shared DOM and SVG helpers for the viewer's panels.
 *
 * Nothing here knows about the design. These are the small building blocks the
 * canvas, the loom, and the inspector all use, kept in one place so a panel is
 * about its own subject rather than about creating elements.
 */
const PFUI = (() => {
  const $ = id => document.getElementById(id);
  const el = (tag, text, className) => {
    const element = document.createElement(tag);
    if (text !== undefined) element.textContent = text;
    if (className) element.className = className;
    return element;
  };
  function button(text, action, className = "link") {
    const item = el("button", text, className); item.type = "button"; item.addEventListener("click", action); return item;
  }
  function svg(tag, attrs = {}, text) {
    const node = document.createElementNS("http://www.w3.org/2000/svg",tag);
    for (const [key,value] of Object.entries(attrs)) node.setAttribute(key,String(value));
    if (text !== undefined) node.textContent=text;
    return node;
  }
  // Anything clickable in a drawing is reachable from the keyboard too: a
  // port, a wire, and a run of harness are all buttons that happen to be
  // shaped like the hardware they stand for.
  function activate(node, action) {
    node.setAttribute("tabindex","0"); node.setAttribute("role","button"); node.addEventListener("click",action);
    node.addEventListener("keydown",e=>{if(e.key === "Enter" || e.key === " "){e.preventDefault();action();}});
  }
  const short = (value, n = 42) => value.length > n ? value.slice(0, n - 1) + "…" : value;
  const localName = path => String(path).split("/").at(-1);
  const quantity = value => value && typeof value === "object" && "value" in value ? `${value.value} ${value.unit || ""}`.trim() : "";
  // A domain by its name, from the table of words.
  const domainLabel = domain => PF.words(domain).name;
  const round = value => String(Math.round(value * 100) / 100);
  function wrapText(text,limit) {
    const lines=[];
    for (const word of text.split(/\s+/)) {
      if (lines.length && lines.at(-1).length+word.length+1<=limit) lines[lines.length-1]+=" "+word;
      else lines.push(word);
    }
    return lines;
  }
  // An orthogonal route turns its corners on a small arc instead of a mitre.
  // The arc is clamped to half of either leg, so a short jog stays a jog and
  // never overshoots into a loop, and collinear points pass straight through.
  function roundedPath(points, radius = 8) {
    const pts = points.filter((p, i) => !i || p.x !== points[i-1].x || p.y !== points[i-1].y);
    if (!pts.length) return "";
    let d = `M${round(pts[0].x)},${round(pts[0].y)}`;
    for (let i = 1; i < pts.length; i++) {
      const a = pts[i-1], b = pts[i], c = pts[i+1];
      if (!c) { d += ` L${round(b.x)},${round(b.y)}`; break; }
      const inLen = Math.hypot(b.x-a.x, b.y-a.y), outLen = Math.hypot(c.x-b.x, c.y-b.y);
      const cross = (b.x-a.x)*(c.y-b.y) - (b.y-a.y)*(c.x-b.x);
      const r = Math.min(radius, inLen/2, outLen/2);
      if (!cross || r < .5) { d += ` L${round(b.x)},${round(b.y)}`; continue; }
      const p = {x:b.x-(b.x-a.x)/inLen*r, y:b.y-(b.y-a.y)/inLen*r};
      const q = {x:b.x+(c.x-b.x)/outLen*r, y:b.y+(c.y-b.y)/outLen*r};
      d += ` L${round(p.x)},${round(p.y)} Q${round(b.x)},${round(b.y)} ${round(q.x)},${round(q.y)}`;
    }
    return d;
  }
  // Laying out a sheet is the slow part of drawing it, and the layout depends
  // only on the graph handed to ELK. Selecting, following a node, or the
  // first click of a double-click redraw the sheet without changing that
  // graph, so they reuse the layout instead of waiting on it again. A drawing
  // decorates the layout it is given, so every caller gets its own copy.
  function cachedLayout(elk, limit = 16) {
    const cache = new Map();
    return graph => {
      const key = JSON.stringify(graph);
      let pending = cache.get(key);
      if (pending) cache.delete(key);
      else {
        pending = elk.layout(graph);
        pending.catch(() => cache.delete(key));
      }
      cache.set(key, pending);
      if (cache.size > limit) cache.delete(cache.keys().next().value);
      return pending.then(layout => structuredClone(layout));
    };
  }
  // A drawing redrawn in place. A sheet is built whole, as a detached copy,
  // and laid over the one on the screen: an element that is the same thing
  // in both (the same line, the same part, found by the attribute that
  // names it, else by its place among its kind) is kept and only its
  // attributes and text are changed; what is new is put in, what is gone
  // taken out. So a click that changes what is selected restyles the sheet
  // rather than replacing it: an animation on a line runs on, a moving
  // mechanism is not reset, and what a running plant laid on the drawing
  // stays where it was put.
  //
  // What the live layer owns is never touched: an element marked
  // `data-live-added` stays where it is, an attribute named `data-live-*`
  // is kept, and so is any attribute an element lists in `data-live-owns`.
  const KEYS = ["data-edge-id", "data-instance", "data-frame", "data-part", "data-equipment", "data-mech",
    "data-parent-net", "data-port-id", "data-join", "data-conductor", "data-symbol-part"];
  const liveNode = node => node.nodeType === 1 && node.hasAttribute("data-live-added");
  function keyOf(node) {
    if (node.nodeType !== 1) return `#${node.nodeType}`;
    for (const name of KEYS) {
      const value = node.getAttribute(name);
      if (value) return `${node.tagName}|${name}=${value}|${node.getAttribute("data-symbol") || ""}`;
    }
    return null;
  }
  const kindOf = node => node.nodeType === 1 ? `${node.tagName}|${node.getAttribute("data-symbol") || ""}` : `#${node.nodeType}`;
  function patch(old, fresh) {
    if (old.nodeType !== 1) { if (old.nodeValue !== fresh.nodeValue) old.nodeValue = fresh.nodeValue; return; }
    const owned = new Set((old.getAttribute("data-live-owns") || "").split(" ").filter(Boolean));
    for (const {name, value} of [...fresh.attributes]) if (!owned.has(name) && old.getAttribute(name) !== value) old.setAttribute(name, value);
    for (const {name} of [...old.attributes])
      if (!fresh.hasAttribute(name) && !name.startsWith("data-live") && !owned.has(name)) old.removeAttribute(name);
    morph(old, fresh);
  }
  function morph(target, fresh) {
    const keyed = new Map(), loose = new Map();
    for (const child of target.childNodes) {
      if (liveNode(child)) continue;
      const key = keyOf(child);
      if (key && !key.startsWith("#") && !keyed.has(key)) keyed.set(key, child);
      else { const kind = kindOf(child); if (!loose.has(kind)) loose.set(kind, []); loose.get(kind).push(child); }
    }
    const next = [];
    for (const child of [...fresh.childNodes]) {
      const key = keyOf(child);
      let match = key && !key.startsWith("#") ? keyed.get(key) : loose.get(kindOf(child))?.shift();
      if (match && key && !key.startsWith("#")) keyed.delete(key);
      if (match) { patch(match, child); next.push(match); } else next.push(child);
    }
    const kept = new Set(next);
    for (const child of [...target.childNodes]) if (!liveNode(child) && !kept.has(child)) child.remove();
    // Each in its order, moving only what is out of place; the live layer's
    // own elements stay where they stand.
    let at = target.firstChild;
    for (const child of next) {
      while (at && liveNode(at)) at = at.nextSibling;
      if (at === child) { at = at.nextSibling; continue; }
      target.insertBefore(child, at);
    }
  }
  // A region whose size is the reader's: dragging its edge sets a length on
  // the document, kept between selections and reloads under `key`. The new
  // length is `size()` plus the pointer's travel along the axis (times
  // `sign`), within what `limits` says the room allows.
  const stored = key => { try { return Number(localStorage.getItem(key)) || 0; } catch (_) { return 0; } };
  function sizeBy(handle, {key, property, axis, size, limits, sign = 1}) {
    const apply = value => {
      const [low, high] = limits();
      const next = Math.round(Math.min(Math.max(value, low), Math.max(low, high)));
      document.documentElement.style.setProperty(property, `${next}px`);
      return next;
    };
    handle.addEventListener("pointerdown", event => {
      if (event.button !== 0) return;
      event.preventDefault();
      const start = axis === "x" ? event.clientX : event.clientY, from = size();
      let last = from;
      handle.setPointerCapture(event.pointerId); handle.classList.add("dragging");
      const move = moved => { last = apply(from + sign * ((axis === "x" ? moved.clientX : moved.clientY) - start)); };
      const end = () => {
        handle.removeEventListener("pointermove", move); handle.classList.remove("dragging");
        try { localStorage.setItem(key, String(last)); } catch (_) { /* Storage is optional. */ }
      };
      handle.addEventListener("pointermove", move);
      handle.addEventListener("pointerup", end, {once: true});
      handle.addEventListener("pointercancel", end, {once: true});
    });
    // A length kept from a wider window is brought inside this one.
    if (stored(key)) apply(stored(key));
  }
  const OUTCOMES = {pass:"Pass", fail:"Fail", insufficient:"Insufficient information",
    "not-applicable":"Not applicable"};
  const STATES = {added:"+",removed:"−",changed:"~"};
  // A mark explains itself where it is drawn, in its hover text, rather than
  // in a key elsewhere: what a comparison found about a thing, in words.
  const CHANGES = {added:"Added since the previous build", removed:"Removed since the previous build", changed:"Changed since the previous build"};
  const said = (...lines) => lines.filter(Boolean).join("\n");
  // Registration marks on a card's four corners, as the test tooling marks
  // what stands apart from the sheet it lies on.
  const ticks = (width, height, size = 10) => [
    `M0,${size} V0 H${size}`, `M${width - size},0 H${width} V${size}`,
    `M${width},${height - size} V${height} H${width - size}`, `M${size},${height} H0 V${height - size}`].join(" ");
  return {$, el, button, svg, activate, short, localName, quantity, domainLabel, round, wrapText, roundedPath, cachedLayout, sizeBy, morph, OUTCOMES, STATES,
    CHANGES, said, ticks};
})();
if (typeof module !== "undefined") module.exports = PFUI;
