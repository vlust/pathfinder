/* The Source view: the sheet the open module was written in, as it was read.
 *
 * A module's type is the file it was made from, and the build keeps the text
 * of each of the project's sheets beside the design. This view shows the one
 * for the scope, numbered by line, so what the drawing shows can be read
 * against what was written. It is a reading view: nothing here edits a file.
 *
 * A sheet is two files, its schematic and its layout sheet; where the scope
 * has both, the head names the two and the one shown is pressed. A layout
 * sheet runs in its schematic's scope, so a name it reads from there leads
 * to the schematic's line, and a line of it that names a part ends in that
 * part's name, as a line that makes one does.
 *
 * A name leads to where it is defined: Ctrl-click (Cmd-click on a Mac) on
 * it opens that file at that line, a library's or the standard library's
 * too, which the build kept for this; a load's path and a module's sheet
 * lead to their file. Back, or Alt+Left, returns the way it came.
 *
 * The two are linked both ways. The build keeps which lines of a sheet make
 * each instance: a line that makes one ends in its name, which shows it in
 * the drawing, and a part selected, or Ctrl-clicked anywhere it is drawn,
 * opens its sheet here at those lines. A part selected offers the lines of
 * the layout sheet that name it too, and every line about it is marked.
 *
 * Where `pf watch` serves the page and knows the reader's editor, Alt-click
 * on a line opens the file there, at that line and column.
 *
 * Where `pf watch` keeps comments, lines are commented on as on a pull
 * request: hovering a line offers a + beside its number, which opens a
 * comment under it, or, dragged over more lines, under all of them. A click
 * on a number picks a line and a shift-click the lines up to it, which C
 * comments on. Each comment is shown under the lines it is about, with what
 * can be done with it, and those lines are marked.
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
  // The layout sheet beside a schematic, where the build kept one.
  const layoutOf = (ctx, sheet) => (sheet?.layout && ctx.sources[sheet.layout]) || null;
  // The parts of the module each line of its layout sheet names: those
  // whose name there leads to the lines of the schematic that make them,
  // after any it makes itself, by line.
  function named(sheet, layout) {
    const out = new Map(), add = (line, name) => {
      const here = out.get(line) || [];
      if (!here.includes(name)) out.set(line, [...here, name]);
    };
    for (const one of layout.writes || []) add(one.from, one.name);
    for (const [line, , , file, at] of layout.names || []) {
      if (file !== sheet.file) continue;
      for (const one of sheet.writes || []) if (at >= one.from && at <= one.to) add(line, one.name);
    }
    return out;
  }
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
  // A comment being written under lines: open the box under them, keeping
  // what is typed in it across redraws.
  function writeUnder(ctx, file, from, to) {
    const state = ctx.reportState(ctx.scope, "source");
    state.lines = {from, to, anchor: from};
    state.composing = {file, from, to, draft: state.composing?.draft || "", focus: true};
    ctx.redraw();
  }
  // C, or the head's button: a comment under the lines picked.
  function comment(ctx) {
    const picked = ctx.reportState(ctx.scope, "source").lines, sheet = shown(ctx);
    if (!picked || !sheet) return false;
    writeUnder(ctx, sheet.file, picked.from, picked.to);
    return true;
  }
  // The + dragged over lines picks them as it goes, and opens the box under
  // them where it is let go.
  let dragging = null;
  function dragTo(row) {
    if (!dragging || !row?.dataset.line) return;
    dragging.to = Number(row.dataset.line);
    const from = Math.min(dragging.from, dragging.to), to = Math.max(dragging.from, dragging.to);
    for (const one of PFUI.$("report").querySelectorAll(".source-line"))
      one.classList.toggle("picked", Number(one.dataset.line) >= from && Number(one.dataset.line) <= to);
  }
  document.addEventListener("pointerup", () => {
    if (!dragging) return;
    const {ctx, file, from, to} = dragging; dragging = null;
    writeUnder(ctx, file, Math.min(from, to), Math.max(from, to));
  });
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
    // Where a comment is being typed, the caret stays where it was.
    const typing = document.activeElement?.classList.contains("source-write")
      ? {start: document.activeElement.selectionStart, end: document.activeElement.selectionEnd} : null;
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
      const control = PFUI.icon("back", `Back to ${label} (Alt+Left)`, () => back(ctx), "source-back");
      head.appendChild(control);
    }
    // The schematic and its layout sheet are named side by side, the one
    // shown pressed; any other file a name led to is named alone.
    const layout = layoutOf(ctx, own);
    if (layout && (sheet === own || sheet === layout)) {
      for (const one of [own, layout]) {
        const tab = PFUI.button(one.file, () => {
          if (one === sheet) return;
          Object.assign(state, {file: one === own ? null : one.file, lines: null, top: 0, left: 0});
          ctx.redraw();
        }, one === sheet ? "source-file" : "source-tab");
        tab.setAttribute("aria-pressed", String(one === sheet));
        head.appendChild(tab);
      }
    } else head.appendChild(el("span", sheet.file, "source-file"));
    head.appendChild(el("span", `${lines.length} ${lines.length === 1 ? "line" : "lines"}`, "source-count"));
    if (editor) {
      const line = picked?.from || 1;
      const control = PFUI.icon("editor", `Open ${sheet.file} at line ${line} in ${editor.name} (Alt-click a line)`,
        () => openInEditor(sheet.file, line, 1), "source-editor");
      head.appendChild(control);
    }
    const commenting = typeof PFComments !== "undefined" && PFComments.available();
    if (commenting && picked) {
      const span = picked.from === picked.to ? `line ${picked.from}` : `lines ${picked.from}-${picked.to}`;
      const comment = PFUI.button(`Comment on ${span}`, () => writeUnder(ctx, sheet.file, picked.from, picked.to), "report-action source-comment");
      comment.title = `Comment on ${span} (C)`;
      const clear = PFUI.icon("clear", "Clear the lines picked", () => { state.lines = null; ctx.redraw(); }, "source-clear");
      head.append(comment, clear);
    }
    head.appendChild(el("span", "", "source-status"));
    host.appendChild(head);
    // The instances each line starts to make, by the line they start on:
    // of the open module only, in its own sheet.
    const writes = new Map();
    for (const one of sheet === own ? sheet.writes || [] : []) writes.set(one.from, [...(writes.get(one.from) || []), one.name]);
    // In its layout sheet, those each line makes or names.
    if (layout && sheet === layout) for (const [line, names] of named(own, layout)) writes.set(line, names);
    // The part selected in the open module, whose lines are marked.
    const selected = ctx.selected.kind === "instances" && ctx.selected.id.startsWith(`${ctx.scope}/`)
      ? ctx.selected.id.slice(ctx.scope.length + 1) : null;
    const about = n => {
      if (!selected) return false;
      if (sheet === own) return (own.writes || []).some(one => one.name === selected && n >= one.from && n <= one.to);
      return !!writes.get(n)?.includes(selected);
    };
    // The names on each line that lead somewhere.
    const leads = new Map();
    for (const [line, from, to, file, at, column] of sheet.names || [])
      leads.set(line, [...(leads.get(line) || []), {from, to, file, line: at, column}]);
    // Each line a comment is about, what is said about it, and the comments
    // under the last line each is about.
    const said = new Map(), under = new Map();
    for (const comment of commenting ? PFComments.onLines(sheet.file) : []) {
      for (let n = comment.on.from; n <= comment.on.to; n++) said.set(n, [...(said.get(n) || []), comment.text]);
      under.set(comment.on.to, [...(under.get(comment.on.to) || []), comment]);
    }
    // The box being written in, where it is under lines of this file.
    const composing = commenting && state.composing?.file === sheet.file ? state.composing : null;
    const code = el("div", undefined, "source");
    code.setAttribute("role", "table"); code.setAttribute("aria-label", sheet.file);
    code.addEventListener("pointerover", event => dragTo(event.target.closest?.(".source-line")));
    let open = null;
    lines.forEach((text, n) => {
      const row = el("div", undefined, "source-line"), body = el("code");
      row.setAttribute("role", "row"); row.dataset.line = String(n + 1);
      const number = el("span", String(n + 1), "source-number");
      number.setAttribute("aria-hidden", "true");
      if (picked && n + 1 >= picked.from && n + 1 <= picked.to) row.classList.add("picked");
      if (about(n + 1)) row.classList.add("about");
      if (said.has(n + 1)) { row.classList.add("commented"); number.title = said.get(n + 1).join("\n\n"); }
      if (commenting) {
        number.classList.add("pickable");
        // The + beside the number: a comment on this line, or, dragged, on
        // the lines it is dragged over.
        const add = PFUI.icon("plus", `Comment on line ${n + 1} (drag for more)`, event => {
          if (event.detail === 0) writeUnder(ctx, sheet.file, n + 1, n + 1);
        }, "source-add");
        add.addEventListener("pointerdown", event => {
          if (event.button !== 0) return;
          event.preventDefault();
          dragging = {ctx, file: sheet.file, from: n + 1, to: n + 1};
          dragTo(row);
        });
        row.appendChild(add);
      }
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
      for (const one of under.get(n + 1) || []) code.appendChild(thread(ctx, one));
      if (composing?.to === n + 1) code.appendChild(writer(ctx, sheet, composing, typing));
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
  // A comment shown under the lines it is about, as on a pull request.
  function thread(ctx, comment) {
    const {el} = PFUI, on = comment.on;
    const box = el("div", undefined, "source-thread");
    box.setAttribute("role", "row"); box.dataset.comment = String(comment.id); box.dataset.state = comment.state;
    const card = el("div", undefined, "source-card");
    card.setAttribute("role", "cell");
    const head = el("div", undefined, "source-thread-head");
    head.append(el("span", on.from === on.to ? `Line ${on.from}` : `Lines ${on.from}-${on.to}`),
      el("span", comment.state, "comment-state"));
    card.append(head, el("p", comment.text, "comment-text"), PFComments.actions(comment));
    box.appendChild(card);
    return box;
  }
  // The box a comment is written in, under the lines it is about.
  function writer(ctx, sheet, composing, typing) {
    const {el} = PFUI, state = ctx.reportState(ctx.scope, "source");
    const {from, to} = composing, span = from === to ? `line ${from}` : `lines ${from}-${to}`;
    const box = el("div", undefined, "source-thread writing");
    box.setAttribute("role", "row");
    const card = el("div", undefined, "source-card");
    card.setAttribute("role", "cell");
    const text = el("textarea", undefined, "source-write");
    text.rows = 4; text.value = composing.draft;
    text.placeholder = "What should change, or what do you want to know?";
    text.setAttribute("aria-label", `Comment on ${span}`);
    text.addEventListener("input", () => { composing.draft = text.value; });
    const status = el("span", "", "source-write-status");
    status.setAttribute("role", "status");
    const close = () => { state.composing = null; ctx.redraw(); };
    const save = async start => {
      const said = text.value.trim();
      if (!said) { status.textContent = "Write something first."; return; }
      status.textContent = start ? "Starting…" : "Saving…";
      try {
        await PFComments.post(PFComments.lines(ctx.scope, sheet.file, sheet.text, from, to), said, start);
        state.composing = null; state.lines = null; ctx.redraw();
      } catch (error) { status.textContent = String(error.message || error); }
    };
    text.addEventListener("keydown", event => {
      // Ctrl+Enter keeps it, and with T3 Code starts a thread on it; Esc
      // puts the box away.
      if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) { event.preventDefault(); save(PFComments.t3()); }
      if (event.key === "Escape") { event.preventDefault(); event.stopPropagation(); close(); }
    });
    const foot = el("div", undefined, "source-write-foot");
    foot.append(status, PFUI.button("Cancel", close, "comment-action"), PFUI.button("Comment", () => save(false), "comment-action"));
    if (PFComments.t3()) {
      const start = PFUI.button("Comment and start in T3", () => save(true), "comment-action primary");
      start.title = "Keep it, and start a T3 Code thread on it (Ctrl+Enter)";
      foot.appendChild(start);
    }
    card.append(el("div", `Comment on ${span}`, "source-thread-head"), text, foot);
    box.appendChild(card);
    // Focus follows the box: where it was just opened, or typed in before
    // the view was drawn again.
    requestAnimationFrame(() => {
      if (!text.isConnected) return;
      if (composing.focus || typing) {
        text.focus({preventScroll: !composing.focus});
        if (typing) text.setSelectionRange(typing.start, typing.end);
        if (composing.focus) box.scrollIntoView({block: "nearest"});
        composing.focus = false;
      }
    });
    return box;
  }
  // Where an instance is written: the lines of the sheet of the module it
  // is in that make it.
  function writtenAt(ctx, path) {
    const record = ctx.merged.instances.get(path);
    if (!record?.parent) return null;
    const sheet = sheetOf(ctx, record.parent), name = path.slice(record.parent.length + 1);
    for (const one of [sheet, layoutOf(ctx, sheet)]) {
      const at = one?.writes?.find(written => written.name === name);
      if (at) return {scope: record.parent, file: one.file, from: at.from, to: at.to};
    }
    return null;
  }
  // Where an instance its schematic makes is built: the first line of the
  // layout sheet of the module it is in that names it.
  function builtAt(ctx, path) {
    const record = ctx.merged.instances.get(path);
    if (!record?.parent) return null;
    const sheet = sheetOf(ctx, record.parent), layout = layoutOf(ctx, sheet), name = path.slice(record.parent.length + 1);
    if (!layout || layout.writes?.some(one => one.name === name)) return null;
    const lines = [...named(sheet, layout)].filter(([, names]) => names.includes(name)).map(([line]) => line);
    if (!lines.length) return null;
    const first = Math.min(...lines);
    return {scope: record.parent, file: layout.file, from: first, to: first};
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
    const head = document.querySelector('#identity [data-line="name"] .identity-actions');
    const path = ctx.selected.kind === "instances" ? ctx.selected.id : ctx.selected.kind === "none" ? ctx.scope : null;
    const at = path && writtenAt(ctx, path);
    if (!head || !at) return;
    const control = PFUI.icon("code", `Where it is written: ${at.file}:${at.from} (Ctrl-click it in a drawing)`,
      () => show(ctx, at, path), "identity-source");
    head.appendChild(control);
    const built = builtAt(ctx, path);
    if (built) head.appendChild(PFUI.icon("layout", `Where it is built: ${built.file}:${built.from}`,
      () => show(ctx, built, path), "identity-layout"));
  }
  // The lines picked in the sheet open now, as what a comment is about.
  function pickedOn(ctx) {
    const sheet = shown(ctx), picked = ctx.reportState(ctx.scope, "source").lines;
    return sheet && picked ? PFComments.lines(ctx.scope, sheet.file, sheet.text, picked.from, picked.to) : null;
  }
  return {start, render, available, tokens, picked: pickedOn, comment, writtenAt, builtAt, show, identity};
})();
if (typeof module !== "undefined") module.exports = PFSource;
