/* The sidebar: the selected thing, and only that.
 *
 * Three zones, always in this order and each at a fixed place and height:
 * Identity (who it is), Picture (what it looks like, where its type has a
 * physical view) and Tabs (Connections, Documentation, Findings, each drawn
 * only when it has something for this selection). Nothing sits between them.
 *
 * Everything here reads the selection and the built design; selecting and
 * following are the shell's, so a click here arrives the same way as one on
 * the drawing. Nothing is concluded here that the build did not record: a
 * table is made of records looked up, never of a rule applied.
 */
const PFInspector = (() => {
  const {$, el, button, svg, activate, localName, quantity, domainLabel} = PFUI;
  const TABS = ["Connections", "Documentation", "Findings"];
  // Which face of a component the reader chose, per component, and which
  // domain its Connections table shows. Both are the reader's, not the
  // selection's, so they survive selecting something else and coming back.
  const viewChoice = new Map(), domainChoice = new Map();
  let shown = {key: null, tab: "Connections"};

  // --- What the selection is --------------------------------------------------
  // The kind of thing a path is, read from what the build recorded about it.
  function kindOf(idx, path) {
    const record = idx.instances.get(path);
    if (!record) return null;
    if (idx.conductors.has(path)) {
      const parent = idx.instances.get(record.parent);
      return parent && parent.aspects?.part?.kind === "cable" ? "core" : "wire";
    }
    if (record.kind === "module" && record.aspects?.part?.kind === "cable") return "cable";
    return record.kind === "module" ? "module" : "component";
  }

  // --- Small builders ----------------------------------------------------------
  // A path as read from where the drawing is: below the scope, from the
  // scope; elsewhere, from the sheet's root, whose name every path repeats.
  const relative = (path, scope) => path.startsWith(scope + "/") ? path.slice(scope.length + 1)
    : path.includes("/") ? path.slice(path.indexOf("/") + 1) : path;
  // A link names a thing and is the only control in a table that navigates.
  // In a row on a potential it carries that potential along: the thing it
  // names is selected, and the potential stays highlighted.
  function link(ctx, path, label = relative(path, ctx.scope), net = null) {
    const item = button(label, event => { event.stopPropagation(); ctx.select("instances", path, net); }, "link");
    item.dataset.select = path;
    return item;
  }
  // A port named the way a reader finds it: its part and its pin.
  function portLink(ctx, idx, id, net = null) {
    const port = idx.ports.get(id);
    if (!port) return el("span", id);
    const item = link(ctx, port.instance, `${relative(port.instance, ctx.scope)}.${port.name}`, net);
    item.dataset.port = id;
    return item;
  }
  // A net's name, as text: the row it stands in is what highlights it.
  const netCell = (ctx, net) => net ? el("span", ctx.netLabel(net), "net-name") : "";
  // A table whose rows may each be on one potential. Clicking anywhere in
  // such a row highlights that potential; the row, and every other row on
  // the highlighted potential, is marked.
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

  // Where each conductor end lands, by the port it lands on: the build's
  // own record read the other way round.
  const landed = new WeakMap();
  function landings(idx) {
    if (landed.has(idx)) return landed.get(idx);
    const byPort = new Map();
    for (const conductor of idx.conductors.values()) for (const [end, other] of [["a", "b"], ["b", "a"]])
      for (const port of conductor[end]?.lands || []) {
        if (!byPort.has(port)) byPort.set(port, []);
        byPort.get(port).push({conductor, end, other: conductor[other]});
      }
    landed.set(idx, byPort);
    return byPort;
  }
  // The route a conductor takes on its harness's formboard, as the build
  // derived it, with its sections in order from end a.
  function routeOf(idx, path) {
    for (const harness of idx.harnesses.values()) for (const route of harness.routes || [])
      if ((route.conductors || []).includes(path) || route.carrier === path) return {harness, route};
    return null;
  }
  // The faces of a component, where its type states more than one: one per
  // physical view, with the type's pins that view shows. A view of kind
  // `mating-face` is a mating face and comes first; the others follow in the
  // type's order. A contact a type shows from both sides is in both tables:
  // what it mates with, and what is landed on it. Null when the type states
  // one face or none, or when a pin is on no face, which a single table
  // still lists.
  function facesOf(idx, record, ports) {
    const views = PF.views(idx, record.path).filter(view => !view.missing && (view.regions || []).length);
    if (views.length < 2) return null;
    const faces = views.map(view => {
      const contacts = new Set(view.regions.map(region => region.contact));
      return {id: view.id, label: view.label || view.id, mating: view.kind === "mating-face",
        ports: ports.filter(port => contacts.has(port.name))};
    });
    if (ports.some(port => !faces.some(face => face.ports.includes(port)))) return null;
    return [...faces.filter(face => face.mating), ...faces.filter(face => !face.mating)];
  }
  // The contacts a mating contact meets: on the other connector of each
  // pair the build derived, the face contacts on the same net.
  function matesOf(idx, port) {
    return (idx.mates || []).flatMap(mate => {
      const at = mate.connectors.indexOf(port.instance);
      if (at < 0 || !(mate.faces?.[at] || []).includes(port.id)) return [];
      return (mate.faces[1 - at] || []).filter(id => idx.ports.get(id)?.net === port.net);
    });
  }
  // A cable's cores in the cable's own order: the order its ends
  // declare its fields in, a screen's drain after its screen.
  function coresOf(idx, path) {
    const record = idx.instances.get(path);
    const fields = record?.aspects?.["pf.io"]?.A?.fields || [];
    const order = fields.map(field => record.io?.[field]);
    const rank = one => {
      const at = order.indexOf(one.a?.net);
      return (at < 0 ? order.length : at) * 2 + (idx.instances.get(one.instance)?.attributes?.shield ? 1 : 0);
    };
    return [...idx.conductors.values()].filter(one => idx.instances.get(one.instance)?.parent === path)
      .sort((x, y) => rank(x) - rank(y) || x.instance.localeCompare(y.instance, undefined, {numeric: true}));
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
  // A component's physical view, with its view choices as tabs on it when it
  // has two or more. The reader frames it: the wheel zooms about the
  // pointer, a drag pans, and Fit shows the whole face again. A different
  // face opens whole; the same face redrawn keeps its framing.
  let framing = {key: null, box: null, whole: null};
  function picture(ctx, path, reserve) {
    const zone = $("picture"), idx = ctx.snapshotFor("instances", path);
    const available = path ? PF.views(idx, path).filter(view => !view.missing) : [];
    zone.hidden = !reserve;
    // A type with no physical view keeps the zone's place and draws nothing.
    zone.classList.toggle("empty", !available.length);
    $("picture-fit").hidden = !available.length;
    const tabs = $("picture-tabs"), frame = $("picture-frame");
    tabs.replaceChildren(); frame.replaceChildren();
    if (!reserve || !available.length) { framing = {key: null, box: null, whole: null}; return; }
    const chosen = available.find(view => view.id === viewChoice.get(path)) || available[0];
    if (available.length > 1) for (const view of available) {
      const choice = button(view.label, () => { viewChoice.set(path, view.id); picture(ctx, path, reserve); }, "picture-tab");
      choice.setAttribute("role", "tab");
      choice.setAttribute("aria-selected", String(view === chosen));
      tabs.appendChild(choice);
    }
    const key = `${path}|${chosen.id}`, whole = [0, 0, chosen.width, chosen.height];
    if (framing.key !== key) framing = {key, box: [...whole], whole};
    const canvas = svg("svg", {id: "preview-canvas", role: "img", viewBox: framing.box.join(" "),
      preserveAspectRatio: "xMidYMid meet", "aria-label": `${chosen.label} of ${path}`});
    drawPhysical(ctx, canvas, chosen, path, {onContact: port => ctx.followNet(port.net)});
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
    // the pointer has moved, so a click on a contact stays a click.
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
  // A physical view: its art, its landmarks, and a region per contact. A
  // contact is marked while its potential is highlighted. Where the view is
  // drawn to be read (the sidebar's picture, a face on a cabinet's plate) a
  // contact is also a control, and `onContact` says what clicking it does.
  function drawPhysical(ctx, canvas, chosen, path, {idx = ctx.snapshotFor("instances", path), filterDomains = false, onContact = null} = {}) {
    for (const stroke of chosen.draw)
      canvas.appendChild(svg("path", {d: stroke.d, class: `view-art ${stroke.fill && stroke.fill !== "none" ? "fill-" + stroke.fill : ""}`}));
    const size = Math.min(chosen.width, chosen.height);
    for (const landmark of chosen.landmarks || []) {
      const [x, y] = landmark.at, tick = size * 0.06;
      canvas.appendChild(svg("path", {d: `M ${x - tick} ${y} L ${x + tick} ${y} M ${x} ${y - tick} L ${x} ${y + tick}`, class: "landmark"}));
    }
    for (const region of chosen.regions || []) {
      const port = idx.ports.get(`${path}:${region.contact}`);
      if (filterDomains && port && !ctx.domains.has(port.domain)) continue;
      const traced = ctx.highlight.snapshot === "previous" ? ctx.old : ctx.current;
      const followed = port && traced === idx && ctx.highlight.ports.has(port.id);
      const shape = region.shape === "circle"
        ? svg("circle", {cx: region.cx, cy: region.cy, r: region.r})
        : svg("rect", {x: region.x, y: region.y, width: region.width, height: region.height});
      shape.setAttribute("class", `pin-region ${port?.domain || ""} ${followed ? "highlight" : ""}`);
      shape.dataset.contact = region.contact; shape.dataset.region = region.id;
      if (port) shape.dataset.portId = port.id;
      if (port && onContact && port.net) {
        activate(shape, event => { event?.stopPropagation(); onContact(port); });
        shape.setAttribute("aria-label", `Contact ${region.contact}`);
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

  // Findings that cover this thing, as recorded.
  function findingsTab(ctx, path) {
    const list = PF.findings(ctx.current, path);
    if (!list.length) return {};
    return {label: `Findings (${list.length})`, fill: panel => {
      const items = el("ul", undefined, "record-list finding-list");
      for (const finding of list) {
        const item = el("li", undefined, `finding ${finding.outcome}`);
        item.append(el("span", PFUI.OUTCOMES[finding.outcome] || finding.outcome, "finding-outcome"),
          el("span", finding.message, "finding-message"), el("span", finding.check, "finding-check"));
        items.appendChild(item);
      }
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
    if (spec.pairs && typeof spec.pairs === "object") partRows.push(["pairs",
      Object.entries(spec.pairs).map(([pair, cores]) => `${pair}: ${[cores].flat().join("/")}`).join(", ")]);
    const screens = spec.screens || spec.shields;
    if (screens && typeof screens === "object") partRows.push(["screens", Object.entries(screens).map(([id, one]) =>
      `${id}: ${[one?.layers || []].flat().join(" + ")}${one?.cores ? `, cores ${one.cores.join(", ")}` : ""}${one?.drain ? `, drain ${one.drain}` : ""}`).join("; ")]);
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

  // --- One renderer per row of the brief's table -------------------------------
  function component(ctx, record) {
    const idx = ctx.merged, path = record.path, identityOf = PF.identity(record);
    identity({name: localName(path), type: identityOf.type, parent: record.parent, purpose: identityOf.purpose,
      attributes: attributeValues(record)});
    picture(ctx, path, true);
    const order = idx.design.types?.[record.type]?.pin_order || [];
    const ports = [...(idx.instancePorts.get(path) || [])].sort((a, b) => {
      const x = order.indexOf(a.name), y = order.indexOf(b.name);
      return (x < 0 ? Infinity : x) - (y < 0 ? Infinity : y) || a.name.localeCompare(b.name, undefined, {numeric: true});
    });
    const domains = PF.DOMAINS.filter(domain => ports.some(port => port.domain === domain));
    const byPort = landings(idx);
    // A contact where wires and cores land: each one on it, and its far end.
    const wired = (columns, list) => table(columns, list.map(port => {
      const wires = byPort.get(port.id) || [];
      return {attrs: {portId: port.id}, net: port.net, cells: [port.name, netCell(ctx, port.net),
        wires.map(one => relative(one.conductor.instance, ctx.scope)).join(", "),
        joined(wires.flatMap(one => (one.other?.lands || []).map(id => portLink(ctx, idx, id, port.net))))]};
    }), "connections", ctx);
    const faces = facesOf(idx, record, ports);
    const connections = !ports.length ? {} : faces ? {fill: panel => {
      // A connector is made in two steps, at two faces: what it mates with,
      // and what is landed at its back. Each face is one table, in that order.
      for (const face of faces) {
        const block = el("section", undefined, "face-block");
        block.dataset.face = face.id;
        block.appendChild(el("h3", face.label));
        block.appendChild(face.mating
          ? table(["Contact", "Net", "Mates with"], face.ports.map(port => ({attrs: {portId: port.id}, net: port.net,
            cells: [port.name, netCell(ctx, port.net), joined(matesOf(idx, port).map(id => portLink(ctx, idx, id, port.net)))]})),
          "connections mating", ctx)
          : wired(["Contact", "Net", "Conductor", "To"], face.ports));
        panel.appendChild(block);
      }
    }} : {fill: panel => {
      const domain = domains.includes(domainChoice.get(path)) ? domainChoice.get(path) : domains[0];
      if (domains.length > 1) {
        const switcher = el("div", undefined, "table-tabs");
        for (const one of domains) {
          const tab = button(domainLabel(one), () => { domainChoice.set(path, one); render(ctx); }, "tab");
          tab.dataset.domainTab = one; tab.setAttribute("aria-selected", String(one === domain));
          switcher.appendChild(tab);
        }
        panel.appendChild(switcher);
      }
      panel.appendChild(wired(["Pin", "Net", "Conductor", "To"], ports.filter(port => port.domain === domain)));
    }};
    tabs(`instances:${path}`, [connections, documentation(ctx, record, "The part"), findingsTab(ctx, path)]);
  }

  // What a module holds, counted: its parts, and its wires and cables. A
  // core is counted with its cable, and a tube is neither.
  function contents(idx, path) {
    const inside = idx.design.instances.filter(one => one.path !== path && PF.within(one.path, path));
    const insideCable = one => idx.conductors.has(one.path) && idx.instances.get(one.parent)?.aspects?.part?.kind === "cable";
    const electrical = one => idx.nets.get(idx.conductors.get(one.path)?.a?.net)?.domain === "electrical";
    const runs = inside.filter(one => (one.kind === "module" && one.aspects?.part?.kind === "cable") ||
      (idx.conductors.has(one.path) && !insideCable(one) && electrical(one))).length;
    const parts = inside.filter(one => one.kind === "component" && !idx.conductors.has(one.path)).length;
    return facts(`${parts} ${parts === 1 ? "part" : "parts"}`, runs ? `${runs} ${runs === 1 ? "wire or cable" : "wires and cables"}` : "");
  }

  function module(ctx, record) {
    const idx = ctx.merged, path = record.path, identityOf = PF.identity(record);
    identity({name: localName(path), type: identityOf.type, parent: record.parent, purpose: identityOf.purpose,
      attributes: facts(contents(idx, path), attributeValues(record))});
    picture(ctx, null, false);
    const declared = Object.entries(record.aspects?.["pf.io"] || {}).sort(([, a], [, b]) => (a.at ?? 0) - (b.at ?? 0));
    const fields = declared.flatMap(([name, io]) => io.fields || Object.keys(record.io || {}).filter(field =>
      field === name || field.startsWith(name + ".") || field.startsWith(name + "[")));
    const outside = net => idx.design.ports.filter(port => port.net === net && !PF.within(port.instance, path));
    const connections = fields.length ? {fill: panel => panel.appendChild(table(["Io", "Net", "To"],
      fields.map(field => ({attrs: {io: field}, net: record.io[field], cells: [field, netCell(ctx, record.io[field]),
        joined(outside(record.io[field]).map(port => portLink(ctx, idx, port.id, record.io[field])))]})), "connections", ctx))} : {};
    tabs(`instances:${path}`, [connections, documentation(ctx, record, "The sheet"), findingsTab(ctx, path)]);
  }

  function wire(ctx, record, core) {
    const idx = ctx.merged, path = record.path, conductor = idx.conductors.get(path);
    // A core is named with its cable, the way it is marked on the bench. A
    // core's type is Core; anything else that runs between two ends says
    // what its part is, a wire or a tube.
    const parent = core ? idx.instances.get(record.parent).parent : record.parent;
    identity({name: core ? relative(path, parent || "") : localName(path), type: core ? "Core" : PF.identity(record).type, parent,
      purpose: PF.identity(record).purpose, attributes: attributeValues(record)});
    picture(ctx, null, false);
    const found = routeOf(idx, path);
    const sections = found?.route.segments || [];
    const connections = {fill: panel => {
      panel.appendChild(table(["End", "To", "Net"], ["a", "b"].map(end => {
        const net = conductor?.[end]?.net || null;
        return {attrs: {end}, net, cells: [end, joined((conductor?.[end]?.lands || []).map(id => portLink(ctx, idx, id, net))),
          netCell(ctx, net)]};
      }), "connections", ctx));
      // Every section the wire runs through carries its potential.
      const net = conductor?.a?.net || null;
      if (sections.length) panel.appendChild(table(["Section", "Length"], sections.map(id => {
        const segment = found.harness.segments?.[id] || {};
        const pick = button([id, segment.label].filter(Boolean).join(" · "), event => {
          event.stopPropagation(); ctx.selectSection(found.harness.assembly, id, net);
        }, "link");
        return {attrs: {section: id}, net, cells: [pick, typeof segment.length === "number" ? `${segment.length} mm` : ""]};
      }), "sections", ctx));
    }};
    tabs(`instances:${path}`, [connections, documentation(ctx, record, "The part"), findingsTab(ctx, path)]);
  }

  function cable(ctx, record) {
    const idx = ctx.merged, path = record.path;
    identity({name: localName(path), type: "Cable", parent: record.parent, purpose: PF.identity(record).purpose,
      attributes: attributeValues(record)});
    picture(ctx, null, false);
    const cores = coresOf(idx, path);
    const connections = cores.length ? {fill: panel => panel.appendChild(table(["Core", "Colour", "End a", "End b"],
      cores.map(one => {
        const attrs = idx.instances.get(one.instance)?.attributes || {}, net = one.a?.net || null;
        return {attrs: {core: one.instance}, net, cells: [link(ctx, one.instance, localName(one.instance), net),
          attrs.colour ? PF.wireColour(attrs.colour).label : "",
          joined((one.a?.lands || []).map(id => portLink(ctx, idx, id, net))),
          joined((one.b?.lands || []).map(id => portLink(ctx, idx, id, net)))]};
      }), "connections", ctx))} : {};
    tabs(`instances:${path}`, [connections, documentation(ctx, record, "The part"), findingsTab(ctx, path)]);
  }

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
    tabs(`section:${harness}:${id}`, [carries, {}, {}]);
  }
  // What one would see cutting the harness here: the build's ordered
  // members, a cable with its cores under it, then the single wires.
  function carriesTable(ctx, panel, members) {
    const idx = ctx.merged;
    const cables = members.filter(one => one.kind === "cable"), wires = members.filter(one => one.kind === "wire");
    const conductors = cables.reduce((sum, one) => sum + (one.cores || []).length, 0) + wires.length;
    panel.appendChild(el("div", `${cables.length} ${cables.length === 1 ? "cable" : "cables"} · ` +
      `${wires.length} single ${wires.length === 1 ? "wire" : "wires"} · ${conductors} conductors`, "carries-count"));
    // A wire or a core is on one potential, and its row highlights it; a
    // cable's own row is on several and highlights nothing.
    const row = (path, indent) => {
      const record = idx.instances.get(path) || {}, attrs = record.attributes || {};
      const one = idx.conductors.get(path), net = one?.a?.net || null;
      const [from, to] = ["a", "b"].map(end => joined((one?.[end]?.lands || []).map(id => portLink(ctx, idx, id, net))));
      return {attrs: {member: path}, net, className: `member-row ${indent ? "core" : ""}`,
        cells: [link(ctx, path, indent ? localName(path) : relative(path, ctx.selected.scope), net), PF.identity(record).type,
          attrs.colour ? PF.wireColour(attrs.colour).label : "", quantity(attrs.gauge), from, to]};
    };
    const rows = [];
    for (const one of cables) { rows.push(row(one.path, false)); for (const core of one.cores || []) rows.push(row(core, true)); }
    for (const one of wires) rows.push(row(one.path, false));
    panel.appendChild(table(["Designator", "Type", "Colour", "Gauge", "From", "To"], rows, "carries", ctx));
  }

  function mounting(ctx) {
    const {what, record} = ctx.selected;
    identity({name: what, type: PFPanel.partName(record.part), parent: ctx.selected.scope});
    picture(ctx, null, false);
    const part = record.part || {};
    const rows = Object.entries(part).filter(([key]) => !["datasheet", "doc", "kind"].includes(key))
      .map(([key, value]) => [key === "mpn" ? "Part number" : key, quantity(value) || String(value)]);
    tabs(`mounting:${ctx.selected.id}`, [{}, {fill: panel => {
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
    const selected = ctx.selected;
    $("inspector").dataset.selection = selected.kind === "instances"
      ? kindOf(ctx.merged, selected.id) || "none" : selected.kind;
    if (selected.kind === "section") return section(ctx);
    if (selected.kind === "mounting") return mounting(ctx);
    // Nothing selected is the opened module, shown exactly as selecting it
    // from its parent shows it: a module looks the same from both sides.
    const record = ctx.merged.instances.get(selected.kind === "instances" ? selected.id : ctx.scope);
    if (!record) return;
    const kind = kindOf(ctx.merged, record.path);
    if (kind === "wire" || kind === "core") return wire(ctx, record, kind === "core");
    if (kind === "cable") return cable(ctx, record);
    if (kind === "module") return module(ctx, record);
    return component(ctx, record);
  }
  // Highlighting changes nothing in the sidebar but which rows are marked
  // and which contacts on the picture are.
  function refreshHighlight(ctx) {
    for (const row of document.querySelectorAll("#tab-panel tr[data-net]"))
      row.classList.toggle("highlight", ctx.highlight.nets.has(row.dataset.net));
    const traced = ctx.highlight.snapshot === "previous" ? ctx.old : ctx.current;
    for (const region of document.querySelectorAll("#picture .pin-region[data-port-id]"))
      region.classList.toggle("highlight", ctx.highlight.ports.has(region.dataset.portId) && !!traced);
  }
  return {render, drawPhysical, refreshHighlight, kindOf, coresOf};
})();
if (typeof module !== "undefined") module.exports = PFInspector;
