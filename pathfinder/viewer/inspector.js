/* The sidebar: the selected thing, and only that.
 *
 * Three zones, always in this order and each at a fixed place and height:
 * Identity (who it is), Picture (what it looks like, where its type has a
 * physical view) and Tabs (Connections, Documentation, Findings, each drawn
 * only when it has something for this selection). Nothing sits between them.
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
  const TABS = ["Connections", "Pinout", "Documentation", "Findings"];
  const PINOUT_TABLE = ["Cavity", "Net", "Conductor", "Colour", "Finish", "Mates with"];
  // The first heading of a table of ports is what the face's domain calls a
  // port, from the table of words; a module's are its io fields.
  const capital = word => word.charAt(0).toUpperCase() + word.slice(1);
  const portTable = domain => [capital(PF.words(domain).port), "Connection", "To"];
  const IO_TABLE = ["Io", "Connection", "To"], CONNECTION_TABLE = ["Connection", "From", "To"];
  // Which face of a part the reader chose, per part. It is the reader's, not
  // the selection's, so it survives selecting something else and coming back.
  const faceChoice = new Map();
  let shown = {key: null, tab: "Connections"};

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
        tr.classList.toggle("highlight", ctx.highlight.nets.has(row.net));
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
    const view = PF.views(idx, record.path).find(one => !one.missing) || null;
    return domains.map(domain => ({id: domain, label: domainLabel(domain), domain, view,
      ports: ports.filter(port => port.domain === domain)}));
  }
  // The face of a part shown now: the reader's choice, else the first.
  function faceOf(idx, record) {
    const faces = facesOf(idx, record);
    if (!faces) return null;
    return faces.find(face => face.id === faceChoice.get(record.path)) || faces[0];
  }

  // --- Zone 1: Identity --------------------------------------------------------
  // Five lines, each at its own place for every selection and never
  // labelled, since the place says what a line is: the name, the type, the
  // parent, the purpose in this project, and the attribute values. A line
  // with nothing for this selection stays, empty, so the next one never moves.
  const LINES = ["name", "type", "parent", "purpose", "attributes"];
  function identity(lines) {
    $("identity").replaceChildren(...LINES.map(line => {
      const node = el("div", lines[line] || "", line === "name" ? "identity-name" : "identity-line");
      node.dataset.line = line;
      if (lines[line]) node.title = lines[line];
      return node;
    }));
  }
  // A thing's type, where the project's libraries define it, opens that type
  // in the Library view with one click.
  function typeLink(ctx, record) {
    const key = record?.type;
    if (!key || !PFLibrary.known(key, ctx.merged)) return;
    const line = $("identity").querySelector('[data-line="type"]');
    const link = button(line.textContent || key, () => ctx.openLibrary(key), "link identity-type");
    link.dataset.libraryOpen = key; link.title = `${key} in the Library`;
    line.replaceChildren(link);
  }
  // A module drawn on this Schematic opens or closes in place from its
  // name line too, as its box's toggle does.
  function frameToggle(ctx, record) {
    if (ctx.view !== "schematic" || PF.fromLibrary(record) || record.path === ctx.scope ||
      !PF.within(record.path, ctx.scope)) return;
    const open = ctx.drawnOpen(record.path);
    const control = button(open ? "Close" : "Open", () => ctx.toggleFrame(record.path), "identity-frame");
    control.dataset.frameToggle = record.path; control.dataset.frameOpen = String(open);
    control.title = `${open ? "Close" : "Open"} ${localName(record.path)} in place on this sheet`;
    $("identity").querySelector('[data-line="name"]').appendChild(control);
  }
  const facts = (...values) => values.filter(Boolean).join(" · ");
  // An instance's own attribute values, as values: a colour by its code, a
  // quantity with its unit. Its tag is said only where it is not its name;
  // its purpose has its own line; a structure (a cable's conductors, its
  // part) is not a value and is read in its own tab.
  function attributeValues(record) {
    return facts(...Object.entries(record?.attributes || {}).map(([key, value]) => {
      if (key === "purpose" || (key === "tag" && value === localName(record.path))) return null;
      if (key === "colour" && typeof value === "string") {
        const colour = PF.wireColour(value);
        return colour.colours.length ? colour.label : value;
      }
      return quantity(value) || (["string", "number"].includes(typeof value) ? String(value) : null);
    }));
  }

  // --- Zone 2: Picture ---------------------------------------------------------
  // The face of a part shown now, with a switcher over it where the part has
  // more than one face. The switcher changes the picture and the table
  // together, so there is never a second table to match against a tab. The
  // reader frames the picture: the wheel zooms about the pointer, a drag
  // pans, and Fit shows the whole face again. A different face opens whole;
  // the same face redrawn keeps its framing.
  let framing = {key: null, box: null, whole: null};
  function picture(ctx, record, reserve) {
    const zone = $("picture"), path = record?.path || null, idx = ctx.snapshotFor("instances", path);
    const faces = record ? facesOf(idx, record) : null, face = record ? faceOf(idx, record) : null;
    const available = path ? PF.views(idx, path).filter(view => !view.missing) : [];
    const chosen = face ? face.view : available[0] || null;
    zone.hidden = !reserve;
    // A type with no physical view keeps the zone's place and draws nothing.
    zone.classList.toggle("empty", !chosen);
    $("picture-fit").hidden = !chosen;
    const tabs = $("picture-tabs"), frame = $("picture-frame");
    tabs.replaceChildren(); frame.replaceChildren();
    if (!reserve) { framing = {key: null, box: null, whole: null}; return; }
    for (const one of faces || []) {
      const choice = button(one.label, () => { faceChoice.set(path, one.id); render(ctx); }, "picture-tab");
      choice.setAttribute("role", "tab"); choice.dataset.face = one.id;
      choice.setAttribute("aria-selected", String(one.id === face.id));
      tabs.appendChild(choice);
    }
    // A part in one domain still says which: its domain's tab, chosen, and
    // the other's, which cannot be.
    const own = !faces && record?.kind === "component"
      ? PF.DOMAINS.filter(domain => portsOf(idx, record).some(port => port.domain === domain)) : [];
    if (own.length === 1) for (const domain of PF.DOMAINS) {
      const choice = button(domainLabel(domain), null, "picture-tab");
      choice.setAttribute("role", "tab"); choice.dataset.face = domain;
      choice.setAttribute("aria-selected", String(domain === own[0]));
      choice.disabled = domain !== own[0];
      if (choice.disabled) choice.title = `${localName(path)} has no ${domainLabel(domain).toLowerCase()} ${PF.words(domain).port}`;
      tabs.appendChild(choice);
    }
    if (!chosen) { framing = {key: null, box: null, whole: null}; return; }
    const key = `${path}|${chosen.id}|${face?.domain || ""}`, whole = [0, 0, chosen.width, chosen.height];
    if (framing.key !== key) framing = {key, box: [...whole], whole};
    const canvas = svg("svg", {id: "preview-canvas", role: "img", viewBox: framing.box.join(" "),
      preserveAspectRatio: "xMidYMid meet", "aria-label": `${chosen.label} of ${path}`});
    canvas.dataset.face = face?.id || chosen.id;
    drawPhysical(ctx, canvas, chosen, path, {domain: face?.domain || null, onPort: port => ctx.followNet(port.net)});
    frame.appendChild(canvas);
  }
  function frameTo(box) {
    framing.box = box;
    $("picture-frame").querySelector("svg")?.setAttribute("viewBox", box.join(" "));
  }
  // The point of the face under a point of the screen.
  function onFace(canvas, x, y) {
    const point = canvas.createSVGPoint(); point.x = x; point.y = y;
    return point.matrixTransform(canvas.getScreenCTM().inverse());
  }
  {
    const frame = $("picture-frame");
    // Zooming holds the point under the pointer still. Zoomed all the way
    // out the face is whole again; zoomed in, a fortieth of it fills the frame.
    frame.addEventListener("wheel", event => {
      const canvas = frame.querySelector("svg");
      if (!canvas || !framing.box || !event.deltaY) return;
      event.preventDefault();
      const unit = event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? frame.clientHeight : 1;
      const [x, y, w, h] = framing.box, [, , W] = framing.whole;
      const width = Math.min(W, Math.max(W / 40, w * Math.exp(event.deltaY * unit * .0015)));
      if (width >= W) return frameTo([...framing.whole]);
      const scale = width / w, at = onFace(canvas, event.clientX, event.clientY);
      frameTo([at.x - (at.x - x) * scale, at.y - (at.y - y) * scale, width, h * scale]);
    }, {passive: false});
    // A drag moves the face with the pointer. It becomes a drag only once
    // the pointer has moved, so a click on a port stays a click.
    frame.addEventListener("pointerdown", event => {
      const canvas = frame.querySelector("svg");
      if (event.button !== 0 || !canvas || !framing.box) return;
      const start = {x: event.clientX, y: event.clientY, box: [...framing.box], scale: canvas.getScreenCTM().a};
      let dragging = false;
      const move = moved => {
        if (!dragging) {
          if (Math.hypot(moved.clientX - start.x, moved.clientY - start.y) < 4) return;
          dragging = true; frame.setPointerCapture(event.pointerId); frame.classList.add("panning");
        }
        const [x, y, w, h] = start.box;
        frameTo([x - (moved.clientX - start.x) / start.scale, y - (moved.clientY - start.y) / start.scale, w, h]);
      };
      const end = () => { frame.removeEventListener("pointermove", move); frame.classList.remove("panning"); };
      frame.addEventListener("pointermove", move);
      frame.addEventListener("pointerup", end, {once: true});
      frame.addEventListener("pointercancel", end, {once: true});
    });
    $("picture-fit").addEventListener("click", () => { if (framing.whole) frameTo([...framing.whole]); });
    // The picture's height: its lower edge is dragged, and the height is kept
    // for every selection after. The tabs keep room under it.
    PFUI.sizeBy($("picture-edge"), {key: "pf-picture-height", property: "--picture-height", axis: "y",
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

  // --- Zone 3: Tabs ------------------------------------------------------------
  // The tabs this selection has, in the fixed order; Connections by default.
  function tabs(key, panels) {
    const zone = $("tabs"), bar = $("tab-bar"), panel = $("tab-panel");
    const present = TABS.map((name, n) => ({name, ...panels[n]})).filter(one => one.fill);
    zone.hidden = !present.length;
    bar.replaceChildren(); panel.replaceChildren();
    if (!present.length) return;
    if (shown.key !== key || !present.some(one => one.name === shown.tab)) shown = {key, tab: present[0].name};
    for (const one of present) {
      const tab = button(one.label || one.name, () => { shown.tab = one.name; tabs(key, panels); }, "tab");
      tab.setAttribute("role", "tab"); tab.dataset.tab = one.name;
      tab.setAttribute("aria-selected", String(one.name === shown.tab));
      bar.appendChild(tab);
    }
    present.find(one => one.name === shown.tab).fill(panel);
  }

  // Findings that cover this thing, as recorded, each naming what it is
  // about as a link: a net by its name.
  function findingsTab(ctx, path) {
    const list = ctx.current.instances.has(path) ? PF.findings(ctx.current, path)
      : ctx.current.findings.filter(finding => (finding.subjects || []).includes(path));
    if (!list.length) return {};
    return {label: `Findings (${list.length})`, fill: panel => {
      const items = el("ul", undefined, "record-list finding-list");
      for (const finding of list) items.appendChild(PFValidation.card(ctx, finding, ctx.current));
      panel.appendChild(items);
    }};
  }

  // The Documentation tab: what is written on this instance in this project,
  // then what is true of every instance of its part or sheet. Its purpose
  // and its values are in the identity zone and are not said twice.
  function documentation(ctx, record, partTitle) {
    const idx = ctx.merged, type = idx.design.types?.[record.type] || {}, part = record.aspects?.part || {};
    const presentation = record.aspects?.presentation || {};
    const ownDoc = presentation.doc || record.doc || "";
    const datasheet = typeof type.datasheet === "string" ? type.datasheet : typeof part.datasheet === "string" ? part.datasheet : null;
    const typeDoc = PF.doc(idx, record);
    const partRows = [];
    if (part.manufacturer) partRows.push(["Manufacturer", part.manufacturer]);
    if (part.mpn) partRows.push(["Part number", part.mpn]);
    for (const [key, value] of Object.entries(part)) {
      if (["manufacturer", "mpn", "datasheet", "doc", "kind", "type", "spec"].includes(key)) continue;
      const text = quantity(value) || (typeof value === "string" || typeof value === "number" ? String(value) : null);
      if (text !== null) partRows.push([key, text]);
    }
    // A cable's construction, as its datasheet states it.
    const spec = part.spec || {};
    const some = value => value && typeof value === "object" && Object.keys(value).length > 0;
    // Its conductors by count, and their gauge when they share one; each
    // conductor's own colour is on its connection.
    if (some(spec.conductors)) {
      const all = Object.values(spec.conductors);
      partRows.push(["conductors", String(all.length)]);
      const gauges = [...new Set(all.map(one => quantity(one?.gauge)).filter(Boolean))];
      if (gauges.length === 1) partRows.push(["gauge", gauges[0]]);
    }
    if (some(spec.pairs)) partRows.push(["pairs",
      Object.entries(spec.pairs).map(([pair, cores]) => `${pair}: ${[cores].flat().join("/")}`).join(", ")]);
    const screens = spec.screens || spec.shields;
    if (some(screens)) partRows.push(["screens", Object.entries(screens).map(([id, one]) =>
      `${id}: ${[one?.layers || []].flat().join(" + ")}${one?.cores ? `, ${PF.words("electrical").built}s ${one.cores.join(", ")}` : ""}${one?.drain ? `, drain ${one.drain}` : ""}`).join("; ")]);
    for (const [key, value] of Object.entries(spec)) {
      const text = quantity(value) || (typeof value === "string" || typeof value === "number" || typeof value === "boolean" ? String(value)
        : Array.isArray(value) ? value.join(", ") : null);
      if (text !== null && text !== "") partRows.push([key, text]);
    }
    if (!ownDoc && !datasheet && !typeDoc && !partRows.length) return {};
    return {fill: panel => {
      const block = (title, fill) => {
        const section = el("section", undefined, "doc-block");
        section.appendChild(el("h3", title));
        fill(section); panel.appendChild(section);
      };
      if (ownDoc) block("In this project", section => {
        for (const paragraph of PF.paragraphs(ownDoc)) section.appendChild(el("p", paragraph, "doc-text"));
      });
      if (datasheet || typeDoc || partRows.length) block(partTitle, section => {
        if (datasheet) {
          try {
            const url = new URL(datasheet);
            if (["http:", "https:"].includes(url.protocol)) {
              const anchor = el("a", "Datasheet", "datasheet-link"); anchor.href = url.href;
              anchor.target = "_blank"; anchor.rel = "noopener noreferrer";
              section.appendChild(anchor);
            }
          } catch { /* Not a link. */ }
        }
        for (const paragraph of PF.paragraphs(typeDoc)) section.appendChild(el("p", paragraph, "doc-text"));
        if (partRows.length) section.appendChild(table(["", ""], partRows.map(([k, v]) => ({cells: [k, v]})), "facts"));
      });
    }};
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
  function portRows(ctx, idx, ports, named = name => name) {
    return ports.flatMap(port => {
      const at = idx.atPort.get(port.id) || [];
      if (!at.length) return [unbuilt(ctx, idx, named(port.name, port), port.net,
        portsOnNet(idx, port.net).filter(id => id !== port.id), {portId: port.id})];
      return at.map(({id, other}) => ({attrs: {portId: port.id, connection: id}, net: port.net,
        cells: [named(port.name, port), connectionLink(ctx, idx, id), endCell(ctx, idx, idx.conductors.get(id), other, port.net)]}));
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
    const idx = ctx.merged, path = record.path, identityOf = PF.identity(record);
    identity({name: localName(path), type: identityOf.type, parent: record.parent, purpose: identityOf.purpose,
      attributes: attributeValues(record)});
    typeLink(ctx, record);
    picture(ctx, record, true);
    const face = faceOf(idx, record), ports = face ? face.ports : portsOf(idx, record);
    const connections = !ports.length ? {} : {fill: panel => {
      // A face is in one domain, so a table never mixes them.
      const domain = face?.domain || ports[0].domain;
      const node = table(portTable(domain), portRows(ctx, idx, ports, face?.view ? shortNames(ports) : undefined), "connections", ctx);
      if (face) node.dataset.face = face.id;
      panel.appendChild(node);
    }};
    tabs(`instances:${path}`, [connections, pinout(ctx, record), documentation(ctx, record, "The part"), findingsTab(ctx, path)]);
  }

  // A connector's pinout, as its sheet states it: one row per cavity of each
  // face, with the net it carries, the conductor landed behind it and its
  // colour, what finishes that end, and the cavity it meets through the
  // derived mate. A spare cavity says so; two cavities on one net are each
  // their own row.
  function pinout(ctx, record) {
    const idx = ctx.merged, path = record.path, mating = record.aspects?.mating;
    const faces = (mating?.faces || (mating ? [{...mating, ports: mating.face}] : []))
      .filter(face => (face.cavities || []).length);
    if (!faces.length) return {};
    const spare = new Set((record.aspects?.["pf.not_connected"] || []).map(port => `${path}:${port}`));
    const own = (idx.design.nets || []).filter(net => net.owner === path);
    const behind = port => own.filter(net => (net.ports || []).includes(port))
      .flatMap(net => net.ports.filter(other => other !== port));
    const meets = new Map();
    for (const mate of idx.mates || []) {
      for (const [a, b] of mate.pairs || []) { meets.set(a, b); meets.set(b, a); }
    }
    const rows = faces.flatMap(face => face.cavities.map((cavity, n) => {
      const facePort = `${path}:${face.ports[n]}`, backs = behind(facePort);
      const at = backs.flatMap(port => idx.atPort.get(port) || []);
      const netOf = id => idx.ports.get(id)?.net;
      const carried = [...backs, facePort].map(netOf).find(net => net && portsOnNet(idx, net).length > 1) || null;
      const isSpare = backs.some(port => spare.has(port));
      const conductor = at.length ? joined(at.map(({id}) => connectionLink(ctx, idx, id)))
        : isSpare ? [el("span", "spare", "spare")] : [];
      const colour = at.map(({id}) => idx.conductors.get(id)?.attributes?.colour).filter(Boolean).join(", ");
      const finish = at.map(({id, end}) => {
        const finished = idx.connections.get(id)?.aspects?.terminations?.[end];
        return finished ? [finished.form, ...(finished.parts || []).map(part => part.mpn || part.spec)].filter(Boolean).join(" ") : "";
      }).filter(Boolean).join("; ");
      const other = meets.get(facePort);
      const cell = parts => { const span = el("span"); span.append(...parts); return span; };
      return {attrs: {portId: facePort}, net: carried,
        cells: [cavity, carried ? netLink(ctx, idx, carried) : "", cell(conductor), colour, finish,
          other && idx.ports.get(other) ? portLink(ctx, idx, other, carried) : ""]};
    }));
    return {fill: panel => panel.appendChild(table(PINOUT_TABLE, rows, "connections pinout", ctx))};
  }

  // What a module holds, counted: its parts, and its conductors and cables.
  // A conductor of a cable is counted with its cable.
  function contents(idx, path) {
    const inside = idx.design.instances.filter(one => one.path !== path && PF.within(one.path, path));
    const parts = inside.filter(one => one.kind === "component" && !idx.cables.has(one.path)).length;
    const cables = inside.filter(one => idx.cables.has(one.path)).length;
    const loose = [...idx.conductors.values()].filter(one => one.by === "conductor" && !one.cable && PF.within(one.owner, path)).length;
    return facts(`${parts} ${parts === 1 ? "part" : "parts"}`, cables ? `${cables} ${cables === 1 ? "cable" : "cables"}` : "",
      loose ? count(loose, PF.words("electrical").built) : "");
  }

  // A module's ports are its io fields. A connection is at one where it
  // crosses the module's edge there: one end inside, on a port or on this io,
  // and the other outside.
  function module(ctx, record) {
    const idx = ctx.merged, path = record.path, identityOf = PF.identity(record);
    identity({name: localName(path), type: identityOf.type, parent: record.parent, purpose: identityOf.purpose,
      attributes: facts(contents(idx, path), attributeValues(record))});
    typeLink(ctx, record);
    frameToggle(ctx, record);
    picture(ctx, null, false);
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
    const connections = rows.length ? {fill: panel => panel.appendChild(table(IO_TABLE, rows, "connections", ctx))} : {};
    tabs(`instances:${path}`, [connections, {}, documentation(ctx, record, "The sheet"), findingsTab(ctx, path)]);
  }

  // A connection: what is built, the net it builds as a link, its ends, how
  // each end is finished, and the run it takes through a harness.
  function connection(ctx, id) {
    const idx = ctx.merged, record = idx.connections.get(id), one = idx.conductors.get(id);
    identity({name: PF.connectionName(idx, id), type: PF.connectionKind(record, idx),
      parent: record.cable || record.owner, purpose: "",
      attributes: attributeValues({path: id, attributes: one?.attributes || record.attributes})});
    picture(ctx, null, false);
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
    tabs(`connections:${id}`, [{fill}, {}, {}, findingsTab(ctx, id)]);
  }

  function cable(ctx, record) {
    const idx = ctx.merged, path = record.path;
    // The product it is, which its box on the sheet no longer says.
    const part = record.aspects?.part || {};
    identity({name: localName(path), type: facts("Cable", [part.manufacturer, part.mpn].filter(Boolean).join(" ")), parent: record.parent, purpose: PF.identity(record).purpose,
      attributes: attributeValues(record)});
    typeLink(ctx, record);
    picture(ctx, null, false);
    const ids = [...(idx.cables.get(path) || [])].sort(byDesignator(idx));
    const connections = ids.length ? {fill: panel => panel.appendChild(table(CONNECTION_TABLE,
      ids.map(id => connectionRow(ctx, idx, id)), "connections", ctx))} : {};
    tabs(`instances:${path}`, [connections, {}, documentation(ctx, record, "The part"), findingsTab(ctx, path)]);
  }

  // A net: its name, its class, its ports, the connections that build it,
  // and whether it is built or open.
  function net(ctx, id) {
    const idx = ctx.merged, record = idx.nets.get(id);
    const ids = [...(idx.netConnections.get(id) || [])].sort(byDesignator(idx));
    const ports = portsOnNet(idx, id), reached = new Set(ids.flatMap(one => ["a", "b"]
      .flatMap(end => idx.conductors.get(one)?.[end]?.lands || [])));
    const open = idx.findings.filter(finding => finding.check === "open" && (finding.subjects || []).includes(id));
    const state = open.length ? open.map(finding => finding.message).join("; ")
      : ids.length ? "built" : ports.length > 1 ? "nothing built" : "";
    identity({name: ctx.netLabel(id), type: `${humanDomain(record.domain)} net`, parent: record.owner,
      purpose: record.class ? `class ${record.class}` : "",
      attributes: facts(`${ports.length} ${ports.length === 1 ? "port" : "ports"}`,
        `${ids.length} ${ids.length === 1 ? "connection" : "connections"}`, state)});
    picture(ctx, null, false);
    const rows = [...ids.map(one => connectionRow(ctx, idx, one)),
      ...ports.filter(port => !reached.has(port)).map(port => ({attrs: {portId: port, unbuilt: "true"}, net: id,
        cells: [el("span", ctx.netLabel(id), "net-name"), portLink(ctx, idx, port, id), ""]}))];
    const connections = rows.length ? {fill: panel => panel.appendChild(table(CONNECTION_TABLE, rows, "connections", ctx))} : {};
    tabs(`nets:${id}`, [connections, {}, {}, findingsTab(ctx, id)]);
  }
  const humanDomain = domain => domain ? domainLabel(domain) : "";

  function section(ctx) {
    const {scope: harness, id} = ctx.selected, idx = ctx.merged;
    const segment = idx.harnesses.get(harness)?.segments?.[id];
    const nodes = idx.harnesses.get(harness)?.nodes || {};
    const end = node => nodes[node]?.label || (nodes[node]?.instance ? relative(nodes[node].instance, harness) : node);
    identity({name: id, type: "Harness section", parent: harness, purpose: segment?.label,
      attributes: facts(segment ? `${end(segment.from)} to ${end(segment.to)}` : "",
        typeof segment?.length === "number" ? `${segment.length} mm` : "")});
    picture(ctx, null, false);
    const members = segment?.members || [];
    const carries = members.length ? {name: "Carries", fill: panel => carriesTable(ctx, panel, members)} : {};
    tabs(`section:${harness}:${id}`, [carries, {}, {}, {}]);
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

  function mounting(ctx) {
    const {what, record} = ctx.selected;
    identity({name: what, type: PFPanel.partName(record.part), parent: ctx.selected.scope});
    picture(ctx, null, false);
    const part = record.part || {};
    const rows = Object.entries(part).filter(([key]) => !["datasheet", "doc", "kind"].includes(key))
      .map(([key, value]) => [key === "mpn" ? "Part number" : key, quantity(value) || String(value)]);
    tabs(`mounting:${ctx.selected.id}`, [{}, {}, {fill: panel => {
      const block = el("section", undefined, "doc-block");
      block.appendChild(el("h3", "The part"));
      if (part.datasheet) {
        const anchor = el("a", "Datasheet", "datasheet-link"); anchor.href = part.datasheet;
        anchor.target = "_blank"; anchor.rel = "noopener noreferrer"; block.appendChild(anchor);
      }
      for (const paragraph of PF.paragraphs(part.doc || "")) block.appendChild(el("p", paragraph, "doc-text"));
      if (rows.length) block.appendChild(table(["", ""], rows.map(([k, v]) => ({cells: [k, v]})), "facts"));
      panel.appendChild(block);
    }}, {}]);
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
      row.classList.toggle("highlight", ctx.highlight.nets.has(row.dataset.net));
    const traced = ctx.highlight.snapshot === "previous" ? ctx.old : ctx.current;
    for (const region of document.querySelectorAll("#picture .pin-region[data-port-id]"))
      region.classList.toggle("highlight", ctx.highlight.ports.has(region.dataset.portId) && !!traced);
  }
  return {render, drawPhysical, refreshHighlight, kindOf, facesOf, traceTable};
})();
if (typeof module !== "undefined") module.exports = PFInspector;
