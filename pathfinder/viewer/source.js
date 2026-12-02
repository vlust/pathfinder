/* The Source view: the sheet the open module was written in, as it was read.
 *
 * A module's type is the file it was made from, and the build keeps the text
 * of each of the project's sheets beside the design. This view shows the one
 * for the scope, numbered by line, so what the drawing shows can be read
 * against what was written. It is a reading view: nothing here edits a file.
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
    host.appendChild(head);
    const code = el("div", undefined, "source");
    code.setAttribute("role", "table"); code.setAttribute("aria-label", sheet.file);
    let open = null;
    lines.forEach((text, n) => {
      const row = el("div", undefined, "source-line"), body = el("code");
      row.setAttribute("role", "row"); row.dataset.line = String(n + 1);
      const number = el("span", String(n + 1), "source-number");
      number.setAttribute("aria-hidden", "true");
      const read = tokens(text, open); open = read.open;
      for (const run of read.runs) body.appendChild(run.kind === "space" || run.kind === "punctuation" || run.kind === "name"
        ? document.createTextNode(run.text) : el("span", run.text, `tok-${run.kind}`));
      row.append(number, body);
      code.appendChild(row);
    });
    host.appendChild(code);
    const state = ctx.reportState();
    host.scrollTo(state.left, state.top);
    ctx.finish(ticket, {provider: "source", availability: "ready", file: sheet.file, lines: String(lines.length)});
  }
  return {render, available, tokens};
})();
if (typeof module !== "undefined") module.exports = PFSource;
