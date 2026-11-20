/* The Library view: what the project can use, as `pf library` lists it.
 *
 * Each library, its files, and per file the types they define, with their
 * kind and the first line of their doc; a type this design uses says how
 * often. Selecting a type shows what it is: its doc, its pins and ports by
 * domain, its attributes and its datasheet; a module from a library, which
 * the project tree and the drawings keep closed, shows what is inside it.
 * The list is the build's, read from the code; nothing here is concluded.
 * A type a function made, a D38999 or a configured HEAVYCON, is in no file
 * by name: the ones this design uses are listed after the libraries, by the
 * name their type gives, with the record the build wrote for them.
 */
const PFLibrary = (() => {
  const model = typeof PF !== "undefined" ? PF : require("./model.js");
  let parsed = null;
  const data = () => parsed ||= typeof document !== "undefined"
    ? JSON.parse(document.getElementById("library")?.textContent || "[]") : [];
  // The types this design uses that no file defines by name, grouped by the
  // first word of their name: what a function made from values.
  function made(idx) {
    const listed = new Set(data().flatMap(library => library.files.flatMap(file => file.defines.map(d => d.id))));
    const kinds = new Map(), named = new Map();
    for (const instance of idx.instances.values()) if (instance.type && !kinds.has(instance.type)) {
      kinds.set(instance.type, idx.cables.has(instance.path) ? "cable" : instance.kind);
      named.set(instance.type, instance.aspects?.part?.designation);
    }
    for (const one of idx.connections.values()) if (one.type && !one.cable && !kinds.has(one.type)) kinds.set(one.type, "conductor");
    const files = new Map();
    for (const [id, kind] of [...kinds].sort(([a], [b]) => a.localeCompare(b))) {
      const type = idx.design.types?.[id];
      if (listed.has(id) || !type || kind === "module") continue;
      const dot = id.indexOf("."), path = dot > 0 ? id.slice(0, dot) : id;
      if (!files.has(path)) files.set(path, {path, defines: []});
      files.get(path).defines.push({name: dot > 0 ? id.slice(dot + 1) : id, kind, id,
        doc: model.paragraphs(type.doc || "")[0] || named.get(id) || null, record: {type}});
    }
    return files.size ? [{name: "Made by a function in this design", files: [...files.values()]}] : [];
  }
  const all = idx => [...data(), ...(idx ? made(idx) : [])];
  // Whether the Library lists a type a design calls `id`.
  const known = (id, idx) => all(idx).some(library => library.files.some(file => file.defines.some(defined => defined.id === id)));

  // What a type is known by in this list: what a design calls it where it
  // has an id, else its library, file and name.
  const keyOf = (library, file, defined) => defined.id || `${library.name}/${file.path}#${defined.name}`;
  // How often this design uses a type: parts and modules by their type,
  // conductors and pipes by theirs.
  function uses(idx, id) {
    if (!id) return 0;
    let count = 0;
    for (const instance of idx.instances.values()) if (instance.type === id) count++;
    for (const one of idx.connections.values()) if (one.type === id && !one.cable) count++;
    return count;
  }
  function find(libraries, key) {
    for (const library of libraries) for (const file of library.files) for (const defined of file.defines)
      if (keyOf(library, file, defined) === key) return {library, file, defined};
    return null;
  }

  function render(ctx, ticket) {
    const {$, el, button} = PFUI, host = $("report"), state = ctx.reportState();
    const idx = ctx.merged, libraries = all(idx);
    host.replaceChildren(); host.setAttribute("aria-label", "Library");
    const page = el("div", undefined, "library");
    const list = el("nav", undefined, "library-list");
    list.setAttribute("aria-label", "Libraries");
    // Typing narrows the list in place, so the field keeps its focus.
    const search = el("input", undefined, "library-search");
    search.type = "search"; search.placeholder = "Find a type"; search.value = state.query || "";
    search.setAttribute("aria-label", "Find a type");
    search.addEventListener("input", () => { state.query = search.value; narrow(list, search.value); });
    list.appendChild(search);
    for (const library of libraries) {
      const block = el("section", undefined, "library-block");
      block.appendChild(el("h3", library.name, "library-name"));
      // A file that defines nothing a sheet uses is not listed.
      for (const file of library.files.filter(file => file.defines.length || file.error)) {
        const one = el("div", undefined, "library-file-block");
        one.appendChild(el("h4", file.path, "library-file"));
        if (file.error) one.appendChild(el("p", `Cannot be read: ${file.error}`, "library-error"));
        const items = el("ul");
        for (const defined of file.defines) {
          const key = keyOf(library, file, defined), used = uses(idx, defined.id);
          const item = el("li");
          item.dataset.find = [defined.name, defined.doc, defined.id, defined.kind].filter(Boolean).join(" ").toLowerCase();
          const choose = button(undefined, () => ctx.updateReport({selected: key}),
            `library-type ${state.selected === key ? "selected" : ""}`);
          choose.dataset.libraryType = key; choose.dataset.reportFocus = key;
          choose.append(el("span", defined.name, "library-type-name"), el("span", defined.kind, "library-kind"),
            ...(used ? [el("span", `used ${used}×`, "library-used")] : []),
            el("span", defined.doc || "(no doc)", "library-doc"));
          item.appendChild(choose); items.appendChild(item);
        }
        one.appendChild(items); block.appendChild(one);
      }
      list.appendChild(block);
    }
    narrow(list, state.query || "");
    page.append(list, detail(ctx, libraries, state.selected));
    host.appendChild(page);
    // The list and the type scroll apart; the list keeps its place.
    list.scrollTop = state.listTop || 0;
    list.addEventListener("scroll", () => { state.listTop = list.scrollTop; });
    host.querySelector(`[data-library-type="${CSS.escape(state.selected || "")}"]`)?.scrollIntoView({block: "nearest"});
    ctx.finish(ticket, {provider: "library", availability: "ready", libraryType: state.selected || ""});
  }

  // Hide what does not match, and a file or a library left with nothing.
  function narrow(list, text) {
    const query = text.trim().toLowerCase();
    for (const item of list.querySelectorAll("li[data-find]")) item.hidden = Boolean(query) && !item.dataset.find.includes(query);
    for (const file of list.querySelectorAll(".library-file-block"))
      file.hidden = Boolean(query) && ![...file.querySelectorAll("li")].some(item => !item.hidden);
    for (const block of list.querySelectorAll(".library-block"))
      block.hidden = Boolean(query) && ![...block.querySelectorAll("li")].some(item => !item.hidden);
  }
  // One type, as its record says it.
  function detail(ctx, libraries, key) {
    const {el} = PFUI, idx = ctx.merged, panel = el("section", undefined, "library-detail");
    panel.dataset.libraryDetail = key || "";
    const found = key && find(libraries, key);
    if (!found) { panel.appendChild(el("p", "Select a type to see what it is.", "library-hint")); return panel; }
    const {library, file, defined} = found, record = defined.record || {}, type = record.type || {};
    panel.append(el("h2", defined.name), el("p", `${defined.kind} · ${library.name}/${file.path}` +
      (defined.id ? ` · ${defined.id}` : ""), "library-where"));
    const doc = type.doc || defined.doc;
    if (doc) for (const paragraph of model.paragraphs(doc)) panel.appendChild(el("p", paragraph, "library-text"));
    const used = uses(idx, defined.id);
    panel.appendChild(el("p", used ? `Used ${used}× in this design.` : "Not used in this design.", "library-used-line"));
    // Pins and ports, by domain, each under its domain's word.
    const byDomain = new Map();
    for (const [marking, port] of Object.entries(type.ports || {})) {
      const domain = port?.domain || "electrical";
      if (!byDomain.has(domain)) byDomain.set(domain, []);
      byDomain.get(domain).push([marking, port?.parameter || ""]);
    }
    for (const [domain, rows] of byDomain) {
      const word = model.words(domain).port;
      panel.appendChild(table([`${word.charAt(0).toUpperCase()}${word.slice(1)}`, "Parameter"], rows, `ports-${domain}`));
    }
    const attributes = Object.entries(type.attributes || {});
    if (attributes.length) panel.appendChild(table(["Attribute", "Default"], attributes.map(([name, attribute]) =>
      [name, attribute?.default === undefined ? "" : typeof attribute.default === "object"
        ? `${attribute.default.value ?? ""} ${attribute.default.unit ?? ""}`.trim() : String(attribute.default)]), "attributes"));
    const datasheet = (type.datasheet || record.aspects?.part?.datasheet || "").split(/\s/)[0];
    if (datasheet && /^https?:\/\//.test(datasheet)) {
      const link = el("a", "Datasheet", "datasheet-link");
      link.href = datasheet; link.target = "_blank"; link.rel = "noopener noreferrer";
      panel.appendChild(link);
    }
    // A module from a library is a leaf everywhere else: here is its inside,
    // as the first instance of it in this design has it.
    if (defined.kind === "module") {
      const instance = [...idx.instances.values()].find(one => one.type === defined.id);
      if (instance) {
        const inside = [...idx.instances.values()].filter(one => one.parent === instance.path)
          .map(one => [one.path.slice(instance.path.length + 1), model.identity(one).type]);
        panel.appendChild(el("h3", `Inside ${instance.path.split("/").at(-1)}`, "library-inside"));
        panel.appendChild(table(["Part", "What it is"], inside, "inside"));
        const io = Object.keys(instance.io || {}).map(name => [name, model.netName(idx, instance.io[name])]);
        if (io.length) panel.appendChild(table(["Io", "Net"], io, "io"));
      }
    }
    return panel;
  }
  function table(columns, rows, name) {
    const {el} = PFUI, out = el("table", undefined, "pin-table library-table");
    out.dataset.libraryTable = name;
    const head = el("tr");
    for (const column of columns) head.appendChild(el("th", column));
    const thead = el("thead"); thead.appendChild(head);
    const body = el("tbody");
    for (const row of rows) { const tr = el("tr"); for (const cell of row) tr.appendChild(el("td", cell)); body.appendChild(tr); }
    out.append(thead, body);
    return out;
  }
  return {render, uses, keyOf, find, known, made, title: "Library"};
})();
if (typeof module !== "undefined") module.exports = PFLibrary;
