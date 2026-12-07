/* The sidebar: the selected thing, and only that.
 *
 * One structure for every selection, so a thing is found by where it is:
 * three zones, always drawn and always in this order, none of which moves or
 * changes height because a selection has nothing for it. Identity, four
 * lines (name, type, where it is, purpose). Tabs, the same ones in the same
 * order for every part and module: Pinout (IO for a module), Channels,
 * About, Findings; a tab with nothing in it is dimmed and keeps its place.
 * And at the foot the view, Layout and 3D, at the height the reader gave it:
 * a part with nothing to draw shows the empty frame. What a selection lacks
 * is said by dimming and emptiness, never by a sentence.
 *
 * Two tables, and no third, and which one a selection gets depends only on
 * what it is. A thing with ports, a component or a module, gets Port ·
 * Connection · To, one row per connection at a port. A thing made of
 * connections, a cable, a net or a harness section, gets Connection · From ·
 * To, one row per connection. Every row is read from the connections the
 * build recorded: no far end is ever found by walking nets.
 *
 * Everything here reads the selection and the built design; selecting and
 * following are the shell's, so a click here arrives the same way as one on
 * the drawing. Nothing is concluded here that the build did not record.
 */
const PFInspector = (() => {
  const {$, el, button, svg, activate, localName, quantity, domainLabel} = PFUI;
  // The first heading of a table of ports is what the face's domain calls a
  // port, from the table of words; a module's are its io fields.
  const capital = word => word.charAt(0).toUpperCase() + word.slice(1);
  const portTable = domain => [capital(PF.words(domain).port), "Connection", "To"];
  const IO_TABLE = ["Io", "Connection", "To"], CONNECTION_TABLE = ["Connection", "From", "To"];
  // Which face of a part the reader chose, per part. It is the reader's, not
  // the selection's, so it survives selecting something else and coming back.
  const faceChoice = new Map();
  // The tab and the view the reader chose last. Both are the reader's and
  // carry over to the next selection: a tab is kept where it has something
  // to show there, and a dimmed one only for the selection it was pressed on.
  // A selection's first tab is one choice whatever it is called, Pinout, IO
  // or Carries: it is the tab of what the selection is made of.
  const FIRST = "first";
  let wanted = {tab: FIRST, on: null}, viewChoice = "layout";

  // --- What the selection is --------------------------------------------------
  // The kind of thing a selection is, read from what the build recorded.
  function kindOf(idx, path, kind = "instances") {
    if (kind === "connections") return idx.connections.has(path) ? "connection" : null;
    if (kind === "nets") return idx.nets.has(path) ? "net" : null;
    const record = idx.instances.get(path);
    if (!record) return null;
    if (idx.cables.has(path)) return "cable";
    return record.kind === "module" ? "module" : "component";
  }

  // --- Small builders ----------------------------------------------------------
  // A path as read from where the drawing is: below the scope, from the
  // scope; elsewhere, from the sheet's root, whose name every path repeats.
  const relative = (path, scope) => path.startsWith(scope + "/") ? path.slice(scope.length + 1)
    : path.includes("/") ? path.slice(path.indexOf("/") + 1) : path;
  // A link names a thing and is the only control in a table that navigates.
  // In a row on a node it carries that node along: the thing it names is
  // selected, and the node stays highlighted.
  function link(ctx, path, label = relative(path, ctx.scope), net = null) {
    const item = button(label, event => { event.stopPropagation(); ctx.select("instances", path, net); }, "link");
    item.dataset.select = path;
    return item;
  }
  // A port named the way a reader finds it: its part and its port. Following
  // it opens the face of the part that port is on.
  function portLink(ctx, idx, id, net = null) {
    const port = idx.ports.get(id);
    if (!port) return el("span", id);
    const item = button(`${relative(port.instance, ctx.scope)}.${port.name}`, event => {
      event.stopPropagation();
      const face = facesOf(idx, idx.instances.get(port.instance))?.find(one => one.ports.some(p => p.id === id));
      if (face) faceChoice.set(port.instance, face.id);
      ctx.select("instances", port.instance, net);
    }, "link");
    item.dataset.select = port.instance; item.dataset.port = id;
    return item;
  }
  // A net by its name, as a link to the net.
  function netLink(ctx, idx, net, label = ctx.netLabel(net)) {
    const item = button(label, event => { event.stopPropagation(); ctx.select("nets", net, net); }, "link net-link");
    item.dataset.net = net; item.title = net;
    return item;
  }
  // A connection by what is built: its designator and colour, or mated.
  function connectionLink(ctx, idx, id) {
    const net = idx.connections.get(id)?.net || null;
    const item = button(PF.connectionLabel(idx, id), event => { event.stopPropagation(); ctx.select("connections", id, net); },
      "link connection-link");
    item.dataset.connection = id; item.title = id;
    // A conductor with a colour shows it, as the line in the drawing does.
    const stated = idx.conductors.get(id)?.attributes?.colour, colour = stated && PF.wireColour(stated);
    if (colour?.colours.length) {
      const swatch = el("span", undefined, "wire-swatch");
      swatch.dataset.wireColour = colour.label;
      swatch.style.background = colour.inks.length > 1
        ? `linear-gradient(135deg, ${colour.inks[0]} 0 55%, ${colour.inks[1]} 55% 100%)` : colour.inks[0];
      item.prepend(swatch);
    }
    return item;
  }
  // Where one end of a connection is: the ports it lands on, else the io it
  // names, else free.
  function endCell(ctx, idx, one, end, net) {
    const at = one?.[end];
    if (at?.lands?.length) return joined(at.lands.map(id => portLink(ctx, idx, id, net)));
    if (at?.at?.io) return el("span", `${relative(one.owner, ctx.scope)}.${at.at.io}`, "io-end");
    return at?.at === "free" ? el("span", "free", "free-end") : "";
  }
  // A table whose rows may each be on one node. Clicking anywhere in such a
  // row highlights that node; the row, and every other row on the
  // highlighted node, is marked.
  // Whether a row is on what is followed: on its node, or, where one wire
  // is followed, that wire's row.
  const onTrace = (ctx, net, connection) => ctx.highlight.kind === "connections"
    ? !!connection && ctx.highlight.connections.has(connection) : ctx.highlight.nets.has(net);
  function table(columns, rows, className = "", ctx = null) {
    const node = el("table", undefined, `pin-table ${className}`), head = el("thead"), line = el("tr");
    for (const name of columns) { const cell = el("th", name); cell.scope = "col"; line.appendChild(cell); }
    head.appendChild(line); node.appendChild(head);
    const body = el("tbody");
    for (const row of rows) {
      const tr = el("tr");
      if (row.attrs) Object.assign(tr.dataset, row.attrs);
      row.cells.forEach((value, n) => {
        const cell = el("td");
        cell.dataset.column = columns[n];
        for (const part of [value].flat()) if (part !== null && part !== undefined)
          cell.append(typeof part === "string" ? document.createTextNode(part) : part);
        tr.appendChild(cell);
      });
      if (row.className) tr.className = row.className;
      if (ctx && row.net) {
        tr.dataset.net = row.net;
        tr.classList.add("net-row");
        tr.classList.toggle("highlight", onTrace(ctx, row.net, row.attrs?.connection));
        PFUI.activate(tr, () => ctx.followNet(row.net));
        tr.removeAttribute("role");
      }
      body.appendChild(tr);
    }
    node.appendChild(body);
    return node;
  }
  const joined = parts => parts.flatMap((part, n) => n ? [", ", part] : [part]);
  // A number of things, by the word for one.
  const count = (n, word) => `${n} ${word}${n === 1 ? "" : "s"}`;

  // The route a conductor takes on its harness's formboard, as the build
  // derived it, with its sections in order from end a.
  function routeOf(idx, id) {
    for (const harness of idx.harnesses.values()) for (const route of harness.routes || [])
      if ((route.conductors || []).includes(id)) return {harness, route};
    return null;
  }
  // A part's ports in its type's order.
  function portsOf(idx, record) {
    const order = idx.design.types?.[record.type]?.port_order || [];
    return [...(idx.instancePorts.get(record.path) || [])].sort((a, b) => {
      const x = order.indexOf(a.name), y = order.indexOf(b.name);
      return (x < 0 ? Infinity : x) - (y < 0 ? Infinity : y) || a.name.localeCompare(b.name, undefined, {numeric: true});
    });
  }
  // The faces of a part: one per physical view where its type states more
  // than one with the ports each shows (a mating face first, as it is made;
  // a port no view shows is on each),
  // else one per domain where its ports are in two. Each face is one picture
  // and one table. Null for a part with one face.
  function facesOf(idx, record) {
    if (!record || record.kind !== "component") return null;
    const ports = portsOf(idx, record);
    const views = PF.views(idx, record.path).filter(view => !view.missing && (view.regions || []).length);
    if (views.length > 1) {
      const faces = views.map(view => {
        const shows = new Set(view.regions.map(region => region.port));
        return {id: view.id, label: view.label || view.id, mating: view.kind === "mating-face", view,
          ports: ports.filter(port => shows.has(port.name))};
      });
      // A port no view draws, a connector's shell, is on every face's table.
      const unshown = ports.filter(port => !faces.some(face => face.ports.includes(port)));
      for (const face of faces) face.ports.push(...unshown);
      return [...faces.filter(face => face.mating), ...faces.filter(face => !face.mating)];
    }
    const domains = PF.DOMAINS.filter(domain => ports.some(port => port.domain === domain));
    if (domains.length < 2) return null;
    // A view whose regions reach ports draws the face of their domain and
    // no other: a transmitter's connector is its electrical face, and its
    // fluidic face stays empty until a view of its process side exists. A
    // view with no regions is of the whole part, on each face.
    const drawn = PF.views(idx, record.path).filter(one => !one.missing);
    const reaches = (view, domain) => !(view.regions || []).length ||
      view.regions.some(region => ports.some(port => port.name === region.port && port.domain === domain));
    return domains.map(domain => ({id: domain, label: domainLabel(domain), domain,
      view: drawn.find(view => reaches(view, domain)) || null,
      ports: ports.filter(port => port.domain === domain)}));
  }
  // The face of a part shown now: the reader's choice, else the first.
  function faceOf(idx, record) {
    const faces = facesOf(idx, record);
    if (!faces) return null;
    return faces.find(face => face.id === faceChoice.get(record.path)) || faces[0];
  }

  // --- Zone 1: Identity --------------------------------------------------------
  // Four lines, each at its own place for every selection and never
  // labelled, since the place says what a line is: the name, the type, where
  // it is, and its purpose in this project. A line with nothing for this
  // selection stays, empty, so the next one never moves. A value the sheet
  // gives it is in About, not here.
  const LINES = ["name", "type", "where", "purpose"];
  function identity(lines) {
    $("identity").replaceChildren(...LINES.map(line => {
      // The name line is a row: the name, and at its right end the controls
      // on what it names, which keep their places.
      const node = el("div", line === "name" ? undefined : lines[line] || "", line === "name" ? "identity-name" : "identity-line");
      if (line === "name") node.append(el("span", lines.name || "", "identity-title"), el("span", undefined, "identity-actions"));
      node.dataset.line = line;
      if (lines[line]) node.title = lines[line];
      return node;
    }));
  }
  // Where a thing is: the modules above it, as a path is read.
  const where = path => (path || "").split("/").filter(Boolean).join(" / ");
  // What a thing is: its kind, then the product or the sheet it is, as a
  // reader orders or opens it. A part is its maker and part number (else
  // its model or series); a module the sheet that makes it.
  function typeLine(record, kind = PF.identity(record).type) {
    if (record.kind === "module") return facts(kind, record.type);
    const part = record.aspects?.part || {};
    const product = [part.mpn, part.model, part.designation, part.series].find(value => typeof value === "string" && value);
    return facts(kind, [part.manufacturer, product].filter(Boolean).join(" "));
  }
  // Where a control on what the sidebar names goes: the name line's right
  // end. The first one put there is the rightmost.
  const actions = () => $("identity").querySelector('[data-line="name"] .identity-actions');
  // A module drawn on this Schematic opens or closes in place from its
  // name line too, as its box's toggle does.
  function frameToggle(ctx, record) {
    if (ctx.view !== "schematic" || PF.fromLibrary(record) || record.path === ctx.scope ||
      !PF.within(record.path, ctx.scope)) return;
    const open = ctx.drawnOpen(record.path);
    const control = PFUI.icon(open ? "collapse" : "expand", `${open ? "Close" : "Open"} ${localName(record.path)} in place on this sheet`,
      () => ctx.toggleFrame(record.path), "identity-frame");
    control.dataset.frameToggle = record.path; control.dataset.frameOpen = String(open);
    // Leftmost, as it is there only on a Schematic: the others stay put.
    actions().prepend(control);
  }
  const facts = (...values) => values.filter(Boolean).join(" · ");
  // A value as the sheet gave it: a colour by its code, a quantity with its
  // unit. A structure is not a value, and is read in its own tab.
  function valueText(key, value) {
    if (key === "colour" && typeof value === "string") {
      const colour = PF.wireColour(value);
      return colour.colours.length ? colour.label : value;
    }
    return quantity(value) || (["string", "number", "boolean"].includes(typeof value) ? String(value) : null);
  }
  // An instance's own attribute values, key beside value. Its purpose has
  // its own line in the identity.
  const attributeRows = record => Object.entries(record?.attributes || {})
    .filter(([key]) => key !== "purpose").map(([key, value]) => [key, valueText(key, value)]).filter(([, text]) => text !== null);

  // --- Zone 3: The view ----------------------------------------------------------
  // Layout and 3D, always there, at the height the reader gave the zone, so
  // nothing above it moves between selections. Layout draws the face of a
  // part shown now; where the part has more than one face, a stack of chips
  // in the frame's corner chooses among them by their short names, and the
  // choice changes the drawing and the Pinout table together. A view with
  // nothing to draw is an empty frame, and its tab is dimmed. 3D is empty
  // until a part has a model. The reader frames the drawing: the wheel zooms
  // about the pointer, a drag pans, and Fit shows the whole face again. A
  // different face opens whole; the same face redrawn keeps its framing.
  const framing = PFUI.framed($("picture-frame"));
  const VIEWS = [["layout", "Layout"], ["3d", "3D"]];
  function picture(ctx, record) {
    const zone = $("picture"), path = record?.path || null, idx = ctx.snapshotFor("instances", path);
    const faces = record ? facesOf(idx, record) : null, face = record ? faceOf(idx, record) : null;
    const available = path ? PF.views(idx, path).filter(view => !view.missing) : [];
    const chosen = face ? face.view : available[0] || null;
    const has = {layout: available.length > 0, "3d": false};
    const tabs = $("picture-tabs"), frame = $("picture-frame");
    tabs.replaceChildren(...VIEWS.map(([id, label]) => {
      const choice = button(label, () => { viewChoice = id; render(ctx); }, "picture-tab");
      choice.setAttribute("role", "tab"); choice.dataset.view = id;
      choice.setAttribute("aria-selected", String(id === viewChoice));
      choice.classList.toggle("nil", !has[id]);
      return choice;
    }));
    frame.replaceChildren();
    const drawing = viewChoice === "layout" ? chosen : null;
    zone.classList.toggle("empty", !drawing);
    $("picture-fit").disabled = !drawing;
    if (viewChoice === "layout" && faces) {
      const chips = el("div", undefined, "picture-faces");
      chips.id = "picture-faces"; chips.setAttribute("role", "tablist");
      for (const one of faces) {
        const chip = button(one.label, () => { faceChoice.set(path, one.id); render(ctx); }, "picture-face");
        chip.setAttribute("role", "tab"); chip.dataset.face = one.id;
        chip.setAttribute("aria-selected", String(one.id === face.id));
        chip.classList.toggle("nil", !one.view);
        chips.appendChild(chip);
      }
      frame.appendChild(chips);
    }
    if (!drawing) { framing.clear(); return; }
    const canvas = svg("svg", {id: "preview-canvas", role: "img",
      preserveAspectRatio: "xMidYMid meet", "aria-label": `${drawing.label} of ${path}`});
    canvas.dataset.face = face?.id || drawing.id;
    drawPhysical(ctx, canvas, drawing, path, {domain: face?.domain || null, onPort: port => ctx.followNet(port.net)});
    frame.appendChild(canvas);
    // The drawing keeps a margin to the frame, and clear of the chips: its
    // box starts right of them, so a chip never covers a contact.
    const chips = $("picture-faces");
    frame.style.setProperty("--faces", chips ? `${chips.offsetLeft + chips.offsetWidth}px` : "0px");
    framing.show(`${path}|${drawing.id}|${face?.domain || ""}`, [0, 0, drawing.width, drawing.height]);
  }
  {
    $("picture-fit").addEventListener("click", () => framing.fit());
    // The view's height: its upper edge is dragged, and the height is kept
    // for every selection after. The tabs keep room over it.
    PFUI.sizeBy($("picture-edge"), {key: "pf-picture-height", property: "--picture-height", axis: "y", sign: -1,
      size: () => $("picture").getBoundingClientRect().height,
      limits: () => [140, $("inspector").clientHeight - $("identity").offsetHeight - 160]});
  }
  // A physical view: its art, its landmarks, and a region per port. A
  // port is marked while its node is highlighted. Where the view is
  // drawn to be read (the sidebar's picture, a face on a cabinet's plate) a
  // port is also a control, and `onPort` says what clicking it does.
  function drawPhysical(ctx, canvas, chosen, path, {idx = ctx.snapshotFor("instances", path), filterDomains = false, domain = null, onPort = null} = {}) {
    for (const stroke of chosen.draw)
      canvas.appendChild(svg("path", {d: stroke.d, class: `view-art ${stroke.fill && stroke.fill !== "none" ? "fill-" + stroke.fill : ""}`}));
    const size = Math.min(chosen.width, chosen.height);
    for (const landmark of chosen.landmarks || []) {
      const [x, y] = landmark.at, tick = size * 0.06;
      canvas.appendChild(svg("path", {d: `M ${x - tick} ${y} L ${x + tick} ${y} M ${x} ${y - tick} L ${x} ${y + tick}`, class: "landmark"}));
    }
    for (const region of chosen.regions || []) {
      const port = idx.ports.get(`${path}:${region.port}`);
      if (filterDomains && port && !ctx.domains.has(port.domain)) continue;
      if (domain && port && port.domain !== domain) continue;
      const traced = ctx.highlight.snapshot === "previous" ? ctx.old : ctx.current;
      const followed = port && traced === idx && ctx.highlight.ports.has(port.id);
      const shape = region.shape === "circle"
        ? svg("circle", {cx: region.cx, cy: region.cy, r: region.r})
        : svg("rect", {x: region.x, y: region.y, width: region.width, height: region.height});
      shape.setAttribute("class", `pin-region ${port?.domain || ""} ${followed ? "highlight" : ""}`);
      shape.dataset.port = region.port; shape.dataset.region = region.id;
      if (port) shape.dataset.portId = port.id;
      if (port && onPort && port.net) {
        activate(shape, event => { event?.stopPropagation(); onPort(port); });
        shape.setAttribute("aria-label", `${capital(PF.words(port.domain).port)} ${region.port}`);
      }
      canvas.appendChild(shape);
      const at = region.shape === "circle" ? [region.cx, region.cy] : [region.x + region.width / 2, region.y + region.height / 2];
      const room = region.shape === "circle" ? region.r : Math.min(region.width, region.height) / 2;
      canvas.appendChild(svg("text", {x: at[0], y: at[1], class: "region-label", "font-size": room * 0.9},
        region.label || region.id));
    }
  }

  // --- Zone 2: Tabs ------------------------------------------------------------
  // The tabs, each `{id, name, label, count, fill}`: all of them always
  // drawn, in their order. One with no `fill` has nothing for this selection
  // and is dimmed in its place; pressed, it shows its empty panel. The tab
  // shown is the one the reader chose last, where it has something here,
  // else the first that has.
  function tabs(key, list) {
    const bar = $("tab-bar"), panel = $("tab-panel");
    const shown = list.find(one => one.id === wanted.tab && (one.fill || wanted.on === key)) ||
      list.find(one => one.fill) || list[0];
    bar.replaceChildren(...list.map(one => {
      const tab = button(one.label || one.name, () => { wanted = {tab: one.id, on: key}; tabs(key, list); }, "tab");
      if (one.count) tab.appendChild(el("span", String(one.count), "tab-count"));
      tab.setAttribute("role", "tab"); tab.dataset.tab = one.name;
      tab.setAttribute("aria-selected", String(one === shown));
      tab.classList.toggle("nil", !one.fill);
      return tab;
    }));
    panel.replaceChildren();
    shown.fill?.(panel);
  }
  // A part's and a module's four tabs. Channels is filled from the build's
  // channels in a later step; until then it is in its place, dimmed.
  const partTabs = (key, first, about, findings, io = false) =>
    tabs(key, [{id: FIRST, name: "Pinout", label: io ? "IO" : "Pinout", fill: first},
      {id: "Channels", name: "Channels"}, about, findings]);
  // Any other selection: the table of what it is made of, under a name for
  // what it lists, then About and Findings.
  const otherTabs = (key, name, first, about, findings) => tabs(key, [{id: FIRST, name, fill: first}, about, findings]);

  // A section or a mounting is no subject a finding names: its Findings
  // tab is in its place, dimmed.
  const NO_FINDINGS = {id: "Findings", name: "Findings"};
  // Findings that cover this thing, as recorded, each naming what it is
  // about as a link: a net by its name. The tab counts them.
  function findingsTab(ctx, path) {
    const list = ctx.current.instances.has(path) ? PF.findings(ctx.current, path)
      : ctx.current.findings.filter(finding => (finding.subjects || []).includes(path));
    return {id: "Findings", name: "Findings", count: list.length, fill: list.length ? panel => {
      const items = el("ul", undefined, "record-list finding-list");
      for (const finding of list) items.appendChild(PFValidation.card(ctx, finding, ctx.current));
      panel.appendChild(items);
    } : null};
  }

  // What is true of every instance of a part: its type's documentation,
  // its part record as values, and its datasheet.
  function partOf(idx, record) {
    const type = idx.design.types?.[record.type] || {}, part = record.aspects?.part || {};
    const datasheet = typeof type.datasheet === "string" ? type.datasheet : typeof part.datasheet === "string" ? part.datasheet : null;
    const rows = [];
    if (part.manufacturer) rows.push(["manufacturer", part.manufacturer]);
    if (part.mpn) rows.push(["part number", part.mpn]);
    for (const [key, value] of Object.entries(part)) {
      if (["manufacturer", "mpn", "datasheet", "doc", "kind", "type", "spec"].includes(key)) continue;
      const text = quantity(value) || (typeof value === "string" || typeof value === "number" ? String(value) : null);
      if (text !== null) rows.push([key, text]);
    }
    // A cable's construction, as its datasheet states it.
    const spec = part.spec || {};
    const some = value => value && typeof value === "object" && Object.keys(value).length > 0;
    // Its conductors by count, and their gauge when they share one; each
    // conductor's own colour is on its connection.
    if (some(spec.conductors)) {
      const all = Object.values(spec.conductors);
      rows.push(["conductors", String(all.length)]);
      const gauges = [...new Set(all.map(one => quantity(one?.gauge)).filter(Boolean))];
      if (gauges.length === 1) rows.push(["gauge", gauges[0]]);
    }
    if (some(spec.pairs)) rows.push(["pairs",
      Object.entries(spec.pairs).map(([pair, cores]) => `${pair}: ${[cores].flat().join("/")}`).join(", ")]);
    const screens = spec.screens || spec.shields;
    if (some(screens)) rows.push(["screens", Object.entries(screens).map(([id, one]) =>
      `${id}: ${[one?.layers || []].flat().join(" + ")}${one?.cores ? `, ${PF.words("electrical").built}s ${one.cores.join(", ")}` : ""}${one?.drain ? `, drain ${one.drain}` : ""}`).join("; ")]);
    for (const [key, value] of Object.entries(spec)) {
      const text = quantity(value) || (typeof value === "string" || typeof value === "number" || typeof value === "boolean" ? String(value)
        : Array.isArray(value) ? value.join(", ") : null);
      if (text !== null && text !== "") rows.push([key, text]);
    }
    return {doc: PF.doc(idx, record), rows, datasheet};
  }
  // What the sheet writes on this instance: its purpose and its own doc.
  function projectOf(record) {
    const presentation = record?.aspects?.presentation || {};
    return {text: [PF.identity(record).purpose, presentation.doc || record?.doc || ""].filter(Boolean).join("\n\n")};
  }

  // The About tab: three blocks, always, in this order and each under its
  // key. In this project, what the sheet states of this one instance and
  // what the build counts in it; Attributes, the values the sheet gives it;
  // and the part (the sheet, for a module), what is true of every instance
  // of it, its datasheet last. A block with nothing keeps its place, empty.
  function aboutTab({project = {}, attributes = [], part = {}, partTitle = "The part"}) {
    const filled = project.text || project.rows?.length || attributes.length || part.doc || part.rows?.length || part.datasheet;
    return {id: "About", name: "About", fill: filled ? panel => {
      const block = (title, fill) => {
        const section = el("section", undefined, "doc-block");
        section.appendChild(el("h3", title));
        fill(section);
        if (section.children.length === 1) section.appendChild(el("span", undefined, "doc-none"));
        panel.appendChild(section);
      };
      const prose = (section, text) => { for (const paragraph of PF.paragraphs(text || "")) section.appendChild(el("p", paragraph, "doc-text")); };
      block("In this project", section => {
        prose(section, project.text);
        if (project.rows?.length) section.appendChild(valueList(project.rows));
      });
      block("Attributes", section => { if (attributes.length) section.appendChild(valueList(attributes)); });
      block(partTitle, section => {
        prose(section, part.doc);
        if (part.rows?.length) section.appendChild(valueList(part.rows));
        if (part.datasheet) {
          try {
            const url = new URL(part.datasheet);
            if (["http:", "https:"].includes(url.protocol)) {
              const anchor = el("a", "Datasheet", "datasheet-link"); anchor.href = url.href;
              anchor.target = "_blank"; anchor.rel = "noopener noreferrer";
              section.appendChild(anchor);
            }
          } catch { /* Not a link. */ }
        }
      });
    } : null};
  }
  // Values, key beside value. A key is the design's own word and stays as
  // written; a value too long for the sidebar wraps.
  function valueList(rows) {
    const list = el("dl", undefined, "facts");
    for (const [key, value] of rows) {
      const term = el("dt", key), text = el("dd", value);
      text.title = value;
      list.append(term, text);
    }
    return list;
  }

  // --- The two tables ----------------------------------------------------------
  // Port · Connection · To: one row per connection at a port, in the type's
  // port order. Where nothing is built at a port its row names the net, and
  // the other port on it, or how many ports it has, as a link to the net. A
  // port that is the only one on its net keeps its row, empty.
  function unbuilt(ctx, idx, name, net, others, attrs) {
    if (!others.length) return {attrs, net, cells: [name, "", ""]};
    const to = others.length === 1 ? portLink(ctx, idx, others[0], net) : netLink(ctx, idx, net, `${others.length} ports`);
    return {attrs: {...attrs, unbuilt: "true"}, net, cells: [name, netLink(ctx, idx, net), to]};
  }
  const portsOnNet = (idx, net) => idx.design.ports.filter(port => port.net === net).map(port => port.id);
  // A face names its ports the way the face is marked: `back.1` on the
  // wire entry is port 1 there.
  function shortNames(ports) {
    const prefix = ports[0]?.name.includes(".") ? ports[0].name.slice(0, ports[0].name.indexOf(".") + 1) : "";
    return prefix && ports.every(port => port.name.startsWith(prefix)) ? name => name.slice(prefix.length) : name => name;
  }
  // What a pin does, as its type states it. It is the type's and stays
  // with the part: no other table and no trace carries it.
  const portDoc = (idx, port) => idx.design.types?.[idx.instances.get(port.instance)?.type]?.ports?.[port.name]?.doc || "";
  function portRows(ctx, idx, ports, named = name => name, described = false) {
    const head = port => described ? [named(port.name, port), portDoc(idx, port)] : [named(port.name, port)];
    return ports.flatMap(port => {
      const at = idx.atPort.get(port.id) || [];
      if (!at.length) {
        const row = unbuilt(ctx, idx, named(port.name, port), port.net,
          portsOnNet(idx, port.net).filter(id => id !== port.id), {portId: port.id});
        return [{...row, cells: [...head(port), ...row.cells.slice(1)]}];
      }
      return at.map(({id, other}) => ({attrs: {portId: port.id, connection: id}, net: port.net,
        cells: [...head(port), connectionLink(ctx, idx, id), endCell(ctx, idx, idx.conductors.get(id), other, port.net)]}));
    });
  }
  // The trace: every port on the followed node, in a port table like a
  // part's, its first cell naming the part and port, which selects the part.
  // A node is in one domain, so the table says Pin or Port as that domain does.
  function traceTable(ctx, ids) {
    const idx = ctx.merged;
    const ports = ids.map(id => idx.ports.get(id)).filter(Boolean)
      .sort((a, b) => a.instance.localeCompare(b.instance, undefined, {numeric: true}) ||
        a.name.localeCompare(b.name, undefined, {numeric: true}));
    return table(portTable(ports[0]?.domain || "electrical"),
      portRows(ctx, idx, ports, (name, port) => portLink(ctx, idx, port.id)), "connections trace-table", ctx);
  }
  // Connection · From · To: one row per connection, its ends as recorded.
  function connectionRow(ctx, idx, id, {member, ...extra} = {}) {
    const one = idx.conductors.get(id), net = idx.connections.get(id)?.net || null;
    return {attrs: {connection: id, ...(member ? {member} : {})}, net, ...extra,
      cells: [connectionLink(ctx, idx, id), endCell(ctx, idx, one, "a", net), endCell(ctx, idx, one, "b", net)]};
  }
  // A cable's conductors in the cable's own order: by designator, a screen
  // after the cores it encloses.
  const byDesignator = idx => (x, y) => PF.connectionName(idx, x).localeCompare(PF.connectionName(idx, y), undefined, {numeric: true});

  // --- One renderer per kind of selection --------------------------------------
  function component(ctx, record) {
    const idx = ctx.merged, path = record.path;
    identity({name: localName(path), type: typeLine(record), where: where(record.parent), purpose: PF.identity(record).purpose});
    picture(ctx, record);
    const face = faceOf(idx, record), ports = face ? face.ports : portsOf(idx, record);
    const pinout = !ports.length ? null : panel => {
      // A face is in one domain, so a table never mixes them.
      const domain = face?.domain || ports[0].domain;
      // A Description column where the type says what any of these pins do.
      const described = ports.some(port => portDoc(idx, port));
      const columns = portTable(domain);
      const node = table(described ? [columns[0], "Description", ...columns.slice(1)] : columns,
        portRows(ctx, idx, ports, face?.view ? shortNames(ports) : undefined, described), "connections", ctx);
      if (face) node.dataset.face = face.id;
      panel.appendChild(node);
    };
    partTabs(`instances:${path}`, pinout,
      aboutTab({project: projectOf(record), attributes: attributeRows(record), part: partOf(idx, record)}), findingsTab(ctx, path));
  }

  // What a module holds, counted: its parts, and its conductors and cables.
  // A conductor of a cable is counted with its cable.
  function contents(idx, path) {
    const inside = idx.design.instances.filter(one => one.path !== path && PF.within(one.path, path));
    const parts = inside.filter(one => one.kind === "component" && !idx.cables.has(one.path)).length;
    const cables = inside.filter(one => idx.cables.has(one.path)).length;
    const loose = [...idx.conductors.values()].filter(one => one.by === "conductor" && !one.cable && PF.within(one.owner, path)).length;
    return [["parts", String(parts)], ...(cables ? [["cables", String(cables)]] : []),
      ...(loose ? [[`${PF.words("electrical").built}s`, String(loose)]] : [])];
  }

  // A module's ports are its io fields. A connection is at one where it
  // crosses the module's edge there: one end inside, on a port or on this io,
  // and the other outside.
  function module(ctx, record) {
    const idx = ctx.merged, path = record.path;
    // An assembly's kind (Cabinet, Harness, System), the kind its sheet's
    // last call names, is its type: what the workshop builds it as.
    identity({name: localName(path), type: typeLine(record), where: where(record.parent), purpose: PF.identity(record).purpose});
    frameToggle(ctx, record);
    picture(ctx, null);
    const declared = Object.entries(record.aspects?.["pf.io"] || {}).sort(([, a], [, b]) => (a.at ?? 0) - (b.at ?? 0));
    const fields = declared.flatMap(([name, io]) => io.fields || Object.keys(record.io || {}).filter(field =>
      field === name || field.startsWith(name + ".") || field.startsWith(name + "[")));
    const inside = port => PF.within(idx.ports.get(port)?.instance || "", path);
    // What is built at a field is a conductor on its net, or one that leaves
    // its own module at an io field on that net: a lead on a net of the
    // harness's own reaches the field through that io, not through the net.
    const leaves = net => [...idx.conductors.values()].filter(one => ["a", "b"].some(end =>
      one[end]?.at?.io && idx.instances.get(one.owner)?.io?.[one[end].at.io] === net)).map(one => one.id);
    const rows = fields.flatMap(field => {
      const net = record.io[field], seen = new Set(), rows = [];
      const row = (id, to) => { seen.add(id); rows.push({attrs: {io: field, connection: id}, net, cells: [field, connectionLink(ctx, idx, id), to]}); };
      for (const id of new Set([...(idx.netConnections.get(net) || []), ...leaves(net)])) {
        const one = idx.conductors.get(id);
        for (const [end, other] of [["a", "b"], ["b", "a"]]) {
          if (seen.has(id)) continue;
          // A conductor of this module that leaves it at this field: it runs
          // to what its end there lands on, outside.
          if (one.owner === path && one[end].at?.io === field) {
            row(id, joined((one[end].lands || []).filter(port => !inside(port)).map(port => portLink(ctx, idx, port, net))));
            continue;
          }
          // One that lands here and runs on outside, or comes from outside
          // this module and ends free there, cut back.
          if (!one[end].lands?.some(inside)) continue;
          const outside = (one[other].lands || []).filter(port => !inside(port));
          if (outside.length) row(id, joined(outside.map(port => portLink(ctx, idx, port, net))));
          else if (!PF.within(one.owner, path) && one[other].at === "free") row(id, endCell(ctx, idx, one, other, net));
        }
      }
      return rows.length ? rows : [unbuilt(ctx, idx, field, net,
        portsOnNet(idx, net).filter(port => !inside(port)), {io: field})];
    });
    const io = rows.length ? panel => panel.appendChild(table(IO_TABLE, rows, "connections", ctx)) : null;
    partTabs(`instances:${path}`, io, aboutTab({project: {...projectOf(record), rows: contents(idx, path)},
      attributes: attributeRows(record), part: partOf(idx, record), partTitle: "The sheet"}), findingsTab(ctx, path), true);
  }

  // A connection: what is built, the net it builds as a link, its ends, how
  // each end is finished, and the run it takes through a harness. Its first
  // tab is its Ends.
  function connection(ctx, id) {
    const idx = ctx.merged, record = idx.connections.get(id), one = idx.conductors.get(id);
    identity({name: PF.connectionName(idx, id), type: PF.connectionKind(record, idx),
      where: where(record.cable || record.owner), purpose: ""});
    picture(ctx, null);
    const found = routeOf(idx, id);
    const fill = panel => {
      const about = el("dl", undefined, "connection-facts");
      const fact = (term, ...value) => { about.append(el("dt", term), el("dd")); about.lastChild.append(...value); };
      fact("Net", netLink(ctx, idx, record.net));
      if (record.cable) fact("Cable", link(ctx, record.cable, relative(record.cable, ctx.scope), record.net));
      for (const end of ["a", "b"]) {
        const finished = record.aspects?.terminations?.[end];
        if (finished) fact(`End ${end}`, [finished.form, ...(finished.parts || []).map(part =>
          [part.spec, part.standard].filter(Boolean).join(" "))].filter(Boolean).join(" · "));
      }
      if (found) fact("Runs through", ...joined((found.route.segments || []).map(section => {
        const segment = found.harness.segments?.[section] || {};
        const pick = button([section, typeof segment.length === "number" ? `${segment.length} mm` : ""].filter(Boolean).join(" · "),
          event => { event.stopPropagation(); ctx.selectSection(found.harness.assembly, section, record.net); }, "link");
        pick.dataset.section = section;
        return pick;
      })));
      panel.appendChild(about);
      panel.appendChild(table(CONNECTION_TABLE, [connectionRow(ctx, idx, id)], "connections", ctx));
    };
    otherTabs(`connections:${id}`, "Ends", fill,
      aboutTab({attributes: attributeRows({attributes: one?.attributes || record.attributes}), part: partOf(idx, record)}),
      findingsTab(ctx, id));
  }

  // A cable: its conductors, in the cable's own order.
  function cable(ctx, record) {
    const idx = ctx.merged, path = record.path;
    identity({name: localName(path), type: typeLine(record, "Cable"), where: where(record.parent), purpose: PF.identity(record).purpose});
    picture(ctx, null);
    const ids = [...(idx.cables.get(path) || [])].sort(byDesignator(idx));
    const conductors = ids.length ? panel => panel.appendChild(table(CONNECTION_TABLE,
      ids.map(id => connectionRow(ctx, idx, id)), "connections", ctx)) : null;
    otherTabs(`instances:${path}`, capital(`${PF.words("electrical").built}s`), conductors,
      aboutTab({project: projectOf(record), attributes: attributeRows(record), part: partOf(idx, record)}), findingsTab(ctx, path));
  }

  // A net: its name, its class, the connections that build it and the
  // ports nothing built reaches. Whether it is open is a finding's to say.
  function net(ctx, id) {
    const idx = ctx.merged, record = idx.nets.get(id);
    const ids = [...(idx.netConnections.get(id) || [])].sort(byDesignator(idx));
    const ports = portsOnNet(idx, id), reached = new Set(ids.flatMap(one => ["a", "b"]
      .flatMap(end => idx.conductors.get(one)?.[end]?.lands || [])));
    identity({name: ctx.netLabel(id), type: `${humanDomain(record.domain)} net`, where: where(record.owner),
      purpose: record.class ? `class ${record.class}` : ""});
    picture(ctx, null);
    const rows = [...ids.map(one => connectionRow(ctx, idx, one)),
      ...ports.filter(port => !reached.has(port)).map(port => ({attrs: {portId: port, unbuilt: "true"}, net: id,
        cells: [el("span", ctx.netLabel(id), "net-name"), portLink(ctx, idx, port, id), ""]}))];
    const connections = rows.length ? panel => panel.appendChild(table(CONNECTION_TABLE, rows, "connections", ctx)) : null;
    otherTabs(`nets:${id}`, "Connections", connections,
      aboutTab({project: {rows: [["ports", String(ports.length)], ["connections", String(ids.length)]]}}), findingsTab(ctx, id));
  }
  const humanDomain = domain => domain ? domainLabel(domain) : "";

  // A section of a harness: what it carries, between its two ends.
  function section(ctx) {
    const {scope: harness, id} = ctx.selected, idx = ctx.merged;
    const segment = idx.harnesses.get(harness)?.segments?.[id];
    const nodes = idx.harnesses.get(harness)?.nodes || {};
    const end = node => nodes[node]?.label || (nodes[node]?.instance ? relative(nodes[node].instance, harness) : node);
    identity({name: id, type: "Harness section", where: where(harness), purpose: segment?.label});
    picture(ctx, null);
    const members = segment?.members || [];
    otherTabs(`section:${harness}:${id}`, "Carries", members.length ? panel => carriesTable(ctx, panel, members) : null,
      aboutTab({project: {rows: segment ? [["from", end(segment.from)], ["to", end(segment.to)]] : []},
        attributes: typeof segment?.length === "number" ? [["length", `${segment.length} mm`]] : []}),
      NO_FINDINGS);
  }
  // What one would see cutting the harness here: the build's ordered
  // members, a cable with its conductors under it, then the loose conductors.
  function carriesTable(ctx, panel, members) {
    const idx = ctx.merged;
    const cables = members.filter(one => one.kind === "cable"), loose = members.filter(one => one.kind !== "cable");
    const conductors = cables.reduce((sum, one) => sum + (one.conductors || []).length, 0) + loose.length;
    panel.appendChild(el("div", `${cables.length} ${cables.length === 1 ? "cable" : "cables"} · ` +
      count(conductors, PF.words("electrical").built), "carries-count"));
    // A conductor is on one node, and its row highlights it; a cable's own
    // row is on several and highlights nothing.
    const rows = [];
    for (const one of cables) {
      rows.push({attrs: {member: one.path}, className: "member-row",
        cells: [link(ctx, one.path, relative(one.path, ctx.selected.scope)), "", ""]});
      for (const id of one.conductors || []) rows.push(connectionRow(ctx, idx, id, {className: "member-row core", member: id}));
    }
    for (const one of loose) rows.push(connectionRow(ctx, idx, one.path, {className: "member-row", member: one.path}));
    panel.appendChild(table(CONNECTION_TABLE, rows, "carries", ctx));
  }

  // Mounting hardware, a rail or a duct: a part, so it has a part's tabs,
  // and its pins and channels are dimmed, as it has none.
  function mounting(ctx) {
    const {what, record} = ctx.selected;
    identity({name: what, type: PFPanel.partName(record.part), where: where(ctx.selected.scope), purpose: ""});
    picture(ctx, null);
    const part = record.part || {};
    const rows = Object.entries(part).filter(([key]) => !["datasheet", "doc", "kind"].includes(key))
      .map(([key, value]) => [key === "mpn" ? "part number" : key, quantity(value) || String(value)]);
    partTabs(`mounting:${ctx.selected.id}`, null,
      aboutTab({part: {doc: part.doc || "", rows, datasheet: typeof part.datasheet === "string" ? part.datasheet : null}}),
      NO_FINDINGS);
  }

  function render(ctx) {
    const selected = ctx.selected, idx = ctx.merged;
    $("inspector").dataset.selection = ["instances", "connections", "nets"].includes(selected.kind)
      ? kindOf(idx, selected.id, selected.kind) || "none" : selected.kind;
    if (selected.kind === "section") return section(ctx);
    if (selected.kind === "mounting") return mounting(ctx);
    if (selected.kind === "connections" && idx.connections.has(selected.id)) return connection(ctx, selected.id);
    if (selected.kind === "nets" && idx.nets.has(selected.id)) return net(ctx, selected.id);
    // Nothing selected is the opened module, shown exactly as selecting it
    // from its parent shows it: a module looks the same from both sides.
    const record = idx.instances.get(selected.kind === "instances" ? selected.id : ctx.scope);
    if (!record) return;
    const kind = kindOf(idx, record.path);
    if (kind === "cable") return cable(ctx, record);
    if (kind === "module") return module(ctx, record);
    return component(ctx, record);
  }
  // Highlighting changes nothing in the sidebar but which rows are marked
  // and which ports on the picture are.
  function refreshHighlight(ctx) {
    for (const row of document.querySelectorAll("#tab-panel tr[data-net]"))
      row.classList.toggle("highlight", onTrace(ctx, row.dataset.net, row.dataset.connection));
    const traced = ctx.highlight.snapshot === "previous" ? ctx.old : ctx.current;
    for (const region of document.querySelectorAll("#picture .pin-region[data-port-id]"))
      region.classList.toggle("highlight", ctx.highlight.ports.has(region.dataset.portId) && !!traced);
  }
  return {render, drawPhysical, refreshHighlight, kindOf, facesOf, traceTable};
})();
if (typeof module !== "undefined") module.exports = PFInspector;
