/* The inspector: a physical view of the selection, its details, and the checks
 * that landed on it.
 *
 * Everything here reads the selection and never sets it directly; selecting is
 * the shell's job, so a click in the preview, on the sheet, or in a table all
 * arrive the same way. What the panel shows changes with the selection, not
 * with which drawing the reader happens to be looking at.
 */
const PFInspector = (() => {
  const {el, button, svg, activate, localName, quantity, domainLabel, round, STATES} = PFUI;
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
  // The contact table is the panel's subject: which contact is on which net,
  // and what colour the conductor landing on it is. A whole row follows its
  // potential, so tracing is one click on the thing you are already reading —
  // and the row carries the insulation colour because that is what a reader
  // holding the harness is looking at while they read it.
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
      const pin = el("td"), net = el("td", undefined, "net-cell");
      const colour = landingColour(ctx, port.net);
      // The contact's own designation is the control: anywhere on the row
      // follows the potential, and the keyboard reaches it through the name
      // rather than through a second widget put beside it.
      const follow = button(port.name, () => ctx.followNet(port.net), "net-select");
      follow.setAttribute("aria-label", `Follow ${ctx.netLabel(port.net)} from pin ${port.name} · ${colour.label}`);
      follow.setAttribute("aria-pressed", String(ctx.highlight.nets.has(port.net)));
      pin.appendChild(follow);
      // The net is named, not linked. One row does one thing — it follows the
      // potential — and a second control inside it would only be a second way
      // to arrive somewhere the reader did not ask to go.
      // A colour is shown where one was recorded. A grey bar on every other
      // row would read as a grey wire, which is a different statement from
      // nobody having said; the row's title carries that either way.
      // A colour is shown where one was recorded; where none was, the column
      // is kept clear rather than filled with a grey that would read as a
      // grey wire. Either way the names stay in one line down the table.
      net.appendChild(colour.colours.length ? swatch(colour) : el("span", undefined, "wire-swatch blank"));
      net.appendChild(el("span", ctx.netLabel(port.net), "net-name"));
      net.title = colour.label;
      row.append(pin, net);
      row.classList.toggle("highlight", ctx.highlight.nets.has(port.net));
      row.addEventListener("click", event => {
        if (!event.target.closest("button,a")) ctx.followNet(port.net);
      });
      body.appendChild(row);
    }
    panel.appendChild(table);
  }
  // The colour of the conductor that lands on a net, where exactly one does.
  // Several conductors, or none, is not a colour and is not given one.
  const landingColour = (ctx, net) =>
    PF.edgeColour(ctx.merged, {count: 1, conductors: [], nets: [net]});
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
  // Material the panel keeps without leading with it. A disclosure, not a
  // heading: the reader asked about a contact, and what a part is made of is
  // the next question rather than the one in front of them.
  function aside(panel, title, fill, open = false) {
    const body = el("div"); fill(body);
    if (!body.childNodes.length) return;
    const box = el("details", undefined, "panel-aside");
    box.open = open;
    box.append(el("summary", title), body); panel.appendChild(box);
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
  function componentFacts(ctx, panel, record) {
    const part = record.aspects?.part;
    const datasheet = ctx.merged.design.types?.[record.type]?.datasheet || part?.datasheet;
    if (typeof datasheet === "string") {
      try {
        const url = new URL(datasheet);
        if (["http:","https:"].includes(url.protocol)) {
          const anchor=el("a","Datasheet","datasheet-link"); anchor.href=url.href;
          anchor.target="_blank";anchor.rel="noopener noreferrer";panel.appendChild(anchor);
        }
      } catch { /* Saved legacy metadata may not be a URL. */ }
    }
    factsTable(panel,"Part",["manufacturer","mpn","supplier","spn"].filter(key=>part?.[key])
      .map(key=>[key === "mpn" ? "Part number" : key,part[key]]));
    // A component's attributes are its type's. A module's are its config,
    // which carries whole tables as well as values: the values are shown, so
    // a cable says its length without listing every core beside it.
    // Its purpose is the line under its name already, not a row beside it.
    const plain = value => value !== null && (typeof value !== "object" || !!quantity(value));
    const purpose = PF.identity(record).purpose;
    // A state is an attribute too, and is shown where it does its work, with
    // the nets it joins, rather than twice.
    const states = new Set(ctx.merged.design.types?.[record.type]?.states || []);
    factsTable(panel,"Attributes",Object.entries(record.attributes || {})
      .filter(([key,value]) => (record.kind === "component" || plain(value)) && !(key === "purpose" && value === purpose) && !states.has(key)));
    // An instance the source did not write says so first: a wire a wiring
    // policy derived is read like any other, and is still not the sheet's.
    if (record.origin) factsTable(panel,"Origin",[["Made by",
      record.origin.origin === "input" ? `Input · ${record.origin.source}` : `Derived · ${record.origin.tool}`]]);
    // Values the source did not write say where they came from.
    factsTable(panel,"Provenance",Object.entries(record.provenance || {})
      .map(([key,from])=>[key,`${from.origin === "input" ? "Input" : "Derived"} · ${from.source || from.tool || from.by}`]));
    const spec=part?.spec;
    // A generic cable is specified rather than catalogued: its core count,
    // gauge and jacket are what it is. The gauge lives on every core as well,
    // but a reader asks the cable. Tables below say the structured rest.
    const STRUCTURED=["pairs","screens","shields","colour_scheme"];
    factsTable(panel,"Specification",Object.entries(spec || {}).filter(([key,value]) => !STRUCTURED.includes(key) && plain(value)));
    // Where a core's colour came from. A product states its own construction;
    // a generic cable borrows an order from a named scheme, and has to say so.
    if (spec?.colour_scheme) factsTable(panel,"Core colours",[["Scheme",spec.colour_scheme]]);
    if (spec?.pairs) factsTable(panel,"Twisted pairs",Object.entries(spec.pairs).map(([pair,cores])=>[pair,Array.isArray(cores) ? cores.join(" / ") : cores]));
    const screens=spec?.screens || spec?.shields;
    if (screens) factsTable(panel,"Shields",Object.entries(screens).map(([screen,value])=>[
      screen,Array.isArray(value?.layers) && Array.isArray(value?.cores)
        ? `${value.layers.join(" + ")} · cores ${value.cores.join(", ")}${value.drain ? ` · drain ${value.drain}` : ""}` : value]));
  }
  // What a part does in a state: the nets that join only in one, the states
  // it was fitted in, and what energising its coil joins and breaks. Joining
  // and breaking, not closing and opening: a closed contact joins and a
  // closed valve does not.
  function switching(ctx, panel, path) {
    const idx = ctx.snapshotFor("instances", path);
    const conditional = PF.conditionalNets(idx, path), states = PF.statesOf(idx, path);
    const actuation = idx.actuations?.get(path);
    if (!conditional.length && !states.length && !actuation) return;
    const section = el("section", undefined, "switching");
    section.appendChild(el("h3", "Joins in a state"));
    if (conditional.length) {
      const list = el("ul", undefined, "record-list condition-list");
      for (const one of conditional) {
        const item = el("li"); item.dataset.netId = one.id;
        item.append(ctx.link("nets", one.id, one.name), el("span", ` · ${one.pins.join("–")}`, "condition-pins"), ctx.badge("nets", one.id),
          el("span", [`when ${PF.conditionText(one.when,{coil:true})}`,
            one.built === null ? null : `${one.built ? "joined" : "not joined"} as built`].filter(Boolean).join(" · "), "condition-text"));
        list.appendChild(item);
      }
      section.appendChild(list);
    }
    factsTable(section, "States", states.map(one => [one.name,
      typeof one.value === "boolean" ? `${one.value ? "yes" : "no"} · as built` : "not stated"]));
    if (actuation) {
      const coil = (actuation.coil || []).map(port => idx.ports.get(port)?.name ?? String(port).split(":").at(-1)).join("–");
      const effect = el("p", `Energising coil ${coil}`, "actuation");
      const list = el("ul", undefined, "record-list actuation-list");
      const nets = (verb, ids) => { for (const id of ids || []) {
        const item = el("li"); item.dataset.netId = id;
        item.append(el("span", `${verb} `, "actuation-verb"), ctx.link("nets", id, idx.nets.get(id)?.name || id),
          el("span", ` · ${(idx.nets.get(id)?.ports || []).map(port => idx.ports.get(port)?.name ?? port).join("–")}`, "condition-pins"));
        list.appendChild(item);
      } };
      nets("joins", actuation.closes); nets("breaks", actuation.opens);
      section.append(effect, list);
    }
    panel.appendChild(section);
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
    if (row.conductor) item.appendChild(ctx.badge("instances", row.conductor));
    return item;
  }
  function renderConnectionDetail(ctx, panel) {
    const merged = ctx.merged, edge = ctx.selected.edge;
    const carrier = edge.carrier ? merged.instances.get(edge.carrier) : null;
    const unit = edge.count > 1 ? "connection" : edge.domain === "fluidic" ? "line" : "conductor";
    const plural = count => `${count} ${count === 1 ? unit : unit + "s"}`;
    panel.replaceChildren();
    PFUI.$("detail-title").textContent = edge.label;
    const state = [...edge.conductors.map(id=>ctx.mark("instances",id)), ...edge.nets.map(id=>ctx.mark("nets",id))].find(Boolean) || "";
    panel.appendChild(el("span", state ? `${STATES[state]} ${state}` : "", `diff-mark ${state}`));
    panel.appendChild(el("p", `${carrier ? PF.identity(carrier).type : edge.bundle ? "Bundle" : "Connection"} · ${domainLabel(edge.domain)} · ${plural(edge.count)}`, "detail-identity"));
    if(ctx.domains.has('electrical')) panel.appendChild(el('p',PF.edgeColour(merged,edge).label,'hint'));
    if (carrier) for (const paragraph of PF.paragraphs(PF.doc(merged, carrier))) panel.appendChild(el("p", paragraph, "doc-text"));
    if (carrier) componentFacts(ctx, panel, carrier);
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
    if (edge.bundle) {
      const type = el("details", undefined, "interface-type");
      type.append(el("summary", "Interface type"), el("p", edge.bundle));
      panel.appendChild(type);
    }
    if (carrier) {
      panel.appendChild(ctx.link("instances", carrier.path, `Carried by ${localName(carrier.path)}`));
      if (carrier.kind === "module") panel.appendChild(button("Open connection drawing", ()=>ctx.enter(carrier.path)));
      routeOf(ctx, panel, carrier.path);
    }
    const rows = PF.conductors(merged, edge, ctx.scope);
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
    const authored = ctx.merged.instances.get(path)?.attributes?.length;
    const total = measured ? carried.reduce((sum, section) => sum + section.length.value, 0) : null;
    panel.appendChild(el("p", [
      total !== null ? `Routed ${total} ${loom.units}` : "Routed length unknown: a section states no dimension",
      authored ? `cut ${quantity(authored)}` : "no cut length authored",
    ].join(" · "), "hint"));
  }
  // Mounting hardware is no instance: it has no connectivity, so it is in no
  // schematic. It is a part on its assembly's bill, at a place in the layout.
  function renderMountingDetail(ctx, panel) {
    const {what, record} = ctx.selected;
    panel.replaceChildren();
    PFUI.$("detail-title").textContent = what;
    const part = record.part;
    panel.appendChild(el("p", PFPanel.partName(part), "detail-identity"));
    const mm = value => `${Math.round(value * 10) / 10} mm`;
    const where = record.kind === "rail" ? `${mm(record.length)} cut, from (${record.at.join(", ")}) mm; ${record.holds.length} parts on it`
      : record.kind === "duct" ? `${mm(record.length)} cut, ${mm(record.width)} wide, from (${record.from.join(", ")}) to (${record.to.join(", ")}) mm`
      : `On rail ${record.rail} at ${mm(record.offset)}`;
    panel.appendChild(el("p", where, "hint"));
    panel.appendChild(el("p", "Mounting hardware: on the bill of this assembly, placed by its layout, and in no schematic.", "hint"));
    if (part) factsTable(panel, "Part", Object.entries(part).filter(([key]) => key !== "datasheet")
      .map(([key, value]) => [key, typeof value === "object" && value?.unit ? quantity(value) : String(value)]));
    if (part?.datasheet) {
      const link = el("a", "Datasheet"); link.href = part.datasheet; link.target = "_blank"; link.rel = "noopener";
      panel.appendChild(link);
    }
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
    for (const conductor of section.conductors) {
      const attrs = conductor.attributes || {}, kind = PF.conductorKind(ctx.merged, conductor.instance);
      // A core is named with its cable, the way it is marked on the bench: a
      // run carries three `1`s, one in each cable.
      const cable = PF.cableOf(ctx.merged, conductor.instance, ctx.scope);
      const row = {name: (cable !== conductor.instance ? [localName(cable), localName(conductor.instance)]
        : [localName(conductor.instance), attrs.core || kind]).filter(Boolean).join(" · "),
        conductor: conductor.instance, kind, attrs, nets: [conductor.a.net, conductor.b.net]};
      const item = conductorRow(ctx, row);
      item.prepend(swatch(PF.wireColour(attrs.colour)));
      item.appendChild(button("Follow", () => ctx.followNet(conductor.a.net)));
      list.appendChild(item);
    }
    panel.appendChild(list);
  }
  // Insulation as the drawing paints it: the themed ink, so a white core is
  // the same white on a sheet and in a table, and neither disappears into it.
  // A dot rather than a dash: a base colour fills the disc and each stripe is
  // a band across it, the way a tracer reads on a real core, and a disc is
  // big enough that red on white is not mistaken for plain red. The rim keeps
  // a white or black core visible on a sheet of the same shade.
  function swatch(colour) {
    const r = 5.5, mark = svg("svg", {width: 12, height: 12, viewBox: "-6 -6 12 12", class: "wire-swatch", "aria-hidden": "true"});
    if (!colour.colours.length) {
      mark.appendChild(svg("circle", {r, class: "swatch-rim unspecified"}));
      return mark;
    }
    const inks = colour.colours.map((stroke, i) => colour.inks?.[i] || stroke);
    mark.appendChild(svg("circle", {r, fill: inks[0]}));
    const stripes = inks.slice(1), half = r * .42 / Math.max(1, stripes.length);
    stripes.forEach((ink, i) => {
      const y = stripes.length === 1 ? 0 : (i - (stripes.length - 1) / 2) * half * 2.6;
      const [top, bottom] = [y - half, y + half], w = y => Math.sqrt(r*r - y*y).toFixed(2);
      mark.appendChild(svg("path", {fill: ink,
        d: `M${-w(top)},${top} L${w(top)},${top} A${r},${r} 0 0 1 ${w(bottom)},${bottom} L${-w(bottom)},${bottom} A${r},${r} 0 0 1 ${-w(top)},${top} Z`}));
    });
    mark.appendChild(svg("circle", {r, class: "swatch-rim"}));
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
    if (["bom","finding"].includes(ctx.selected.kind)) { PFUI.$("preview").hidden = true; return; }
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
      // A contact is drawn in the ink of the domain it is actually on, read
      // from its net rather than from the face it sits on: one housing can
      // carry a process port and a coil, and the drawing should say which is
      // which without being opened.
      shape.setAttribute("class",
        `pin-region ${port?.domain || ""} ${followed ? "highlight" : ""} ${picked ? "selected" : ""}`);
      shape.dataset.contact = region.contact; shape.dataset.region = region.id;
      if (port) shape.dataset.portId = port.id;
      const named = region.label || region.id;
      shape.appendChild(svg("title", {}, port
        ? `${named} · ${region.contact} · ${ctx.netLabel(port.net)}`
        : `${named} · ${region.contact} is not a contact of this component`));
      if (port) { activate(shape, () => ctx.followPort(port.id)); shape.setAttribute("aria-label", `Contact ${region.contact}`); }
      canvas.appendChild(shape);
      const at = region.shape === "circle" ? [region.cx, region.cy] : [region.x + region.width / 2, region.y + region.height / 2];
      const room = region.shape === "circle" ? region.r : Math.min(region.width, region.height) / 2;
      canvas.appendChild(svg("text", {x: at[0], y: at[1], class: "region-label", "font-size": room * 0.9},
        region.label || region.id));
    }
  }
  function render(ctx) {
    if (ctx.selected.kind === "bom") return PFBom.inspect(ctx);
    if (ctx.selected.kind === "finding") return PFValidation.inspect(ctx);
    renderPreview(ctx);
    const panel = PFUI.$("detail"), merged = ctx.merged, selected = ctx.selected;
    if (selected.kind === "connection" && selected.edge) return renderConnectionDetail(ctx, panel);
    if (selected.kind === "boundary") return renderBoundaryDetail(ctx, panel);
    if (selected.kind === "section") return renderSectionDetail(ctx, panel);
    if (selected.kind === "mounting") return renderMountingDetail(ctx, panel);
    if (selected.kind === "branch") return renderBranchDetail(ctx, panel);
    const {kind,id} = selected, record = merged[kind]?.get(id);
    PFUI.$("detail-title").textContent = id; panel.replaceChildren();
    panel.appendChild(ctx.badge(kind,id));
    if (!record) return;
    if (kind === "instances") {
      const identity = PF.identity(record);
      panel.appendChild(el("p",identity.type,"detail-identity"));
      if (identity.purpose) panel.appendChild(el("p",identity.purpose,"detail-purpose"));
      // What this piece of hardware is, and then straight to its contacts. The
      // face above and the table here are what a reader came for — which
      // contact is on which net, and where that goes next — so nothing is
      // allowed between them. Everything else about the part is true and
      // available, and folds away until it is asked for.
      //
      // Electrical and fluidic contacts are separate hardware on one object; a
      // single mixed list forces the reader to sort them by name. Each domain
      // gets its own heading, and an object in one domain sees only that one.
      const exposed = selected.boundary ? new Set(Object.values(record.io || {})) : null;
      const ports = merged.design.ports.filter(port=>PF.within(port.instance,id) && (!exposed || exposed.has(port.net)));
      for (const domain of ["electrical","fluidic"]) {
        const inDomain = ports.filter(port=>port.domain === domain);
        pinTable(ctx, panel,`${domainLabel(domain)} pins (${inDomain.length})`,inDomain);
      }
      switching(ctx, panel, id);
      if (!PF.laidOut(merged, id)) routeOf(ctx, panel, id);
      // What a part is stays open: a manufacturer and a number are identity,
      // not commentary. Prose folds away, because a paragraph between the
      // reader and the next contact is a paragraph in the way.
      aside(panel, "Part and specification", body => componentFacts(ctx, body, record), true);
      aside(panel, "Documentation", body => {
        for (const paragraph of PF.paragraphs(PF.doc(merged, record))) body.appendChild(el("p",paragraph,"doc-text"));
      });
    } else if (kind === "ports") {
      panel.appendChild(ctx.link("instances",record.instance));
      pinTable(ctx, panel,"Pin-to-net connection",[record]);
    } else if (kind === "nets") {
      const idx = ctx.snapshotFor(kind,id), node = idx.netNode.get(id);
      // What the net carries, when its type says: the word a wiring policy
      // colours and sizes by.
      const potential = idx.netPotential?.get(id);
      const carried = record.class || potential?.class;
      if (carried) factsTable(panel,"Carries",[["Class",carried + (record.class ? "" : " (from its potential)")]]);
      // A part's own net is inside that part: it says which, and where the
      // part runs when it is a conductor.
      if (idx.joins.has(id)) {
        refs(ctx, panel,"Inside","instances",[record.owner]);
        routeOf(ctx, panel, record.owner);
      }
      // A net that joins only in a state is in no node, and says so rather
      // than leaving the reader to wonder why nothing is connected to it.
      const when = idx.conditions?.get(id);
      if (when) {
        const built = PF.asBuilt(idx, record.owner, when);
        factsTable(panel,"Joins only in a state",[
          ["Joins", (record.ports || []).map(port=>idx.ports.get(port)?.name ?? port).join("–")],
          ["When", PF.conditionText(when,{who:localName(record.owner),coil:true})],
          ...(built === null ? [] : [["As built", built ? "joined" : "not joined"]])]);
        panel.appendChild(el("p","In no node: this net joins its pins only in a state, so a followed potential never crosses it. Each pin below follows its own.","hint condition-note"));
        pinTable(ctx, panel,"Pins it joins",(record.ports || []).map(port=>idx.ports.get(port)).filter(Boolean));
      }
      if (node) {
        refs(ctx, panel,"Node","nodes",[node.id]);
        pinTable(ctx, panel,`Connected pins (${node.ports.length})`,node.ports.map(id=>idx.ports.get(id)).filter(Boolean));
      }
    } else if (kind === "nodes") {
      // Copper runs through a fuse, so the node does; what is behind it is a
      // different potential, and that is where a class changes.
      const potentials = ctx.snapshotFor(kind,record.id).nodePotentials?.get(record.id) || [];
      if (potentials.length > 1 || potentials.some(p => p.class))
        factsTable(panel,`Potentials (${potentials.length})`,potentials.map(p =>
          [ctx.netLabel(p.id.slice("potential:".length)), p.class || "no class"]));
      refs(ctx, panel,"Member nets","nets",record.nets);
      pinTable(ctx, panel,"Pin-to-net connections",record.ports.map(id=>ctx.snapshotFor(kind,record.id).ports.get(id)).filter(Boolean));
    }
    aside(panel, "Technical details", body => body.appendChild(el("pre",JSON.stringify(record,null,2))));
    if (ctx.mark(kind,id) === "changed") {
      const fields = PF.changedKeys(ctx.old[kind].get(id),record);
      const was = kind === "instances" ? PF.presented(ctx.old.design, ctx.old.instances.get(id)) : null;
      const now = kind === "instances" ? PF.presented(ctx.current.design, record) : null;
      const geometryChanged = !!was && PF.stable([was.symbols, was.views]) !== PF.stable([now.symbols, now.views]);
      if (geometryChanged) panel.appendChild(el("p","Symbol geometry changed." + (!fields.length ? " Ports, nets, and connections are unchanged." : ""),"hint"));
      if (!geometryChanged && !fields.length && was && was.doc !== now.doc)
        panel.appendChild(el("p","Only the documentation changed. Ports, nets, and connections are unchanged.","hint"));
      const details = el("details"), summary = el("summary","Previous value"); details.append(summary,el("pre",JSON.stringify(ctx.old[kind].get(id),null,2))); panel.appendChild(details);
    }
  }
  function refreshHighlight(ctx) {
    for (const row of document.querySelectorAll(".net-row")) {
      const active = ctx.highlight.nets.has(row.dataset.netId);
      row.classList.toggle("highlight", active);
      row.querySelector(".net-select")?.setAttribute("aria-pressed", String(active));
    }
    renderPreview(ctx);
  }
  return {render, renderPreview, drawPhysical, refreshHighlight};
})();
if (typeof module !== "undefined") module.exports = PFInspector;
