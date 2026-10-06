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
  // contact, a wire, and a run of harness are all buttons that happen to be
  // shaped like the hardware they stand for.
  function activate(node, action) {
    node.setAttribute("tabindex","0"); node.setAttribute("role","button"); node.addEventListener("click",action);
    node.addEventListener("keydown",e=>{if(e.key === "Enter" || e.key === " "){e.preventDefault();action();}});
  }
  const short = (value, n = 42) => value.length > n ? value.slice(0, n - 1) + "…" : value;
  const localName = path => String(path).split("/").at(-1);
  const quantity = value => value && typeof value === "object" && "value" in value ? `${value.value} ${value.unit || ""}`.trim() : "";
  const domainLabel = domain => domain === "fluidic" ? "Fluidic" : "Electrical";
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
  // only on the graph handed to ELK. Selecting, following a potential, or the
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
  const OUTCOMES = {pass:"Pass", fail:"Fail", insufficient:"Insufficient information",
    "not-applicable":"Not applicable"};
  const STATES = {added:"+",removed:"−",changed:"~"};
  return {$, el, button, svg, activate, short, localName, quantity, domainLabel, round, wrapText, roundedPath, cachedLayout, OUTCOMES, STATES};
})();
if (typeof module !== "undefined") module.exports = PFUI;
