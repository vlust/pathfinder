/* The Assembly view: which physical objects are here and how they connect.
 *
 * Assembly is a question, not a drawing. A harness answers it with its authored
 * loom, a scope whose equipment declares external access answers it with an
 * interconnection overview, and a scope with nothing recorded answers it by
 * saying so. This module decides which representation applies and hands the
 * sheet to it; it never decides whether the question may be asked, because a
 * scope with no layout still has an assembly.
 *
 * Nothing on the overview is measured. It arranges equipment so its boundaries
 * can be read and clicked; no distance there is a length, and two marks near
 * each other assert nothing about what is joined to what.
 */
const PFAssembly = (() => {
  const {svg, activate, short, localName} = PFUI;
  const elk = new ELK();
  const HEADER = 46, ROW = 22, TAB = 13, BRANCH = 9;

  // What this scope can show physically, and what it cannot. `unavailable` is a
  // statement about the recorded data, never about the reader's right to ask:
  // the view stays selected and says what is missing.
  function capability(ctx, scope) {
    // An authored layout is a claim about where hardware sits. It outranks an
    // arrangement the viewer invented to make the boundaries readable.
    const loom = PF.loom(ctx.merged, scope);
    if (loom) return {provider: "loom", availability: "ready", label: "Loom layout", loom};
    // What physically stands here and what runs between it. A scope with
    // nothing to connect has no interconnections to show.
    const plan = PF.interconnect(ctx.merged, scope);
    if (plan.carriers.length || plan.bodies.some(body => body.access.length)) {
      // A boundary nobody declared is a gap in the record, not a reason to
      // leave the equipment out: it is drawn, and the gap is counted.
      const undeclared = plan.carriers.some(carrier => carrier.ends.some(end => !end.access));
      return {provider: "interconnections", availability: undeclared ? "partial" : "ready",
        label: "System interconnections", plan};
    }
    return {provider: "none", availability: "unavailable", label: "No layout recorded",
      reason: plan.bodies.length
        ? `No physical layout has been authored for ${localName(scope)}, and nothing here declares how it is connected or reached from outside.`
        : `No physical layout has been authored for ${localName(scope)}, so where its hardware sits and which run of harness carries what is not recorded.`};
  }

  // The connection domains an access reaches, read from the nets its contacts
  // are actually on. A boundary is never given a domain by its name.
  function accessDomains(ctx, access) {
    const domains = new Set();
    for (const contact of access.contacts) {
      const domain = contact.net && ctx.merged.nets.get(contact.net)?.domain;
      if (domain) domains.add(domain);
    }
    return domains;
  }

  function render(ctx, ticket) {
    const chosen = capability(ctx, ctx.scope);
    if (chosen.provider === "loom") return PFLoom.render(ctx, ticket, chosen);
    if (chosen.provider === "interconnections") return interconnections(ctx, ticket, chosen);
    // An absent layout is one fact about this scope, not a reason to send the
    // reader somewhere else: Connectivity is offered, never substituted.
    PFUI.$("canvas").replaceChildren();
    PFUI.$("canvas").setAttribute("aria-label", `Assembly of ${ctx.scope}`);
    ctx.empty(chosen.reason, [{label: "Open Connectivity", action: () => ctx.setView("connectivity")}]);
    ctx.notice([]);
    ctx.setLayout({width: 400, height: 250});
    ctx.status("");
    ctx.finish(ticket, {view: "assembly", provider: chosen.provider, availability: chosen.availability});
  }

  // Equipment, and the carriers that run between it. A harness is drawn as the
  // connection it physically is, thick enough to read as a bundle and openable
  // in place; what it contains stays inside it until you go in.
  //
  // The layouter arranges this the way it arranges a schematic. That makes the
  // sheet readable and nothing more: no distance on it is a length, and two
  // routes crossing join nothing.
  async function interconnections(ctx, ticket, chosen) {
    const canvas = PFUI.$("canvas"), merged = ctx.merged, plan = chosen.plan;
    ctx.empty("");
    // Routes carry their own label and their ends carry access marks, so the
    // arrangement needs room between bodies rather than the tight packing a
    // schematic wants.
    const graph = {id: "assembly", layoutOptions: {"elk.algorithm": "layered",
      "elk.direction": "RIGHT", "elk.spacing.nodeNode": "80",
      "elk.layered.spacing.nodeNodeBetweenLayers": "190", "elk.edgeRouting": "ORTHOGONAL",
      "elk.spacing.edgeNode": "34", "elk.spacing.edgeEdge": "22",
      "elk.layered.spacing.edgeNodeBetweenLayers": "44",
      "elk.layered.spacing.edgeEdgeBetweenLayers": "22",
      "elk.edgeLabels.placement": "CENTER", "elk.spacing.edgeLabel": "10",
      "elk.padding": "[top=48,left=48,bottom=48,right=48]"},
      children: [], edges: []};
    const bodyOf = new Map(plan.bodies.map(body => [body.id, body]));
    for (const body of plan.bodies) {
      const identity = PF.identity(body.instance);
      const lines = [localName(body.id), identity.type];
      const width = Math.max(190, ...lines.map(line => line.length * 8 + 28),
        ...body.access.map(one => label(one).length * 6.2 + 40));
      const height = Math.max(74, HEADER + body.access.length * ROW + 10);
      body.width = width; body.height = height;
      graph.children.push({id: body.id, width, height,
        layoutOptions: {"elk.portConstraints": "FREE"},
        ports: body.access.map(one => ({id: `access:${one.id}`, width: TAB, height: TAB}))});
    }
    // A carrier with exactly two ends is one route. Anything else — a branched
    // harness, a free end, a cable returning to its own equipment — keeps its
    // own body on the sheet so every end it has can be drawn and reached.
    for (const carrier of plan.carriers) {
      const simple = carrier.ends.length === 2 && carrier.ends.every(end => end.at);
      carrier.simple = simple;
      if (simple) {
        graph.edges.push({id: `route:${carrier.id}`, carrier, end: null,
          labels: [caption(carrier)],
          sources: [endpointId(carrier.ends[0])], targets: [endpointId(carrier.ends[1])]});
        continue;
      }
      // The carrier is the connection, so a third end does not earn it a body.
      // It gets a branch point: somewhere for the routes to meet, named once.
      graph.children.push({id: carrier.id, width: BRANCH * 2, height: BRANCH * 2,
        // The name belongs beside the point, and the layouter has to keep that
        // room clear: a caption wider than its mark would otherwise be cut off
        // the sheet or land on a neighbour.
        layoutOptions: {"elk.portConstraints": "FREE",
          "elk.nodeLabels.placement": "OUTSIDE V_TOP H_CENTER", "elk.spacing.labelNode": "10"},
        labels: [caption(carrier)],
        ports: carrier.ends.map(end => ({id: `hub:${end.id}`, width: 6, height: 6}))});
      carrier.hub = true;
      for (const end of carrier.ends) {
        if (!end.at) continue;
        graph.edges.push({id: `route:${end.id}`, carrier, end,
          sources: [`hub:${end.id}`], targets: [endpointId(end)]});
      }
    }
    const laid = await elk.layout(graph).catch(error => ({error}));
    if (ctx.stale(ticket)) return;
    if (laid.error) {
      ctx.status(`Assembly layout failed: ${laid.error.message || laid.error}`);
      ctx.finish(ticket, {view: "assembly", provider: "interconnections", availability: "error"});
      return;
    }
    canvas.replaceChildren();
    canvas.setAttribute("aria-label", `System interconnections of ${ctx.scope}`);
    const placed = new Map(laid.children.map(node => [node.id, node]));
    let quietened = 0;

    // Routes first, so the hardware they run between sits on top of them.
    for (const edge of laid.edges || []) {
      const {carrier, end} = graph.edges.find(one => one.id === edge.id);
      const d = (edge.sections || []).map(section =>
        [`M ${section.startPoint.x} ${section.startPoint.y}`,
          ...(section.bendPoints || []).map(point => `L ${point.x} ${point.y}`),
          `L ${section.endPoint.x} ${section.endPoint.y}`].join(" ")).join(" ");
      if (!d) continue;
      const domains = carrierDomains(ctx, carrier);
      const quiet = domains.size > 0 && ![...domains].some(domain => ctx.domains.has(domain));
      // Only the members this end actually carries count as followed. A trunk
      // that carries none of them is not on the potential being traced.
      const followed = !quiet && carries(ctx, carrier, end);
      const state = ctx.mark("instances", carrier.id);
      const group = svg("g", {"data-carrier": carrier.id, "data-route": edge.id,
        class: `carrier ${carrier.kind} ${state} ${quiet ? "quiet" : ""} ${followed ? "carrying" : ""}` +
          (ctx.selected.kind === "instances" && ctx.selected.id === carrier.id ? " selected" : "")});
      group.append(svg("path", {d, class: "carrier-casing"}), svg("path", {d, class: "carrier-fill"}));
      const hit = svg("path", {d, class: "carrier-hit"});
      // Safe as the first click of a double-click: selecting a carrier says
      // which assembly it is and never touches the potential being followed.
      activate(hit, () => ctx.select("instances", carrier.id));
      hit.addEventListener("dblclick", () => ctx.enter(carrier.id));
      hit.setAttribute("aria-label", `${carrier.id} · ${routeLabel(carrier)}`);
      group.append(hit, svg("title", {}, `${carrier.id}\n${routeLabel(carrier)}\nDouble-click to open it`));
      const placedLabel = (edge.labels || [])[0];
      if (placedLabel) {
        const text = svg("text", {x: placedLabel.x + placedLabel.width / 2,
          y: placedLabel.y + placedLabel.height - 3, "text-anchor": "middle",
          class: "carrier-label"}, placedLabel.text);
        text.addEventListener("click", () => ctx.select("instances", carrier.id));
        text.addEventListener("dblclick", () => ctx.enter(carrier.id));
        group.appendChild(text);
      }
      canvas.appendChild(group);
    }

    let loose = 0;
    for (const carrier of plan.carriers.filter(one => one.hub)) {
      const node = placed.get(carrier.id);
      if (!node) continue;
      const identity = PF.identity(carrier.instance);
      const selected = ctx.selected.kind === "instances" && ctx.selected.id === carrier.id;
      const x = node.x + node.width / 2, y = node.y + node.height / 2;
      const group = svg("g", {"data-carrier-branch": carrier.id,
        class: `carrier-branch-point ${ctx.mark("instances", carrier.id)} ${selected ? "selected" : ""}`});
      // A ring, not a filled dot: the bundle divides here and the conductors do
      // not. Where it actually branches is the harness's own subject, inside it.
      const ring = svg("circle", {cx: x, cy: y, r: BRANCH, class: "carrier-branch"});
      activate(ring, () => ctx.select("instances", carrier.id));
      ring.addEventListener("dblclick", () => ctx.enter(carrier.id));
      ring.setAttribute("aria-label", `${carrier.id} · ${identity.type} · ${routeLabel(carrier)}`);
      group.append(ring, svg("title", {},
        `${carrier.id}\n${routeLabel(carrier)}\nThe drawing divides the bundle here; nothing is joined.\nDouble-click to open it`));
      // A free end is a fact about the harness, not an omission from the sheet.
      for (const end of carrier.ends.filter(one => !one.at)) {
        loose += 1;
        const stub = svg("path", {d: `M ${x} ${y + BRANCH} L ${x} ${y + BRANCH + 20}`, class: "carrier-free-stub"});
        group.append(stub, svg("circle", {cx: x, cy: y + BRANCH + 24, r: 4, class: "carrier-free-end"}),
          svg("title", {}, `${end.io || "end"} reaches nothing this drawing shows`));
      }
      // A node's label is placed relative to the node it belongs to, unlike an
      // edge's, which the layouter reports where it put it on the sheet.
      const caption = (node.labels || [])[0];
      if (caption) {
        const text = svg("text", {x: node.x + caption.x + caption.width / 2,
          y: node.y + caption.y + caption.height - 2,
          "text-anchor": "middle", class: "carrier-label"}, caption.text);
        text.addEventListener("click", () => ctx.select("instances", carrier.id));
        text.addEventListener("dblclick", () => ctx.enter(carrier.id));
        group.appendChild(text);
      }
      canvas.appendChild(group);
    }

    for (const body of plan.bodies) {
      const node = placed.get(body.id);
      if (!node) continue;
      const identity = PF.identity(body.instance);
      const selected = ctx.selected.kind === "instances" && ctx.selected.id === body.id;
      const followed = [...ctx.highlight.ports].some(id => {
        const port = (ctx.highlight.snapshot === "previous" ? ctx.old : ctx.current)?.ports.get(id);
        return port && PF.within(port.instance, body.id);
      });
      const group = svg("g", {"data-equipment": body.id, transform: `translate(${node.x},${node.y})`});
      const shape = svg("rect", {x: 0, y: 0, width: node.width, height: node.height,
        class: `box ${body.instance.assembly ? "assembly" : ""} ${ctx.mark("instances", body.id)}` +
          ` ${followed ? "highlight" : ""} ${selected ? "selected" : ""}`});
      activate(shape, () => ctx.select("instances", body.id));
      shape.setAttribute("aria-label", `${body.id} · ${identity.type}`);
      if (body.instance.kind === "module") shape.addEventListener("dblclick", () => ctx.enter(body.id));
      group.append(shape,
        svg("text", {x: 14, y: 26, class: "node-title"}, short(localName(body.id), 22)),
        svg("text", {x: 14, y: 41, class: "node-subtitle"}, short(identity.type, 26)));
      for (const one of body.access) {
        const port = (node.ports || []).find(item => item.id === `access:${one.id}`);
        if (!port) continue;
        const domains = accessDomains(ctx, one);
        const quiet = domains.size > 0 && ![...domains].some(domain => ctx.domains.has(domain));
        if (quiet) quietened += 1;
        const carrying = one.contacts.some(contact => contact.port && ctx.highlight.ports.has(contact.port));
        const east = port.x > node.width / 2;
        const point = svg("g", {"data-boundary": one.id, "data-access-kind": one.kind,
          class: `boundary-access ${quiet ? "quiet" : ""} ${carrying ? "carrying" : ""}` +
            (ctx.selected.kind === "boundary" && ctx.selected.id === one.id ? " selected" : "")});
        const x = port.x + TAB / 2, y = port.y + TAB / 2;
        // The mark and its name are one target, and the route ends on the same
        // spot: without a hit area over both, the bundle takes the click meant
        // for the connector it lands on.
        const text = short(label(one), 34), reach = text.length * 6.2 + TAB * 2;
        point.append(svg("rect", {x: east ? x - TAB : x - reach, y: y - ROW, width: reach, height: ROW * 1.5,
            class: "boundary-hit"}),
          ...mark(one.kind, x - TAB / 2, y),
          svg("text", {x: east ? x + TAB : x - TAB, y: y - 10,
            "text-anchor": east ? "start" : "end", class: "boundary-label"}, text));
        activate(point, () => ctx.selectBoundary(one.id));
        point.setAttribute("aria-label", `${PF.boundaryName(one)} · ${PF.accessKind(one.kind)}` +
          ` · ${PF.exposedContacts(one).length} of ${one.contacts.length} contacts carry ${one.io}`);
        point.appendChild(svg("title", {}, [`${body.id} · ${PF.boundaryName(one)}`,
          `${PF.accessKind(one.kind)} carrying ${one.io}`,
          one.termination && one.termination !== one.kind
            ? `Terminating on ${PF.accessKind(one.termination).toLowerCase()} inside`
            : null].filter(Boolean).join("\n")));
        group.appendChild(point);
      }
      canvas.appendChild(group);
    }
    ctx.setLayout({width: Math.max(laid.width || 0, 400), height: Math.max(laid.height || 0, 250)});

    const notices = ["arranged so the connections can be read; no distance here is a length"];
    const undeclared = plan.carriers.filter(carrier => carrier.ends.some(end => !end.access)).length;
    if (undeclared) notices.unshift(
      `${undeclared} carriers reach equipment without a declaration saying through what`);
    if (loose) notices.push(
      `${loose} declared ${loose === 1 ? "end reaches" : "ends reach"} nothing this drawing shows`);
    if (quietened) notices.push(`${quietened} access points are in a hidden domain`);
    ctx.notice(notices.join(" · "));
    ctx.status("");
    ctx.finish(ticket, {view: "assembly", provider: "interconnections",
      availability: chosen.availability, carriers: String(plan.carriers.length),
      boundaries: String(canvas.querySelectorAll("[data-boundary]").length)});
  }
  const endpointId = end => end.atAccess ? `access:${end.atAccess}` : end.at;
  // A route says what it is and how much it carries. The layouter is told the
  // caption's size so it keeps that room clear instead of printing over a box.
  function caption(carrier) {
    const text = short(`${localName(carrier.id)} · ${routeLabel(carrier)}`, 44);
    return {id: `caption:${carrier.id}`, text, width: text.length * 5.9, height: 13};
  }
  const label = access => `${PF.boundaryName(access)} · ${PF.accessKind(access.kind).toLowerCase()}`;
  const routeLabel = carrier => {
    const cores = carrier.members.conductors;
    return `${PF.identity(carrier.instance).type} · ${cores} ${cores === 1 ? "conductor" : "conductors"}`;
  };
  const carrierDomains = (ctx, carrier) => {
    const domains = new Set();
    for (const net of carrier.members.nets) {
      const domain = ctx.merged.nets.get(net)?.domain;
      if (domain) domains.add(domain);
    }
    return domains;
  };
  // Whether the followed potential runs through this route. For a branched
  // carrier each end answers for itself, so returning to a parent highlights
  // only the branches that actually carry what is being followed.
  function carries(ctx, carrier, end) {
    const {ports, segments} = ctx.highlight;
    const members = end ? {ports: end.ports, nets: end.nets} : carrier.members;
    if (!end && [...segments].some(id => carrier.members.segments.has(id))) return true;
    if ([...ports].some(id => members.ports.has(id))) return true;
    return [...ctx.highlight.nets].some(id => members.nets.has(id));
  }

  // Each kind of access gets its own mark, so a connector is not read as a set
  // of terminals. These distinguish what was recorded; none of them claims that
  // two halves mate.
  function mark(kind, x, y) {
    const half = TAB / 2;
    if (kind === "connector" || kind === "pads")
      return [svg("rect", {x, y: y - half, width: TAB, height: TAB, class: "boundary-mark"})];
    if (kind === "terminals" || kind === "entry")
      return [svg("rect", {x, y: y - half, width: TAB, height: TAB, class: "boundary-mark"}),
        svg("path", {d: `M ${x + half} ${y - half} L ${x + half} ${y + half}`, class: "boundary-detail"})];
    if (kind === "leads")
      return [svg("path", {d: `M ${x} ${y} L ${x + TAB} ${y}`, class: "boundary-detail"}),
        svg("circle", {cx: x + TAB, cy: y, r: 3.5, class: "boundary-mark"})];
    if (kind === "port")
      return [svg("circle", {cx: x + half, cy: y, r: half, class: "boundary-mark"})];
    return [svg("path", {d: `M ${x} ${y - half} L ${x + TAB} ${y} L ${x} ${y + half} Z`, class: "boundary-mark"})];
  }

  return {capability, render, accessDomains};
})();
if (typeof module !== "undefined") module.exports = PFAssembly;
