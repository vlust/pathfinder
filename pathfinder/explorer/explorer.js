/* The library explorer: one library as `pf library serve` reads it, and one
 * of its types at a time.
 *
 * The server writes three files beside this page and rewrites them when the
 * library changes: `library.json`, the catalogue of this one library (each
 * file, the types it defines and the record each describes itself with);
 * `sources.json`, every file's text by the label a load names it with; and
 * `library-status.json`, whose `version` says when the other two changed.
 * The page asks for the status every second, so a part a session is
 * writing appears as it is written.
 *
 * Add asks for a part to be added, from what the reader pastes: a link, a
 * part number, notes. Repair asks for the part shown to be read again. Each
 * starts a session at once, a T3 Code thread where the server allows it or
 * a command the reader copies, with the `adding-parts` skill named in its
 * prompt; the server keeps each request with its thread (`/requests`).
 *
 * State is a mark beside a type, the same everywhere: amber where its
 * source does not state a value, a red outline where a bought part has no
 * datasheet, red where its file does not read, a green outline where the
 * day its values were read is recorded.
 */
const PFExplorer = (() => {
  const {$, el, svg, icon, button, paint, paintView} = PFUI;
  let library = null, sources = {}, version = null, editor = null;
  // What the server says about requests: whether it takes them, the
  // sessions it can start, and the requests made so far.
  let asking = null, repairing = null;

  // --- What a type is -------------------------------------------------------
  const record = type => type.record || {};
  const part = type => record(type).aspects?.part || {};
  const made = type => [part(type).manufacturer, part(type).mpn].filter(Boolean).join(" ");
  const sourced = type => record(type).type?.sourced || {};
  const unread = type => Object.entries(sourced(type).unread || {});
  // A type's one mark: what most needs a look, else that it was read.
  function state(type) {
    if (unread(type).length) return "unread";
    if (part(type).mpn && !record(type).type?.datasheet) return "missing";
    if (sourced(type).read) return "read";
    return "";
  }
  const key = (file, type) => `${file.path}:${type.name}`;
  const label = path => `${library.name}/${path}`;

  // --- The list -------------------------------------------------------------
  // Every word of the filter must be in a type's names, maker, part number,
  // kind, file or doc, as `pf library find` searches.
  function matches(file, type, words) {
    const text = [file.path, type.name, type.id, type.kind, type.doc, made(type), part(type).kind,
      record(type).type?.datasheet].filter(Boolean).join(" ").toLowerCase();
    return words.every(word => text.includes(word));
  }
  function list() {
    const words = $("filter").value.toLowerCase().split(/\s+/).filter(Boolean);
    const nav = $("list"), chosen = selected();
    nav.replaceChildren();
    let shown = 0, total = 0, current = null;
    for (const file of library.files) {
      const types = file.defines.filter(type => matches(file, type, words));
      total += file.defines.length;
      if (!types.length && !(file.error && !words.length)) continue;
      const head = el("div", undefined, "file");
      head.append(el("span", file.path));
      if (file.error) head.append(el("span", file.error, "error"));
      nav.append(head);
      for (const type of types) {
        shown++;
        const row = el("button", undefined, "type");
        row.type = "button"; row.dataset.kind = type.kind;
        row.setAttribute("aria-current", String(key(file, type) === chosen));
        const mark = el("span", undefined, "mark"); mark.dataset.state = file.error ? "failed" : state(type);
        row.append(mark, el("span", type.name, "name"), el("span", part(type).mpn || "", "mpn"));
        row.title = type.doc || "";
        row.addEventListener("click", () => { location.hash = encodeURIComponent(key(file, type)); });
        nav.append(row);
        if (key(file, type) === chosen) current = row;
      }
    }
    $("count").textContent = words.length ? `${shown} / ${total}` : String(total);
    return current;
  }
  // The list, with the chosen type's row brought into view when it is not.
  function reveal() {
    const row = list();
    if (row) row.scrollIntoView({block: "nearest"});
  }

  // --- One type -------------------------------------------------------------
  const selected = () => decodeURIComponent(location.hash.slice(1));
  function find() {
    const chosen = selected();
    for (const file of library.files)
      for (const type of file.defines) if (key(file, type) === chosen) return {file, type};
    return null;
  }
  function section(title, ...content) {
    const node = el("section");
    node.append(el("h3", title), ...content);
    return node;
  }
  function table(heads, rows) {
    const node = el("table"), head = el("tr");
    for (const name of heads) head.append(el("th", name));
    node.append(head);
    for (const row of rows) node.append(row);
    return node;
  }
  function row(cells, className) {
    const node = el("tr", undefined, className);
    for (const cell of cells) {
      const td = el("td", undefined, cell?.prose ? "prose" : undefined);
      if (cell instanceof Node) td.append(cell); else td.textContent = cell?.text ?? cell ?? "";
      node.append(td);
    }
    return node;
  }
  const value = v => v && typeof v === "object" && "value" in v ? `${v.value} ${v.unit || ""}`.trim()
    : Array.isArray(v) ? v.join(", ") : typeof v === "object" ? JSON.stringify(v) : String(v);

  // A drawing in its own frame, sized to its art: a symbol with each
  // anchor's marking beside it, or a physical view with its regions.
  // A face is drawn in millimetres and a symbol in drawing units, so each
  // has its own scale; the height follows the drawing's own aspect.
  function figure(caption, width, height, scale, draw) {
    const node = el("figure"), pad = Math.max(width, height) * 0.06;
    const picture = svg("svg", {viewBox: `${-pad} ${-pad} ${width + 2 * pad} ${height + 2 * pad}`,
      width: Math.round(Math.min(560, Math.max(200, width * scale)))});
    draw(picture);
    node.append(picture, el("figcaption", caption));
    return node;
  }
  function drawings(type) {
    const out = [], ty = record(type).type || {};
    const uses = record(type).aspects?.presentation?.symbol || {};
    for (const [lens, use] of Object.entries(uses)) {
      const def = ty.symbols?.[use.name];
      if (!def?.draw) continue;
      out.push(figure(lens === "default" ? use.name : `${lens} · ${use.name}`, def.width || 100, def.height || 100, 2, picture => {
        paint(def, picture);
        const written = new Set((def.text || []).map(word => word.text));
        for (const [anchor, [x, y]] of Object.entries(def.anchors || {})) {
          const marking = use.anchors?.[anchor] ?? anchor;
          picture.append(svg("circle", {cx: x, cy: y, r: 2, class: "anchor"}));
          if (!written.has(marking)) {
            const left = x <= (def.width || 0) / 2;
            picture.append(svg("text", {x: x + (left ? -4 : 4), y: y - 3, class: "anchor-label",
              "text-anchor": left ? "end" : "start"}, marking));
          }
        }
      }));
    }
    for (const id of record(type).aspects?.presentation?.representations || Object.keys(ty.representations || {})) {
      const view = ty.representations?.[id];
      if (!view?.draw) continue;
      out.push(figure(view.label || id, view.width, view.height, 14, picture => paintView(view, picture)));
    }
    return out;
  }
  // The pins: a row per port in the type's order, its marking, the
  // parameter a sheet passes it by, its domain as a mark, and its doc.
  function pins(type) {
    const ports = record(type).type?.ports || {};
    const order = record(type).type?.port_order || Object.keys(ports);
    const names = [...order, ...Object.keys(ports).filter(name => !order.includes(name))];
    if (!names.length) return null;
    return table(["Marking", "Parameter", "Description"], names.map(name => {
      const port = ports[name] || {};
      const marking = el("span"); marking.append(el("span", undefined, `domain ${port.domain || ""}`), name);
      return row([marking, port.parameter || name, {text: port.doc || "", prose: true}]);
    }));
  }
  function fields(type) {
    const entries = Object.entries(part(type)).filter(([name]) => !["doc", "datasheet"].includes(name));
    return entries.length ? table(["Field", "Value"], entries.map(([name, v]) => row([name, value(v)]))) : null;
  }
  // Where the values were read: the link, the day, each value the source
  // does not state with why, and the converted copies kept in the library.
  function source(type) {
    const ty = record(type).type || {}, nodes = [];
    if (ty.datasheet) {
      const link = el("a", ty.datasheet); link.href = ty.datasheet; link.target = "_blank"; link.rel = "noopener noreferrer";
      const line = el("div", undefined, "sourced"); line.append(link);
      if (sourced(type).read) line.append(el("span", `  ${sourced(type).read}`));
      nodes.push(line);
    }
    const kept = library.datasheets?.[part(type).mpn];
    if (kept?.length) {
      const files = el("div", undefined, "files");
      for (const name of kept) {
        const link = el("a", name); link.href = `datasheets/${encodeURIComponent(part(type).mpn)}/${encodeURIComponent(name)}`;
        link.target = "_blank"; files.append(link);
      }
      nodes.push(files);
    }
    if (unread(type).length)
      nodes.push(table(["Not stated", "Why"], unread(type).map(([name, why]) => row([name, {text: why, prose: true}], "unread"))));
    return nodes.length ? nodes : null;
  }
  // The lines that define it: from its line to the next definition's.
  function code(file, type) {
    const text = sources[label(file.path)];
    if (!text || !type.line) return null;
    const lines = text.split("\n");
    const after = file.defines.map(other => other.line).filter(line => line > type.line).sort((a, b) => a - b)[0];
    let end = (after || lines.length + 1) - 1;
    while (end > type.line && !lines[end - 1].trim()) end--;
    const pre = el("pre", undefined, "code");
    pre.style.setProperty("--from", type.line - 1);
    for (const line of lines.slice(type.line - 1, end)) pre.append(el("span", line || " "));
    return pre;
  }
  function show() {
    const zone = $("part"), found = find();
    zone.replaceChildren();
    if (!found) return;
    const {file, type} = found, ty = record(type).type || {};
    const title = el("div", undefined, "title");
    title.append(el("h2", type.name), el("span", type.kind, "kind"));
    if (type.id && type.id !== type.name) title.append(el("span", type.id, "id"));
    if (asking) title.append(button("Repair", () => ask({file: file.path, name: type.name})));
    if (editor && type.line) title.append(icon("editor", `Open ${file.path}:${type.line} in ${editor}`,
      () => fetch("editor", {method: "POST", headers: {"Content-Type": "application/json"},
        body: JSON.stringify({file: label(file.path), line: type.line})})));
    zone.append(title);
    if (made(type)) zone.append(el("div", made(type), "made"));
    const doc = ty.doc || type.doc;
    if (doc) {
      const prose = el("div", undefined, "doc");
      for (const paragraph of doc.split(/\n\s*\n/)) prose.append(el("p", paragraph.replace(/\s*\n\s*/g, " ")));
      zone.append(prose);
    }
    const art = drawings(type);
    if (art.length) { const row = el("div", undefined, "drawings"); row.append(...art); zone.append(section("Drawings", row)); }
    const pinTable = pins(type); if (pinTable) zone.append(section("Pins", pinTable));
    const fieldTable = fields(type); if (fieldTable) zone.append(section("Part", fieldTable));
    const read = source(type); if (read) zone.append(section("Source", ...read));
    const lines = code(file, type); if (lines) zone.append(section(`${file.path}:${type.line}`, lines));
  }

  // --- Asking for a part -----------------------------------------------------
  // One panel under the head: what to repair when it is a repair, the text,
  // the two ways to start, and every request so far with its thread.
  async function requests() {
    const answer = await fetch("requests", {cache: "no-store"}).catch(() => null);
    asking = answer?.ok ? await answer.json() : null;
    $("add").hidden = !asking;
    if (asking && !$("asking").hidden) drawAsking();
  }
  function ask(repair = null) {
    repairing = repair;
    $("asking").hidden = false;
    drawAsking();
    $("ask-text").focus();
  }
  async function start(via) {
    const text = $("ask-text").value;
    const answer = await fetch("requests", {method: "POST", headers: {"Content-Type": "application/json"},
      body: JSON.stringify({text, repair: repairing, via})});
    const said = await answer.json();
    if (!answer.ok) { $("ask-said").textContent = said.error; return; }
    if (said.command) await navigator.clipboard?.writeText(said.command).catch(() => {});
    $("ask-text").value = ""; repairing = null;
    await requests();
    $("ask-said").replaceChildren(said.link ? Object.assign(el("a", said.thread), {href: said.link, target: "_blank", rel: "noopener noreferrer"})
      : el("span", said.command ? "Copied" : said.thread || ""));
  }
  function drawAsking() {
    $("ask-repair").textContent = repairing ? repairing.name : "";
    $("ask-repair").hidden = !repairing;
    $("ask-t3").hidden = !asking.sessions?.t3;
    $("ask-t3").title = asking.sessions?.t3 === "worktree" ? "A new thread, in a new worktree of the library" : "A new thread, in the library's folder";
    $("ask-copy").title = `A command that starts ${asking.sessions?.agent || "an agent"} on this request`;
    const list = $("ask-list");
    list.replaceChildren(...[...asking.requests].reverse().map(request => {
      const line = el("div", undefined, "asked");
      const what = request.repair ? `${request.repair.name}  ${request.text.split("\n")[0]}` : request.text.split("\n")[0];
      line.append(el("span", what, request.repair ? "asked-text repair" : "asked-text"));
      const session = request.session;
      if (session?.via === "t3") {
        const link = el("a", session.thread);
        if (session.link) { link.href = session.link; link.target = "_blank"; link.rel = "noopener noreferrer"; }
        line.append(link);
      } else line.append(el("span", session?.via || "", "asked-via"));
      line.append(icon("clear", "Remove this request", async () => {
        await fetch(`requests/${request.id}`, {method: "DELETE", headers: {"Content-Type": "application/json"}});
        await requests();
      }));
      return line;
    }));
  }

  // --- Live -----------------------------------------------------------------
  // The status line: beside each mark, how many types carry it.
  function counts(said) {
    const items = [];
    for (const [name, mark] of [["read", "read"], ["unread", "unread"], ["missing", "missing"], ["failed", "failed"]]) {
      const item = el("span", undefined, "count"); item.dataset.count = String(said[name] || 0);
      const square = el("span", undefined, "mark"); square.dataset.state = mark;
      item.append(square, String(said[name] || 0));
      items.push(item);
    }
    $("state").replaceChildren(...items);
  }
  async function load() {
    const [read, text] = await Promise.all(["library.json", "sources.json"].map(name =>
      fetch(name, {cache: "no-store"}).then(answer => answer.ok ? answer.json() : null)));
    if (!read) return;
    library = read; sources = text || {};
    document.title = library.name;
    $("library").textContent = library.name;
    reveal(); show();
  }
  async function poll() {
    try {
      const status = await (await fetch("library-status.json", {cache: "no-store"})).json();
      const fresh = $("freshness");
      fresh.dataset.state = status.state;
      fresh.textContent = status.state === "failed" ? status.error : "";
      if (status.counts) counts(status.counts);
      if (status.version !== version) { version = status.version; await load(); }
    } catch (_) {
      $("freshness").dataset.state = "failed"; $("freshness").textContent = "not served";
    } finally { setTimeout(poll, 1000); }
  }
  function start() {
    $("filter").addEventListener("input", list);
    addEventListener("hashchange", () => { reveal(); show(); });
    $("theme").addEventListener("click", () => {
      const light = document.documentElement.dataset.theme !== "light";
      document.documentElement.dataset.theme = light ? "light" : "dark";
      try { localStorage.setItem("pf-theme", light ? "light" : "dark"); } catch (_) {}
    });
    $("actions").append(Object.assign(icon("plus", "Add a part", () => {
      if ($("asking").hidden || repairing) ask(); else $("asking").hidden = true;
    }), {id: "add", hidden: true}));
    $("ask-t3").addEventListener("click", () => start("t3"));
    $("ask-copy").addEventListener("click", () => start("command"));
    $("ask-close").addEventListener("click", () => { $("asking").hidden = true; repairing = null; });
    $("ask-text").addEventListener("keydown", event => {
      if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) {
        event.preventDefault(); start(asking?.sessions?.t3 ? "t3" : "command");
      }
      if (event.key === "Escape") $("ask-close").click();
    });
    requests().then(() => { if (library) show(); });
    fetch("editor", {cache: "no-store"}).then(answer => answer.ok ? answer.json() : null)
      .then(said => { editor = said?.name || null; if (library) show(); }).catch(() => {});
    poll();
  }
  return {start, state, matches};
})();
if (typeof module !== "undefined") module.exports = PFExplorer;
else PFExplorer.start();
