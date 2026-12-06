/* The Source view: the sheet the open module was written in, as it was read.
 *
 * A module's type is the file it was made from, and the build keeps the text
 * of each of the project's sheets beside the design. This view shows the one
 * for the scope, numbered by line, so what the drawing shows can be read
 * against what was written. It is a reading view: nothing here edits a file.
 *
 * A name leads to where it is defined: Ctrl-click (Cmd-click on a Mac) on
 * it opens that file at that line, a library's or the standard library's
 * too, which the build kept for this; a load's path and a module's sheet
 * lead to their file. Back, or Alt+Left, returns the way it came.
 *
 * The two are linked both ways. The build keeps which lines of a sheet make
 * each instance: a line that makes one ends in its name, which shows it in
 * the drawing, and a part selected, or Ctrl-clicked anywhere it is drawn,
 * opens its sheet here at those lines.
 *
 * Where `pf watch` serves the page and knows the reader's editor, Alt-click
 * on a line opens the file there, at that line and column.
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
  // The file shown: one a name led to, or else the open module's sheet.
  function shown(ctx) {
    const file = ctx.reportState(ctx.scope, "source").file;
    return (file && ctx.sources[file]) || sheetOf(ctx);
  }
  // Follow a name to where it is defined, remembering where it was read.
  function follow(ctx, to) {
    const state = ctx.reportState(ctx.scope, "source"), own = sheetOf(ctx);
    state.back.push({file: state.file, lines: state.lines, top: PFUI.$("report").scrollTop});
    state.file = to.file === own?.file ? null : to.file;
    state.lines = {from: to.line, to: to.line, anchor: to.line, column: to.column};
    state.reveal = true;
    ctx.redraw();
  }
  function back(ctx) {
    const state = ctx.reportState(ctx.scope, "source"), was = state.back.pop();
    if (!was) return;
    Object.assign(state, {file: was.file, lines: was.lines, top: was.top, reveal: false});
    ctx.redraw();
  }
  // The editor `pf watch` opens a file in, where it knows one.
  let editor = null;
  function start(ctx) {
    if (!location.protocol.startsWith("http")) return;
    fetch("editor", {cache: "no-store"}).then(r => r.ok ? r.json() : null).then(found => {
      editor = found;
      if (editor && ctx.view === "source") ctx.redraw();
    }).catch(() => {});
  }
  async function openInEditor(file, line, column) {
    const status = PFUI.$("report").querySelector(".source-status");
    let said;
    try {
      const response = await fetch("editor", {method: "POST", headers: {"Content-Type": "application/json"},
        body: JSON.stringify({file, line, column})});
      said = response.ok ? `Opened ${file}:${line} in ${editor.name}` : (await response.json()).error;
    } catch (error) { said = error.message; }
    if (status?.isConnected) status.textContent = said;
  }
  // The column, from 1, of the character under a point in a line's code.
  function columnAt(body, event) {
    const caret = document.caretPositionFromPoint?.(event.clientX, event.clientY);
    const range = document.createRange();
    range.setStart(body, 0);
    if (caret) range.setEnd(caret.offsetNode, caret.offset);
    else {
      const at = document.caretRangeFromPoint?.(event.clientX, event.clientY);
      if (!at || !body.contains(at.startContainer)) return 1;
      range.setEnd(at.startContainer, at.startOffset);
    }
    return range.toString().length + 1;
  }
  // Ctrl held marks the names that lead somewhere, as an editor does, and
  // Alt+Left goes back.
  let currentCtx = null;
  const holding = event => PFUI.$("report").toggleAttribute("data-following", event.ctrlKey || event.metaKey);
  document.addEventListener("keydown", event => {
    holding(event);
    if (event.key === "ArrowLeft" && event.altKey && currentCtx?.view === "source" &&
      !event.target.matches?.("input,select,textarea")) {
      event.preventDefault(); back(currentCtx);
    }
  });
  document.addEventListener("keyup", holding);
  window.addEventListener("blur", () => PFUI.$("report").removeAttribute("data-following"));
  function render(ctx, ticket) {
    currentCtx = ctx;
    const {$, el} = PFUI, host = $("report"), own = sheetOf(ctx), sheet = shown(ctx);
    host.replaceChildren(); host.setAttribute("aria-label", `Source of ${ctx.scope}`);
    if (!sheet) {
      host.appendChild(el("p", "This build kept no source for this sheet.", "report-empty"));
      ctx.finish(ticket, {provider: "source", availability: "missing"});
      return;
    }
    const head = el("div", undefined, "report-controls source-head");
    const lines = sheet.text.replace(/\n$/, "").split("\n");
    const state = ctx.reportState(), picked = state.lines;
    if (state.back.length) {
      const was = state.back.at(-1), label = (was.file && ctx.sources[was.file]?.file) || own.file;
      const control = PFUI.button("Back", () => back(ctx), "report-action source-back");
      control.title = `Back to ${label} (Alt+Left)`;
      head.appendChild(control);
    }
    head.append(el("span", sheet.file, "source-file"), el("span", `${lines.length} ${lines.length === 1 ? "line" : "lines"}`, "source-count"));
    if (editor) {
      const line = picked?.from || 1;
      const control = PFUI.button(`Open in ${editor.name}`, () => openInEditor(sheet.file, line, 1), "report-action source-editor");
      control.title = `Open ${sheet.file} at line ${line} in ${editor.name} (Alt-click a line)`;
      head.appendChild(control);
    }
    const commenting = typeof PFComments !== "undefined" && PFComments.available();
    if (commenting && picked) {
      const span = picked.from === picked.to ? `line ${picked.from}` : `lines ${picked.from}-${picked.to}`;
      const comment = PFUI.button(`Comment on ${span}`, () => PFComments.compose(pickedOn(ctx)), "report-action source-comment");
      comment.title = `Comment on ${span} (C)`;
      const clear = PFUI.button("Clear", () => { state.lines = null; ctx.redraw(); }, "report-action");
      head.append(comment, clear);
    }
    head.appendChild(el("span", "", "source-status"));
    host.appendChild(head);
    // The instances each line starts to make, by the line they start on:
    // of the open module only, in its own sheet.
    const writes = new Map();
    for (const one of sheet === own ? sheet.writes || [] : []) writes.set(one.from, [...(writes.get(one.from) || []), one.name]);
    // The names on each line that lead somewhere.
    const leads = new Map();
    for (const [line, from, to, file, at, column] of sheet.names || [])
      leads.set(line, [...(leads.get(line) || []), {from, to, file, line: at, column}]);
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
      if (editor) body.addEventListener("click", event => {
        if (!event.altKey || event.ctrlKey || event.metaKey) return;
        event.preventDefault();
        openInEditor(sheet.file, n + 1, Math.min(columnAt(body, event), text.length + 1));
      });
      const read = tokens(text, open); open = read.open;
      const here = leads.get(n + 1) || [];
      let column = 0;
      for (const run of read.runs) {
        const to = here.find(one => one.from === column && one.to === column + run.text.length);
        column += run.text.length;
        if (to) {
          const name = el("span", run.text, `source-name ${run.kind === "name" ? "" : `tok-${run.kind}`}`);
          name.title = `${to.file}:${to.line} (Ctrl-click)`;
          name.dataset.to = `${to.file}:${to.line}`;
          name.addEventListener("click", event => {
            if (!event.ctrlKey && !event.metaKey) return;
            event.preventDefault(); follow(ctx, to);
          });
          body.appendChild(name);
        } else body.appendChild(run.kind === "space" || run.kind === "punctuation" || run.kind === "name"
          ? document.createTextNode(run.text) : el("span", run.text, `tok-${run.kind}`));
      }
      const made = writes.get(n + 1) || [];
      if (made.length) {
        // A loop makes several on one line: the first few are named, and
        // the count says how many more.
        const names = el("span", undefined, "source-writes");
        for (const name of made.slice(0, 4)) {
          const path = `${ctx.scope}/${name}`;
          const link = PFUI.button(name, () => showInDrawing(ctx, path), "link source-instance");
          link.dataset.instance = path; link.title = `Show ${name} in the drawing`;
          names.appendChild(link);
        }
        if (made.length > 4) names.appendChild(el("span", `+${made.length - 4}`, "source-more"));
        body.appendChild(names);
      }
      row.append(number, body);
      code.appendChild(row);
    });
    host.appendChild(code);
    host.scrollTo(state.left, state.top);
    // A comment, a part or a name followed brings its lines into view.
    if (state.reveal && picked) {
      state.reveal = false;
      code.querySelector(`[data-line="${picked.from}"]`)?.scrollIntoView({block: "center"});
    }
    ctx.finish(ticket, {provider: "source", availability: "ready", file: sheet.file, lines: String(lines.length)});
  }
  // Where an instance is written: the lines of the sheet of the module it
  // is in that make it.
  function writtenAt(ctx, path) {
    const record = ctx.merged.instances.get(path);
    if (!record?.parent) return null;
    const sheet = sheetOf(ctx, record.parent), name = path.slice(record.parent.length + 1);
    const at = sheet?.writes?.find(one => one.name === name);
    return at ? {scope: record.parent, file: sheet.file, from: at.from, to: at.to} : null;
  }
  // Open lines of `at.file`, or of the sheet of the module at `at.scope`,
  // picked and in view, with the module open and `path` still selected
  // where one is given.
  function show(ctx, at, path = null) {
    if (at.scope !== ctx.scope) ctx.enter(at.scope);
    // Selected first: the sheet is drawn once more, last, to bring the lines
    // into view, and no redraw after it puts back where it was scrolled.
    if (path) ctx.select("instances", path);
    const own = sheetOf(ctx, at.scope);
    Object.assign(ctx.reportState(at.scope, "source"), {lines: {from: at.from, to: at.to, anchor: at.from},
      file: at.file && at.file !== own?.file && ctx.sources[at.file] ? at.file : null, back: [], reveal: true});
    if (ctx.view !== "source") ctx.setView("source"); else ctx.redraw();
  }
  // Back to the drawing last shown, with the instance selected.
  function showInDrawing(ctx, path) {
    ctx.setView(ctx.lastDrawing);
    ctx.pick("instances", path);
  }
  // The sidebar's head offers the lines the instance it shows is written
  // on: the one selected, or with nothing selected the open module, which
  // looks the same from inside as selected from its parent.
  function identity(ctx) {
    const head = document.querySelector('#identity [data-line="name"]');
    const path = ctx.selected.kind === "instances" ? ctx.selected.id : ctx.selected.kind === "none" ? ctx.scope : null;
    const at = path && writtenAt(ctx, path);
    if (!head || !at) return;
    const control = PFUI.button("Source", () => show(ctx, at, path), "identity-source");
    control.title = `Where it is written: ${at.file}:${at.from} (Ctrl-click it in a drawing)`;
    head.appendChild(control);
  }
  // The lines picked in the sheet open now, as what a comment is about.
  function pickedOn(ctx) {
    const sheet = shown(ctx), picked = ctx.reportState(ctx.scope, "source").lines;
    return sheet && picked ? PFComments.lines(ctx.scope, sheet.file, sheet.text, picked.from, picked.to) : null;
  }
  return {start, render, available, tokens, picked: pickedOn, writtenAt, show, identity};
})();
if (typeof module !== "undefined") module.exports = PFSource;
