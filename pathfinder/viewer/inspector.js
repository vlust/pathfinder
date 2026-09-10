/* The inspector: a physical view of the selection, its details, and the checks
 * that landed on it.
 *
 * Everything here reads the selection and never sets it directly; selecting is
 * the shell's job, so a click in the preview, on the sheet, or in a table all
 * arrive the same way. What the panel shows changes with the selection, not
 * with which drawing the reader happens to be looking at.
 */
const PFInspector = (() => {
  const {el, button, svg, activate, localName, quantity, domainLabel, round, OUTCOMES, STATES} = PFUI;
  // Which face of a component the reader last chose, kept per component so
  // switching between two connectors does not reset either one's view.
  const viewChoice = new Map();

  function refs(ctx, container, title, kind, ids) {
    if (!ids.length) return;
    container.appendChild(el("h3",title)); const list = el("ul",undefined,"record-list");
    for (const id of ids) {
      const item=el("li");
      item.append(ctx.link(kind,id,kind === "nets" ? ctx.netLabel(id) : id),ctx.badge(kind,id));
      list.appendChild(item);
    }
    container.appendChild(list);
  }
  function pinTable(ctx, panel, title, ports) {
    if (!ports.length) return;
    const table = el("table", undefined, "pin-table");
    table.appendChild(el("caption", title));
    const head = el("thead"), headings = el("tr");
    for (const name of ["Pin", "Net"]) {
      const cell = el("th", name); cell.scope = "col"; headings.appendChild(cell);
    }
    head.appendChild(headings); table.appendChild(head);
    let body, component;
    const selected = ctx.selected;
    for (const port of [...ports].sort((a,b)=>a.instance.localeCompare(b.instance,undefined,{numeric:true}) || a.name.localeCompare(b.name,undefined,{numeric:true}))) {
      if (port.instance !== component) {
        component = port.instance;
        body = el("tbody"); table.appendChild(body);
        if (selected.kind !== "instances" || selected.id !== component) {
          const group = el("tr", undefined, "pin-group"), heading = el("th");
          heading.colSpan = 2; heading.scope = "rowgroup";
          const label = selected.kind === "instances" && PF.within(component, selected.id)
            ? component.slice(selected.id.length + 1) : component;
          heading.appendChild(ctx.link("instances", component, label)); group.appendChild(heading); body.appendChild(group);
        }
      }
      const row = el("tr", undefined, "net-row");
      row.dataset.portId = port.id; row.dataset.netId = port.net;
      const pin = el("td"), net = el("td");
      const follow = button(port.name, () => ctx.followNet(port.net), "net-select");
      follow.setAttribute("aria-label", `Highlight ${ctx.netLabel(port.net)} from pin ${port.name}`);
      follow.setAttribute("aria-pressed", String(ctx.highlight.nets.has(port.net)));
      pin.appendChild(follow);
      const link = ctx.link("nets", port.net, ctx.netLabel(port.net));
      link.classList.add("net-link"); link.title = `Open net details: ${ctx.netLabel(port.net)}`;
      net.appendChild(link); row.append(pin, net);
      row.classList.toggle("highlight", ctx.highlight.nets.has(port.net));
      row.addEventListener("click", event => {
        if (!event.target.closest("button,a")) ctx.followNet(port.net);
      });
      body.appendChild(row);
    }
    panel.appendChild(table);
  }
  // A boundary access is where a module is reached from outside. It is not a
  // component: the contacts belong to hardware that already exists, and this
  // table links back to that hardware rather than restating it.
  function renderBoundaryDetail(ctx, panel) {
    const merged = ctx.merged, access = merged.boundaries.get(ctx.selected.id);
    panel.replaceChildren();
    PFUI.$("detail-title").textContent = access ? PF.boundaryName(access) : ctx.selected.id;
    if (!access) return;
    const owner = merged.instances.get(access.scope);
    panel.appendChild(el("p", `${PF.accessKind(access.kind)} · ${access.io}`, "detail-identity"));
    // The way in and what is behind it are two separate fields, so they are
    // shown as two: an entry backed by terminals is still an entry, and saying
    // so takes a row each rather than a sentence explaining the difference.
    // Whether the two housings mate is a check the review engine answers, and
    // its finding is below; nothing here asserts it either way.
    factsTable(panel, "Declared", [
      ["Reached as", PF.accessKind(access.kind)],
      ["Terminates on", access.endpoint ? PF.accessKind(access.termination) : "not declared"],
      ["Endpoint", access.endpoint
        ? `${localName(access.endpoint.instance)}.${access.endpoint.name}` : "not declared"],
    ]);
    landings(ctx, panel, access);
    panel.appendChild(el("h3", "Boundary of"));
    const of = el("ul", undefined, "record-list"), item = el("li");
    item.append(ctx.link("instances", access.scope, localName(access.scope)), ctx.badge("instances", access.scope));
    of.appendChild(item); panel.appendChild(of);
    if (owner?.kind === "module") panel.appendChild(button(`Open ${localName(access.scope)}`, () => ctx.enter(access.scope)));
    // A group can span components — a terminal strip is a row of blocks — so
    // its owners are named individually rather than as one invented object.
    if (access.owners.length) {
      panel.appendChild(el("h3", access.owners.length > 1
        ? `Contacts owned by ${access.owners.length} components` : "Contact hardware"));
      const owners = el("ul", undefined, "record-list");
      for (const path of access.owners) {
        const row = el("li");
        row.append(ctx.link("instances", path, path.startsWith(access.scope + "/")
          ? path.slice(access.scope.length + 1) : path), ctx.badge("instances", path));
        owners.appendChild(row);
      }
      panel.appendChild(owners);
    }
    contactTable(ctx, panel, access);
  }
  // What lands on this access, from the drawing one level up. Both sides
  // declared the same nets; neither declared that the housings fit together,
  // so this says what reaches here and stops there.
  function landings(ctx, panel, access) {
    const parent = ctx.merged.instances.get(access.scope)?.parent;
    const facing = ctx.plan(parent)?.facing.get(access.id) || [];
    if (!facing.length) return;
    panel.appendChild(el("h3", "Reached by"));
    const list = el("ul", undefined, "record-list");
    for (const {carrier, end, own, at} of facing) {
      const item = el("li");
      const other = own ? ctx.merged.boundaries.get(at) : null;
      item.appendChild(ctx.link("instances", carrier, localName(carrier)));
      item.appendChild(el("span", own
        ? `this is its own ${PF.accessKind(end.access.kind).toLowerCase()} end`
        : end.access
          ? `through its ${PF.boundaryName(end.access)} ${PF.accessKind(end.access.kind).toLowerCase()}`
          : "through an end no declaration describes", "conductor-meta"));
      if (other) {
        const link = button(`Open ${PF.boundaryName(other)} on ${localName(other.scope)}`,
          () => ctx.selectBoundary(other.id));
        item.appendChild(link);
      } else if (end.access && !own) {
        item.appendChild(button(`Open ${PF.boundaryName(end.access)}`, () => ctx.selectBoundary(end.access.id)));
      }
      list.appendChild(item);
    }
    panel.appendChild(list);
  }
  // Every contact of the group, whether this access exposes it or not. Hiding
  // the spares would describe an eight-way strip as a four-way one.
  function contactTable(ctx, panel, access) {
    const exposed = PF.exposedContacts(access).length;
    const table = el("table", undefined, "pin-table contact-table");
    table.appendChild(el("caption", `Contacts (${exposed} of ${access.contacts.length} carry ${access.io})`));
    const head = el("thead"), headings = el("tr");
    for (const name of ["Contact", "Carries", "Net"]) {
      const cell = el("th", name); cell.scope = "col"; headings.appendChild(cell);
    }
    head.appendChild(headings); table.appendChild(head);
    const body = el("tbody");
    for (const contact of access.contacts) {
      const row = el("tr", undefined, "net-row");
      if (contact.net) row.dataset.netId = contact.net;
      if (contact.port) row.dataset.portId = contact.port;
      row.dataset.boundaryContact = contact.label;
      const designation = el("td"), carries = el("td"), net = el("td");
      // Following a contact follows its potential and leaves this table open,
      // exactly as a pin table does: the row is a way in, not a new subject.
      if (contact.net) {
        const follow = button(contact.label, () => ctx.followNet(contact.net), "net-select");
        follow.setAttribute("aria-label", `Highlight ${ctx.netLabel(contact.net)} from contact ${contact.label}`);
        follow.setAttribute("aria-pressed", String(ctx.highlight.nets.has(contact.net)));
        designation.appendChild(follow);
      } else designation.appendChild(el("span", contact.label));
      // Three different silences: this access does not use the contact, the
      // contact reaches nothing, or no hardware was recorded at all.
      carries.appendChild(el("span", contact.field !== undefined && contact.field !== null
        ? (contact.field || access.io)
        : contact.wired ? "not on this interface" : "spare", contact.field ? "" : "hint"));
      if (contact.net) {
        const link = ctx.link("nets", contact.net, ctx.netLabel(contact.net));
        link.classList.add("net-link"); net.appendChild(link);
      } else net.appendChild(el("span", "no net", "hint"));
      row.append(designation, carries, net);
      row.classList.toggle("highlight", !!contact.net && ctx.highlight.nets.has(contact.net));
      if (contact.net) row.addEventListener("click", event => {
        if (!event.target.closest("button,a")) ctx.followNet(contact.net);
      });
      body.appendChild(row);
    }
    table.appendChild(body); panel.appendChild(table);
  }
  function factsTable(panel, title, entries) {
    if (!entries.length) return;
    const table = el("table",undefined,"pin-table attribute-table");
    table.appendChild(el("caption",title));
    const body = el("tbody");
    for (const [name,value] of entries) {
      const row=el("tr"), heading=el("th",name); heading.scope="row";
      row.append(heading,el("td",quantity(value) || (typeof value === "string" ? value : JSON.stringify(value))));
      body.appendChild(row);
    }
    table.appendChild(body);panel.appendChild(table);
  }
  function componentFacts(panel, record) {
    const datasheet = record.properties?.datasheet || record.part?.datasheet;
    if (typeof datasheet === "string") {
      try {
        const url = new URL(datasheet);
        if (["http:","https:"].includes(url.protocol)) {
          const anchor=el("a","Datasheet","datasheet-link"); anchor.href=url.href;
          anchor.target="_blank";anchor.rel="noopener noreferrer";panel.appendChild(anchor);
        }
      } catch { /* Saved legacy metadata may not be a URL. */ }
    }
    factsTable(panel,"Part",["manufacturer","mpn","supplier","spn"].filter(key=>record.part?.[key])
      .map(key=>[key === "mpn" ? "Part number" : key,record.part[key]]));
    factsTable(panel,"Attributes",Object.entries(record.properties?.attributes || {}));
    const spec=record.part?.spec;
    // Where a core's colour came from. A product states its own construction;
    // a generic cable borrows an order from a named scheme, and has to say so.
    if (spec?.colour_scheme) factsTable(panel,"Core colours",[["Scheme",spec.colour_scheme]]);
    if (spec?.pairs) factsTable(panel,"Twisted pairs",Object.entries(spec.pairs).map(([pair,cores])=>[pair,Array.isArray(cores) ? cores.join(" / ") : cores]));
    if (spec?.shields) factsTable(panel,"Shields",Object.entries(spec.shields).map(([screen,value])=>[
      screen,Array.isArray(value?.layers) && Array.isArray(value?.cores)
        ? `${value.layers.join(" + ")} · cores ${value.cores.join(", ")}${value.drain ? ` · drain ${value.drain}` : ""}` : value]));
  }
  // A conductor row: what the graph knows about one physical length of wire.
  function conductorRow(ctx, row) {
    const item = el("li");
    item.appendChild(el("span", row.name, "conductor-name"));
    const facts = [row.attrs.core ? `Core ${row.attrs.core}` : null, row.attrs.pair ? `Pair ${row.attrs.pair}` : null,
      row.attrs.shield ? `Shield ${row.attrs.shield}` : null, row.attrs.layers?.join(" + "), row.attrs.colour,
      quantity(row.attrs.gauge), quantity(row.attrs.length), row.kind].filter(Boolean);
    if (facts.length) item.appendChild(el("span", facts.join(" · "), "conductor-meta"));
    const nets = el("span", undefined, "conductor-nets");
    for (const net of row.nets) nets.append(ctx.link("nets", net, ctx.netLabel(net)), ctx.badge("nets", net));
    item.appendChild(nets);
    if (row.segment) item.appendChild(ctx.badge("segments", row.segment));
    return item;
  }
  function renderConnectionDetail(ctx, panel) {
    const merged = ctx.merged, edge = ctx.selected.edge;
    const carrier = edge.carrier ? merged.instances.get(edge.carrier) : null;
    const unit = edge.domain === "fluidic" ? "line" : "conductor";
    const plural = count => `${count} ${count === 1 ? unit : unit + "s"}`;
    panel.replaceChildren();
    PFUI.$("detail-title").textContent = edge.label;
    const state = [...edge.segments.map(id=>ctx.mark("segments",id)), ...edge.nets.map(id=>ctx.mark("nets",id))].find(Boolean) || "";
    panel.appendChild(el("span", state ? `${STATES[state]} ${state}` : "", `diff-mark ${state}`));
    panel.appendChild(el("p", `${carrier ? PF.identity(carrier).type : edge.bundle ? "Bundle" : "Connection"} · ${domainLabel(edge.domain)} · ${plural(edge.conductors)}`, "detail-identity"));
    if(ctx.domains.has('electrical')) panel.appendChild(el('p',PF.edgeColour(merged,edge).label,'hint'));
    if (carrier?.doc) for (const paragraph of PF.paragraphs(carrier.doc)) panel.appendChild(el("p", paragraph, "doc-text"));
    if (carrier) componentFacts(panel,carrier);
    for (const [label, socketId] of [["From", edge.a], ["To", edge.b]]) {
      const socket = ctx.projection()?.sockets.get(socketId);
      if (!socket) continue;
      const row = el("p", undefined, "hint"), boundary = socket.box.startsWith("@boundary");
      const box = boundary ? ctx.scope : socket.box;
      row.append(document.createTextNode(`${label}: `));
      if (merged.instances.has(box)) row.appendChild(ctx.link("instances", box, localName(box) + (boundary ? " (this drawing)" : "")));
      else row.append(document.createTextNode(localName(socket.box)));
      row.append(document.createTextNode(` · ${socket.label || socket.name}`));
      panel.appendChild(row);
    }
    if (edge.bundle) panel.appendChild(el("p", `Interface ${edge.bundle}. The ${unit}s below stay bundled on this sheet because the connection reaches a product drawn elsewhere.`, "hint"));
    if (carrier) {
      panel.appendChild(ctx.link("instances", carrier.path, `Carried by ${localName(carrier.path)}`));
      if (carrier.kind === "module") panel.appendChild(button("Open connection drawing", ()=>ctx.enter(carrier.path)));
      routeOf(ctx, panel, carrier.path);
    }
    const rows = PF.conductors(merged, edge);
    panel.appendChild(el("h3", `${unit[0].toUpperCase()}${unit.slice(1)}s (${rows.length})`));
    const list = el("ul", undefined, "record-list");
    for (const row of rows) list.appendChild(conductorRow(ctx, row));
    panel.appendChild(list);
    const nets = new Set(edge.nets);
    pinTable(ctx, panel, "Pin-to-net connections", merged.design.ports.filter(port=>nets.has(port.net)));
  }
  // Where one piece of hardware runs, when an assembly around it has a layout.
  // A cut and a route are different quantities and are named as two, because
  // neither is derived from the other and the difference is nobody's allowance
  // until somebody authors one.
  function routeOf(ctx, panel, path) {
    const owner = ctx.assemblyWithLayout(path);
    if (!owner) return;
    const loom = PF.loom(ctx.merged, owner);
    const sections = loom.carried.get(path);
    if (!sections?.length) return;
    panel.appendChild(el("h3", "Route"));
    const carried = loom.sections.filter(section => sections.includes(section.id));
    const measured = carried.every(section => section.length);
    const list = el("ul", undefined, "record-list");
    for (const section of carried) {
      const item = el("li");
      item.appendChild(button(section.id, () => ctx.selectAspect({kind:"section", id:section.id, section})));
      item.appendChild(el("span", [section.label, section.length ? quantity(section.length) : "length not authored"]
        .filter(Boolean).join(" · "), "conductor-meta"));
      list.appendChild(item);
    }
    panel.appendChild(list);
    const cut = ctx.merged.instances.get(path)?.properties;
    const authored = cut?.attributes?.length || cut?.length;
    const total = measured ? carried.reduce((sum, section) => sum + section.length.value, 0) : null;
    panel.appendChild(el("p", [
      total !== null ? `Routed ${total} ${loom.units}` : "Routed length unknown: a section states no dimension",
      authored ? `cut ${quantity(authored)}` : "no cut length authored",
    ].join(" · "), "hint"));
  }
  // A run of harness is neither a wire nor a net: it is the bundle a set of
  // conductors travels inside, and it says which cables are in it.
  function renderSectionDetail(ctx, panel) {
    const loom = PF.loom(ctx.merged, ctx.scope);
    const section = loom?.sections.find(item => item.id === ctx.selected.id);
    panel.replaceChildren();
    PFUI.$("detail-title").textContent = section ? `Route ${section.id}` : ctx.selected.id;
    if (!section) return;
    panel.appendChild(el("p", section.label || "Route section", "detail-identity"));
    panel.appendChild(el("p", `${localName(section.from?.id || section.a)} to ${localName(section.to?.id || section.b)}`, "hint"));
    panel.appendChild(el("p", section.length
      ? `${quantity(section.length)} of harness. This is the run itself, not the cut length of anything inside it.`
      : "No route dimension is authored for this section, so nothing here can total a route.", "hint"));
    panel.appendChild(el("h3", `Cables and wires (${(section.carries || []).length})`));
    const carried = el("ul", undefined, "record-list");
    for (const path of section.carries || []) {
      const item = el("li");
      item.append(ctx.link("instances", path, localName(path)), ctx.badge("instances", path));
      carried.appendChild(item);
    }
    panel.appendChild(carried);
    panel.appendChild(el("h3", `Conductors (${section.conductors.length})`));
    const list = el("ul", undefined, "record-list");
    for (const {owner, segment} of section.conductors) {
      const colour = PF.wireColour(segment.attrs?.colour);
      const row = {name: `${localName(owner)} · ${segment.attrs?.core || segment.kind}`,
        segment: segment.id, kind: segment.kind, attrs: segment.attrs || {}, nets: [segment.a, segment.b]};
      const item = conductorRow(ctx, row);
      item.prepend(swatch(colour));
      item.appendChild(button("Follow", () => ctx.select("segments", segment.id)));
      list.appendChild(item);
    }
    panel.appendChild(list);
  }
  function swatch(colour) {
    const mark = svg("svg", {width: 22, height: 10, class: "wire-swatch", "aria-hidden": "true"});
    if (!colour.colours.length) mark.appendChild(svg("rect", {x:0,y:3,width:22,height:4,fill:"var(--wire-unknown)"}));
    colour.colours.forEach((stroke,i) => mark.appendChild(
      svg("rect", {x:0,y:3+i*(4/colour.colours.length),width:22,height:4/colour.colours.length,fill:stroke})));
    return mark;
  }
  // A breakout is where the bundle divides. Saying so is the point: nothing is
  // joined here, and a conductor that actually divides is a splice.
  function renderBranchDetail(ctx, panel) {
    const loom = PF.loom(ctx.merged, ctx.scope);
    const point = loom?.points.find(item => item.id === ctx.selected.id);
    panel.replaceChildren();
    PFUI.$("detail-title").textContent = point ? (point.label || point.id) : ctx.selected.id;
    if (!point) return;
    panel.appendChild(el("p", "Breakout", "detail-identity"));
    panel.appendChild(el("p", "The bundle divides here and the conductors do not. Every conductor that leaves this point is the one that arrived; a conductor that divides is a splice, which is a component with ports of its own.", "hint"));
    const sections = loom.sections.filter(section => section.a === point.id || section.b === point.id);
    panel.appendChild(el("h3", `Runs meeting here (${sections.length})`));
    const list = el("ul", undefined, "record-list");
    for (const section of sections) {
      const item = el("li");
      item.appendChild(button(section.id, () => ctx.selectAspect({kind:"section", id:section.id, section})));
      item.appendChild(el("span", [section.label, section.length ? quantity(section.length) : "length not authored",
        `${(section.carries || []).length} cables`].filter(Boolean).join(" · "), "conductor-meta"));
      list.appendChild(item);
    }
    panel.appendChild(list);
  }
  // A physical view is the same hardware as the schematic, drawn from another
  // side. Clicking a contact here does exactly what clicking its schematic pin
  // does, because both name one port; nothing about identity lives in the art.
  function renderPreview(ctx) {
    if (ctx.selected.kind === "bom") { PFUI.$("preview").hidden = true; return; }
    const panel = PFUI.$("preview"), path = ctx.selectionPath();
    const idx = path ? ctx.snapshotFor("instances", path) : null;
    const available = path ? PF.views(idx, path) : [];
    panel.hidden = !available.length;
    if (!available.length) return;
    const chosen = available.find(view => view.id === viewChoice.get(path)) || available[0];
    const choices = PFUI.$("preview-choices"); choices.replaceChildren();
    for (const view of available) {
      const name = view.missing ? view.id : view.label;
      const choice = button(name, () => { viewChoice.set(path, view.id); renderPreview(ctx); }, "view-choice");
      choice.setAttribute("aria-pressed", String(view === chosen));
      choice.title = view.missing ? `${view.id} is not in this graph` : `${view.label} · ${view.id}`;
      choices.appendChild(choice);
    }
    // Selecting a contact redraws the face it was selected on, which throws
    // away the shape the reader was standing on. Whoever arrived by keyboard
    // gets put back on the same contact rather than at the top of the page.
    const canvas = PFUI.$("preview-canvas");
    const held = canvas.contains(document.activeElement) ? document.activeElement.dataset.region : null;
    canvas.replaceChildren();
    const note = PFUI.$("preview-note");
    PFUI.$("preview-frame").replaceChildren(canvas);
    if (chosen.missing) {
      const message = el("p", `${chosen.id} is not in this graph, so this view cannot be drawn.`);
      message.id = "preview-empty"; PFUI.$("preview-frame").replaceChildren(message);
      note.textContent = ""; return;
    }
    canvas.setAttribute("viewBox", `0 0 ${chosen.width} ${chosen.height}`);
    canvas.setAttribute("preserveAspectRatio", "xMidYMid meet");
    canvas.setAttribute("aria-label", `${chosen.label} of ${path}`);
    drawPhysical(ctx, canvas, chosen, path);
    if (held) canvas.querySelector(`.pin-region[data-region="${CSS.escape(held)}"]`)?.focus();
    // Dimensions describe this component face, never its placement on a sheet.
    const exposed = new Set((chosen.regions || []).map(region => region.contact));
    const total = (idx.instancePorts?.get(path) || []).length;
    note.replaceChildren(document.createTextNode([
      `${round(chosen.width)} × ${round(chosen.height)} ${chosen.units}`,
      total ? `${exposed.size} of ${total} contacts shown` : null,
      (chosen.landmarks || []).length ? `landmarks: ${chosen.landmarks.map(l => l.label).join(", ")}` : null,
      chosen.source].filter(Boolean).join(" · ")));
  }
  // Shared by the inspector and authored placement sheets. A region always
  // resolves its recorded contact; rotating or scaling art changes no port ID.
  function drawPhysical(ctx, canvas, chosen, path, {idx = ctx.snapshotFor("instances", path), filterDomains = false} = {}) {
    for (const stroke of chosen.draw)
      canvas.appendChild(svg("path", {d: stroke.d, class: `view-art ${stroke.fill && stroke.fill !== "none" ? "fill-" + stroke.fill : ""}`}));
    // A landmark is marked on the drawing and named beneath it. Naming it in
    // the art would put the caption of a 10 mm part in 10 mm letters.
    const size = Math.min(chosen.width, chosen.height);
    for (const landmark of chosen.landmarks || []) {
      const [x, y] = landmark.at, tick = size * 0.06;
      const mark = svg("path", {d: `M ${x - tick} ${y} L ${x + tick} ${y} M ${x} ${y - tick} L ${x} ${y + tick}`, class: "landmark"});
      mark.appendChild(svg("title", {}, landmark.label));
      canvas.appendChild(mark);
    }
    for (const region of chosen.regions || []) {
      const port = idx.ports.get(`${path}:${region.contact}`);
      if (filterDomains && port && !ctx.domains.has(port.domain)) continue;
      const traced = ctx.highlight.snapshot === "previous" ? ctx.old : ctx.current;
      const followed = port && traced === idx && ctx.highlight.ports.has(port.id);
      const picked = ctx.selected.kind === "ports" && ctx.selected.id === port?.id;
      const shape = region.shape === "circle"
        ? svg("circle", {cx: region.cx, cy: region.cy, r: region.r})
        : svg("rect", {x: region.x, y: region.y, width: region.width, height: region.height});
      shape.setAttribute("class", `pin-region ${followed ? "highlight" : ""} ${picked ? "selected" : ""}`);
      shape.dataset.contact = region.contact; shape.dataset.region = region.id;
      if (port) shape.dataset.portId = port.id;
      const named = region.label || region.id;
      shape.appendChild(svg("title", {}, port
        ? `${named} · ${region.contact} · ${ctx.netLabel(port.net)}`
        : `${named} · ${region.contact} is not a contact of this component`));
      if (port) { activate(shape, () => ctx.select("ports", port.id)); shape.setAttribute("aria-label", `Contact ${region.contact}`); }
      canvas.appendChild(shape);
      const at = region.shape === "circle" ? [region.cx, region.cy] : [region.x + region.width / 2, region.y + region.height / 2];
      const room = region.shape === "circle" ? region.r : Math.min(region.width, region.height) / 2;
      canvas.appendChild(svg("text", {x: at[0], y: at[1], class: "region-label", "font-size": room * 0.9},
        region.label || region.id));
    }
  }
  // Findings are the checks' own words, not a badge on the drawing. Each one
  // names the hardware it is about, so the reader can go straight there.
  function renderFindings(ctx, panel, path) {
    const list = PF.findings(ctx.merged, path);
    if (!list.length) return;
    const tally = PF.verdict(list);
    const heading = {fail:"Checks: something is wrong",
      insufficient:"Checks: not validated — specifications are missing",
      pass:"Checks: everything applicable passed"}[tally.state];
    panel.appendChild(el("h3", heading));
    panel.appendChild(el("p", [`${tally.pass} passed`, `${tally.fail} failed`,
      `${tally.insufficient} insufficient`, `${tally["not-applicable"]} not applicable`].join(" · "), "hint"));
    const items = el("ul", undefined, "record-list finding-list");
    const rank = {fail:0, insufficient:1, pass:2, "not-applicable":3};
    for (const finding of [...list].sort((a,b)=>rank[a.outcome]-rank[b.outcome] || a.id.localeCompare(b.id))) {
      const item = el("li", undefined, `finding ${finding.outcome}`);
      item.append(el("span", OUTCOMES[finding.outcome] || finding.outcome, "finding-outcome"),
        el("span", finding.message, "finding-message"));
      const where = el("p", undefined, "finding-where");
      for (const id of finding.at) {
        const kind = ctx.merged.instances.has(id) ? "instances" : ctx.merged.ports.has(id)
          ? "ports" : ctx.merged.segments.has(id) ? "segments" : null;
        if (!kind) continue;
        where.appendChild(ctx.link(kind, id, localName(id)));
      }
      if (where.childElementCount) item.appendChild(where);
      items.appendChild(item);
    }
    panel.appendChild(items);
  }
  function render(ctx) {
    if (ctx.selected.kind === "bom") return PFBom.inspect(ctx);
    renderPreview(ctx);
    const panel = PFUI.$("detail"), merged = ctx.merged, selected = ctx.selected;
    if (selected.kind === "connection" && selected.edge) return renderConnectionDetail(ctx, panel);
    if (selected.kind === "boundary") return renderBoundaryDetail(ctx, panel);
    if (selected.kind === "section") return renderSectionDetail(ctx, panel);
    if (selected.kind === "branch") return renderBranchDetail(ctx, panel);
    const {kind,id} = selected, record = merged[kind]?.get(id);
    PFUI.$("detail-title").textContent = id; panel.replaceChildren();
    panel.appendChild(ctx.badge(kind,id));
    if (!record) return;
    if (kind === "instances") {
      const identity = PF.identity(record), domains = PF.instanceDomains(merged,id);
      panel.appendChild(el("p",identity.type,"detail-identity"));
      if (identity.purpose) panel.appendChild(el("p",identity.purpose,"detail-purpose"));
      componentFacts(panel,record);
      if (selected.boundary) panel.appendChild(el("p","These are this module’s exposed connections to its parent drawing, not an additional component.","hint"));
      const chosen = PF.symbolFor(merged,record,PF.lensForDomains(ctx.domains)), placed = ctx.drawnAs(id);
      if (placed?.grouped) {
        panel.appendChild(el("p", "Independent domain drawings of one physical component.", "hint"));
        for (const part of placed.parts) panel.appendChild(el("p",
          `${domainLabel(part.domain)}: ${part.symbol?.drawn ? part.symbol.name : "labelled box"}` +
          (part.symbol?.missing ? ` (${part.symbol.name} is missing)` : part.symbol?.unplaced?.length ? ` (unbound contacts: ${part.symbol.unplaced.join(", ")})` : ""), "hint"));
      } else if (chosen) panel.appendChild(el("p", !chosen.def
        ? `Symbol ${chosen.name} is not in this graph; drawn as a labelled box.`
        : placed && !placed.drawn
          ? `Drawn as a labelled box: ${placed.unplaced.length} of this object’s connections have no anchor on ${chosen.name} (${placed.unplaced.join(", ")}).`
          : `Drawn as ${chosen.name}${chosen.view === "default" ? "" : ` in the ${chosen.view} view`}.`, "hint"));
      if (record.doc) {
        panel.appendChild(el("h3","Documentation"));
        for (const paragraph of PF.paragraphs(record.doc)) panel.appendChild(el("p",paragraph,"doc-text"));
      }
      panel.appendChild(el("p",domains.length ? `Connections: ${domains.map(domainLabel).join(" · ")}` : "No connection ports", "hint"));
      if (record.layout) layoutSummary(ctx, panel, record);
      else routeOf(ctx, panel, id);
      renderFindings(ctx, panel, id);
      panel.appendChild(button(record.kind === "module" ? "Open module" : "Open component",()=>ctx.enter(id)));
      // Electrical and fluidic contacts are separate hardware on one object; a
      // single mixed list forces the reader to sort them by name. Each domain
      // gets its own heading, and an object in one domain sees only that one.
      const exposed = selected.boundary ? new Set(Object.values(record.io || {}).flatMap(binding=>PF.bindingNets(merged,binding))) : null;
      const ports = merged.design.ports.filter(port=>PF.within(port.instance,id) && (!exposed || exposed.has(port.net)));
      for (const domain of ["electrical","fluidic"]) {
        const inDomain = ports.filter(port=>port.domain === domain);
        pinTable(ctx, panel,`${domainLabel(domain)} pins (${inDomain.length})`,inDomain);
      }
    } else if (kind === "ports") {
      panel.appendChild(ctx.link("instances",record.instance));
      pinTable(ctx, panel,"Pin-to-net connection",[record]);
    } else if (kind === "nets") {
      const idx = ctx.snapshotFor(kind,id), node = idx.netNode.get(id);
      if (node) {
        refs(ctx, panel,"Node","nodes",[node.id]);
        pinTable(ctx, panel,`Connected pins (${node.ports.length})`,node.ports.map(id=>idx.ports.get(id)).filter(Boolean));
      }
    } else if (kind === "nodes") {
      refs(ctx, panel,"Member nets","nets",record.nets);
      pinTable(ctx, panel,"Pin-to-net connections",record.ports.map(id=>ctx.snapshotFor(kind,record.id).ports.get(id)).filter(Boolean));
    } else if (kind === "segments") {
      refs(ctx, panel,"Endpoints","nets",[record.a,record.b]); refs(ctx, panel,"Owner","instances",[record.owner]);
      factsTable(panel,"Conductor",Object.entries(record.attrs || {}));
      routeOf(ctx, panel, record.owner);
    }
    const technical = el("details",undefined,"technical-record");
    technical.append(el("summary","Technical details"),el("pre",JSON.stringify(record,null,2))); panel.appendChild(technical);
    if (ctx.mark(kind,id) === "changed") {
      const fields = PF.changedKeys(ctx.old[kind].get(id),record);
      const geometryChanged = kind === "instances" && Object.values(record.symbol || {}).some(ref=>
        PF.stable(ctx.old.symbols.get(ref.name)) !== PF.stable(ctx.current.symbols.get(ref.name)));
      if (geometryChanged) panel.appendChild(el("p","Symbol geometry changed." + (!fields.length ? " Ports, nets, and connections are unchanged." : ""),"hint"));
      if (!geometryChanged && fields.length && fields.every(field=>field === "doc"))
        panel.appendChild(el("p","Only the documentation changed. Ports, nets, and connections are unchanged.","hint"));
      const details = el("details"), summary = el("summary","Previous value"); details.append(summary,el("pre",JSON.stringify(ctx.old[kind].get(id),null,2))); panel.appendChild(details);
    }
  }
  // What an assembly's own layout says, from the assembly's own details.
  function layoutSummary(ctx, panel, record) {
    const loom = PF.loom(ctx.snapshotFor("instances", record.path), record.path);
    panel.appendChild(el("h3", "Physical layout"));
    panel.appendChild(el("p", `${loom.points.filter(p=>p.kind==="placement").length} placed objects` +
      (loom.sections.length || record.assembly?.kind === "Harness"
        ? ` · ${loom.sections.length} route sections · ${loom.points.filter(p=>p.kind==="branch").length} breakouts · ${loom.routed.length} routed of ${loom.routed.length + loom.unrouted.length} cables and wires` : ""), "hint"));
    if (loom.layout.source) panel.appendChild(el("p", loom.layout.source, "hint"));
    if (loom.layout.doc) for (const paragraph of PF.paragraphs(loom.layout.doc)) panel.appendChild(el("p", paragraph, "doc-text"));
    panel.appendChild(button("Open Assembly", () => { ctx.enter(record.path); ctx.setView("assembly"); }));
  }
  function refreshHighlight(ctx) {
    for (const row of document.querySelectorAll(".net-row")) {
      const active = ctx.highlight.nets.has(row.dataset.netId);
      row.classList.toggle("highlight", active);
      row.querySelector(".net-select")?.setAttribute("aria-pressed", String(active));
    }
    renderPreview(ctx);
  }
  return {render, renderPreview, drawPhysical, renderFindings, refreshHighlight};
})();
if (typeof module !== "undefined") module.exports = PFInspector;
