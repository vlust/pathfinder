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
  const OUTCOMES = {pass:"Pass", fail:"Fail", insufficient:"Insufficient information",
    "not-applicable":"Not applicable"};
  const STATES = {added:"+",removed:"−",changed:"~"};
  return {$, el, button, svg, activate, short, localName, quantity, domainLabel, round, wrapText, OUTCOMES, STATES};
})();
if (typeof module !== "undefined") module.exports = PFUI;
