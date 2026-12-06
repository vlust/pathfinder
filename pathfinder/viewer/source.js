/* The Source view: the sheet the open module was written in, as it was read.
 *
 * A module's type is the file it was made from, and the build keeps the text
 * of each of the project's sheets beside the design. This view shows the one
 * for the scope, numbered by line, so what the drawing shows can be read
 * against what was written. It is a reading view: nothing here edits a file.
 *
 * Where `pf watch` keeps comments, a click on a line's number picks it and a
 * shift-click picks the lines up to it, to comment on; the lines a comment
 * is about are marked, and the comment is read on hovering its number.
 */
const PFSource = (() => {
  const KEYWORDS = new Set(["and", "break", "continue", "def", "elif", "else", "for", "if", "in", "lambda",
    "load", "not", "or", "pass", "return", "while"]);
  const CONSTANTS = new Set(["None", "True", "False"]);
  // One line of Starlark as runs of text and the kind of token each is. A
  // string that opens with three quotes runs on over lines, so the state
  // between lines is the quote it is inside, if any.
  function tokens(line, open = null) {
    const out = [];
    let at = 0;
    const push = (kind, text) => { if (text) out.push({kind, text}); };
    if (open) {
      const end = line.indexOf(open);
      if (end < 0) return {runs: [{kind: "string", text: line}], open};
      push("string", line.slice(0, end + 3)); at = end + 3; open = null;
    }
    while (at < line.length) {
      const rest = line.slice(at);
      let match;
      if (rest[0] === "#") { push("comment", rest); break; }
      if ((match = rest.match(/^("""|''')/))) {
        const end = rest.indexOf(match[1], 3);
        if (end < 0) { push("string", rest); open = match[1]; break; }
        push("string", rest.slice(0, end + 3)); at += end + 3; continue;
      }
      if ((match = rest.match(/^"(?:[^"\\]|\\.)*"?|^'(?:[^'\\]|\\.)*'?/))) { push("string", match[0]); at += match[0].length; continue; }
      if ((match = rest.match(/^\d[\d_.]*(?:e[+-]?\d+)?/i))) { push("number", match[0]); at += match[0].length; continue; }
      if ((match = rest.match(/^[A-Za-z_]\w*/))) {
        const word = match[0], next = rest.slice(word.length).match(/^\s*\(/);
        push(KEYWORDS.has(word) ? "keyword" : CONSTANTS.has(word) ? "constant" : next ? "call" : "name", word);
        at += word.length; continue;
      }
      if ((match = rest.match(/^\s+/))) { push("space", match[0]); at += match[0].length; continue; }
      push("punctuation", rest[0]); at += 1;
    }
    return {runs: out, open};
  }
  // The sheet of a module, where the build kept one.
  function sheetOf(ctx, path = ctx.scope) {
    const type = ctx.merged.instances.get(path)?.type;
    return type ? ctx.sources[type] || null : null;
  }
  const available = (ctx, path) => !!sheetOf(ctx, path);
  function render(ctx, ticket) {
    const {$, el} = PFUI, host = $("report"), sheet = sheetOf(ctx);
    host.replaceChildren(); host.setAttribute("aria-label", `Source of ${ctx.scope}`);
    if (!sheet) {
      host.appendChild(el("p", "This build kept no source for this sheet.", "report-empty"));
      ctx.finish(ticket, {provider: "source", availability: "missing"});
      return;
    }
    const head = el("div", undefined, "report-controls source-head");
    const lines = sheet.text.replace(/\n$/, "").split("\n");
    head.append(el("span", sheet.file, "source-file"), el("span", `${lines.length} ${lines.length === 1 ? "line" : "lines"}`, "source-count"));
    const state = ctx.reportState(), picked = state.lines;
    const commenting = typeof PFComments !== "undefined" && PFComments.available();
    if (commenting && picked) {
      const span = picked.from === picked.to ? `line ${picked.from}` : `lines ${picked.from}-${picked.to}`;
      const comment = PFUI.button(`Comment on ${span}`, () => PFComments.compose(pickedOn(ctx)), "report-action source-comment");
      comment.title = `Comment on ${span} (C)`;
      const clear = PFUI.button("Clear", () => { state.lines = null; ctx.redraw(); }, "report-action");
      head.append(comment, clear);
    }
    host.appendChild(head);
    // Each line a comment is about, and what is said about it.
    const said = new Map();
    for (const comment of commenting ? PFComments.onLines(sheet.file) : [])
      for (let n = comment.on.from; n <= comment.on.to; n++) said.set(n, [...(said.get(n) || []), comment.text]);
    const code = el("div", undefined, "source");
    code.setAttribute("role", "table"); code.setAttribute("aria-label", sheet.file);
    let open = null;
    lines.forEach((text, n) => {
      const row = el("div", undefined, "source-line"), body = el("code");
      row.setAttribute("role", "row"); row.dataset.line = String(n + 1);
      const number = el("span", String(n + 1), "source-number");
      number.setAttribute("aria-hidden", "true");
      if (picked && n + 1 >= picked.from && n + 1 <= picked.to) row.classList.add("picked");
      if (said.has(n + 1)) { row.classList.add("commented"); number.title = said.get(n + 1).join("\n\n"); }
      if (commenting) number.classList.add("pickable");
      if (commenting) number.addEventListener("click", event => {
        const at = n + 1, from = event.shiftKey && state.lines ? state.lines.anchor : at;
        state.lines = {from: Math.min(from, at), to: Math.max(from, at), anchor: from};
        ctx.redraw();
      });
      const read = tokens(text, open); open = read.open;
      for (const run of read.runs) body.appendChild(run.kind === "space" || run.kind === "punctuation" || run.kind === "name"
        ? document.createTextNode(run.text) : el("span", run.text, `tok-${run.kind}`));
      row.append(number, body);
      code.appendChild(row);
    });
    host.appendChild(code);
    host.scrollTo(state.left, state.top);
    // A comment shown from the list brings its lines into view.
    if (state.reveal && picked) {
      state.reveal = false;
      code.querySelector(`[data-line="${picked.from}"]`)?.scrollIntoView({block: "center"});
    }
    ctx.finish(ticket, {provider: "source", availability: "ready", file: sheet.file, lines: String(lines.length)});
  }
  // The lines picked in the sheet open now, as what a comment is about.
  function pickedOn(ctx) {
    const sheet = sheetOf(ctx), picked = ctx.reportState(ctx.scope, "source").lines;
    return sheet && picked ? PFComments.lines(ctx.scope, sheet.file, sheet.text, picked.from, picked.to) : null;
  }
  return {render, available, tokens, picked: pickedOn};
})();
if (typeof module !== "undefined") module.exports = PFSource;
