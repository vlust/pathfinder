/* The Layout view: which physical objects are here, where, and how they connect.
 *
 * Layout is a question, not a drawing. A harness answers it with its authored
 * loom, a scope whose equipment declares external access answers it with an
 * interconnection overview, a cabinet with a measured layout answers it at
 * scale, and a scope with nothing recorded answers it by saying so. This module decides which representation applies and hands the
 * sheet to it; it never decides whether the question may be asked, because a
 * scope with no layout file still has hardware somewhere.
 *
 * Nothing on the overview is measured. It arranges equipment so its boundaries
 * can be read and clicked; no distance there is a length, and two marks near
 * each other assert nothing about what is joined to what.
 */
const PFLayout = (() => {
  const {svg, activate, short, localName} = PFUI;
  const elk = new ELK();
  const HEADER = 62, ROW = 36, TAB = 13, GAP = 18, BRANCH = 9;

  // What this scope can show physically, and what it cannot. `unavailable` is a
  // statement about the recorded data, never about the reader's right to ask:
  // the view stays selected and says what is missing.
  function capability(ctx, scope) {
    // An authored layout is a claim about where hardware sits. It outranks an
    // arrangement the viewer invented to make the boundaries readable.
    const idx = ctx.snapshotFor("instances", scope), instance = idx.instances.get(scope);
    // A measured layout is the panel as it is built, drawn to scale. Only a
    // layout in millimetres is one: positions on a drawing are not sizes.
    const arranged = idx.arrangements.get(scope);
    if (arranged?.measured && !idx.harnesses.has(scope))
      return {provider: "panel", availability: arranged.unplaced?.length ? "partial" : "ready",
        label: "Panel layout · to scale", provenance: arranged.source || "Authored layout", arranged, idx};
    const loom = PF.loom(idx, scope);
    if (loom) {
      const routed = loom.sections.length || loom.points.some(point => point.kind === "branch") ||
        instance.aspects?.assembly?.kind === "harness";
      const placed = loom.points.filter(point => point.kind === "placement");
      const unplaced = [];
      const omitted = parent => {
        for (const child of idx.design.instances.filter(one => one.parent === parent)) {
          if (placed.some(point => PF.within(child.path, point.instance)) ||
              loom.routed.includes(child.path) || loom.unrouted.includes(child.path)) continue;
          // Placing one descendant does not place all its siblings. A placed
          // module, however, is one body whose contents stay inside it.
          if (placed.some(point => PF.within(point.instance, child.path))) omitted(child.path);
          else unplaced.push(child);
        }
      };
      omitted(scope);
      const partial = unplaced.length > 0 || (routed && loom.unrouted.length > 0);
      return {provider: routed ? "loom" : "placements", availability: partial ? "partial" : "ready",
        label: routed ? "Loom layout" : instance.aspects?.assembly?.kind === "cabinet" ? "Cabinet layout · component placements"
          : "Component placements", provenance: loom.source || "Authored Layout", loom, unplaced, idx};
    }
    const representation = PF.views(idx, scope).find(one => !one.missing);
    if (instance.kind === "component" && representation)
      return {provider: "component", availability: "ready", label: representation.label,
        provenance: representation.source || "Authored component representation", representation, idx};
    // Component faces and electrical edges do not establish board geometry.
    if (instance.aspects?.assembly?.kind === "board")
      return {provider: "none", availability: "unavailable", label: "Board layout not available",
        reason: "Board layout not available. No board placement, pad, track, or layer mapping has been imported."};
    // A cable is what runs between places and is not one itself: it has no
    // layout to open, and what it is made of is in its schematic.
    if (PF.carries(idx, scope))
      return {provider: "none", availability: "unavailable", label: "No layout of its own",
        reason: `${localName(scope)} is conducting material and nothing else; its conductors are in its schematic.`};
    // What physically stands here and what runs between it. A scope with
    // nothing to connect has no interconnections to show.
    const plan = PF.interconnect(ctx.merged, scope);
    if (plan.carriers.length || plan.bodies.some(body => body.access.length)) {
      // A boundary nobody declared is a gap in the record, not a reason to
      // leave the equipment out: it is drawn, and the gap is counted.
      const undeclared = plan.carriers.some(carrier => carrier.ends.some(end => !end.access));
      return {provider: "interconnections", availability: undeclared ? "partial" : "ready",
        label: "System interconnections · schematic arrangement", plan};
    }
    // With nothing to draw, words are the only channel left. They say what is
    // missing and stop there.
    return {provider: "none", availability: "unavailable", label: "No layout recorded",
      reason: plan.bodies.length
        ? `No layout is authored for ${localName(scope)}, and nothing it contains declares how it is connected or reached from outside.`
        : `No layout is authored for ${localName(scope)}.`};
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
    if (chosen.provider === "panel") return PFPanel.render(ctx, ticket, chosen);
    if (["loom", "placements", "component"].includes(chosen.provider)) return PFLoom.render(ctx, ticket, chosen);
    if (chosen.provider === "interconnections") return interconnections(ctx, ticket, chosen);
    // An absent layout is one fact about this scope, not a reason to send the
    // reader somewhere else: Schematic is offered, never substituted.
    PFUI.$("canvas").replaceChildren();
    PFUI.$("canvas").setAttribute("aria-label", `Layout of ${ctx.scope}`);
    ctx.empty(chosen.reason, [{label: "Open Schematic", action: () => ctx.setView("schematic")}]);
    ctx.notice([]);
    ctx.setLayout({width: 400, height: 250});
    ctx.status("");
    ctx.finish(ticket, {view: "layout", provider: chosen.provider, availability: chosen.availability});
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
    const graph = {id: "layout", layoutOptions: {"elk.algorithm": "layered",
      "elk.direction": "RIGHT", "elk.spacing.nodeNode": "80",
      "elk.layered.spacing.nodeNodeBetweenLayers": "190", "elk.edgeRouting": "ORTHOGONAL",
      "elk.spacing.edgeNode": "34", "elk.spacing.edgeEdge": "22",
      "elk.layered.spacing.edgeNodeBetweenLayers": "44",
      "elk.layered.spacing.edgeEdgeBetweenLayers": "22",
      "elk.edgeLabels.placement": "CENTER", "elk.spacing.edgeLabel": "10",
      "elk.padding": "[top=48,left=48,bottom=48,right=48]"},
      children: [], edges: []};
    const bodyOf = new Map(plan.bodies.map(body => [body.id, body]));
    const landingsOf = access => (plan.facing.get(access.id) || []).filter(item => !item.own);
    // Two connectors drawn face to face only where the graph derived that they
    // mate; two declared connectors sharing nets are not, on their own, a pair.
    const paired = (access, end) => PF.mated(ctx.merged, access, end.access);
    const clearance = access => landingsOf(access).some(({end}) => !paired(access, end)) ? GAP : 0;
    // Two bodies plugged straight into each other are one thing to arrange:
    // a single node holding both boxes side by side, one plug's length apart,
    // so their mated halves meet at a wall exactly as a carrier's plug meets a
    // receptacle. Their joined boundaries take the first rows on the facing
    // walls, in the same order on both, and everything else they expose goes
    // on their outer walls.
    const {pairs, joined, unjoined} = pairUp(plan, landingsOf);
    const pairOf = new Map(pairs.flatMap(pair => pair.bodies.map(id => [id, pair])));
    const rowsOf = new Map(plan.bodies.map(body => [body.id, [
      ...body.access.filter(one => joined.has(one.id)).sort((a, b) => joined.get(a.id).row - joined.get(b.id).row),
      ...body.access.filter(one => !joined.has(one.id))]]));
    const portFor = one => ({id: `access:${one.id}`, width: TAB + clearance(one), height: TAB,
      labels: landingsOf(one).filter(({end}) => end.access).map(({end}) => {
        const text = accessCaption(end.access, true);
        return {id: `access-label:${end.access.id}`, text, width: text.length * 6.8, height: 14};
      })});
    const portOptions = {"elk.portConstraints": "FREE", "elk.spacing.portPort": String(ROW),
      "elk.portLabels.placement": "OUTSIDE"};
    for (const body of plan.bodies) {
      const identity = PF.identity(body.instance);
      const lines = [localName(body.id), identity.type];
      const width = Math.max(190, ...lines.map(line => line.length * 8 + 28),
        ...body.access.map(one => label(one).length * 6.2 + 40));
      const height = Math.max(74, HEADER + body.access.length * ROW + 10);
      body.width = width; body.height = height;
      if (pairOf.has(body.id)) continue;
      graph.children.push({id: body.id, width, height, layoutOptions: {...portOptions},
        ports: rowsOf.get(body.id).map(portFor)});
    }
    for (const pair of pairs) {
      const [a, b] = pair.bodies.map(id => bodyOf.get(id));
      graph.children.push({id: pair.id, width: a.width + TAB + b.width, height: Math.max(a.height, b.height),
        layoutOptions: {...portOptions}, ports: [a, b].flatMap(body =>
          rowsOf.get(body.id).filter(one => !joined.has(one.id)).map(portFor))});
    }
    // Each run the carrier's own conductors make between two of its ends is one
    // route. A branched harness is several runs of one harness, not a thing
    // needing a body of its own: it is the connection, so it is drawn as one.
    for (const carrier of plan.carriers) {
      const endOf = new Map(carrier.ends.map(end => [end.id, end]));
      // An end landed on nothing still has to be somewhere, so it gets a mark
      // of its own. That is an end the design declares, not an invented hub.
      for (const end of carrier.ends.filter(one => !one.at))
        graph.children.push({id: `open:${end.id}`, width: 12, height: 12,
          layoutOptions: {"elk.portConstraints": "FREE",
            "elk.nodeLabels.placement": "OUTSIDE V_BOTTOM H_CENTER", "elk.spacing.labelNode": "8"},
          labels: [openCaption(end)]});
      // Only where the carrier leaves three or more ends common does the sheet
      // need a point for them to meet. Choosing two of them to run a route
      // between would state an order the design does not.
      if (carrier.common)
        graph.children.push({id: `branch:${carrier.id}`, width: BRANCH * 2, height: BRANCH * 2,
          layoutOptions: {"elk.portConstraints": "FREE"},
          ports: carrier.ends.map(end => ({id: `hub:${end.id}`, width: 6, height: 6}))});
      carrier.runs.forEach((run, n) => {
        const ends = run.ends.map(id => endOf.get(id)).filter(Boolean);
        if (ends.length < 2) return;
        if (ends.length === 2) {
          graph.edges.push({id: `route:${carrier.id}#${n}`, carrier, run,
            labels: [caption(carrier)],
            sources: [endpointId(ends[0])], targets: [endpointId(ends[1])]});
          return;
        }
        for (const end of ends) graph.edges.push({id: `route:${carrier.id}#${n}:${end.id}`,
          carrier, run, sources: [`hub:${end.id}`], targets: [endpointId(end)]});
      });
    }
    // ELK mutates its input, including edge sections. Each pass needs a fresh
    // graph so the second routing cannot retain bends from the first.
    // Let routing choose the side, then reserve the header and one row per
    // exposed part. Fixed positions keep connector labels out of box titles.
    const sided = await elk.layout(structuredClone(graph)).catch(error => ({error}));
    if (ctx.stale(ticket)) return;
    if (!sided.error) for (const node of graph.children.filter(one => bodyOf.has(one.id) && one.ports.length)) {
      const arranged = sided.children.find(one => one.id === node.id);
      node.layoutOptions["elk.portConstraints"] = "FIXED_POS";
      node.ports.forEach((port, index) => {
        const previous = arranged.ports.find(one => one.id === port.id);
        port.x = previous.x > node.width / 2 ? node.width : -port.width;
        port.y = HEADER + index * ROW;
      });
    }
    // A pair turns whichever way leaves more of each body's other boundaries
    // on the side the routing wanted them; its joined face is then fixed.
    if (!sided.error) for (const pair of pairs) {
      const node = graph.children.find(one => one.id === pair.id);
      const arranged = sided.children.find(one => one.id === pair.id);
      const east = id => arranged.ports.find(one => one.id === id).x > arranged.width / 2;
      const lean = pair.bodies.reduce((sum, body, side) => sum + rowsOf.get(body)
        .filter(one => !joined.has(one.id)).reduce((votes, one) =>
          votes + (east(`access:${one.id}`) === (side === 1) ? 1 : -1), 0), 0);
      if (lean < 0) pair.bodies.reverse();
      node.layoutOptions["elk.portConstraints"] = "FIXED_POS";
      for (const port of node.ports) {
        const body = pair.bodies.find(id => rowsOf.get(id).some(one => `access:${one.id}` === port.id));
        port.x = body === pair.bodies[0] ? -port.width : node.width;
        port.y = HEADER + rowsOf.get(body).findIndex(one => `access:${one.id}` === port.id) * ROW;
      }
    }
    const laid = sided.error ? sided : await elk.layout(structuredClone(graph)).catch(error => ({error}));
    if (ctx.stale(ticket)) return;
    if (laid.error) {
      ctx.status(`Layout failed: ${laid.error.message || laid.error}`);
      ctx.finish(ticket, {view: "layout", provider: "interconnections", availability: "error"});
      return;
    }
    canvas.replaceChildren();
    canvas.setAttribute("aria-label", `System interconnections of ${ctx.scope}`);
    const placed = new Map(laid.children.map(node => [node.id, node]));
    // Each body of a pair is drawn as any other body is, from its own box and
    // its own ports; only where it stands was decided together.
    for (const pair of pairs) {
      const node = placed.get(pair.id);
      if (!node) continue;
      let x = node.x;
      pair.bodies.forEach((id, side) => {
        const body = bodyOf.get(id);
        const ports = rowsOf.get(id).map((one, index) => {
          if (joined.has(one.id)) return {id: `access:${one.id}`, x: side ? -TAB : body.width,
            y: HEADER + index * ROW, width: TAB, height: TAB};
          const port = node.ports.find(item => item.id === `access:${one.id}`);
          return {...port, x: side ? body.width : -port.width};
        });
        placed.set(id, {id, x, y: node.y, width: body.width, height: body.height, ports});
        x += body.width + TAB;
      });
    }
    let quietened = 0;

    // Routes first, so the hardware they run between sits on top of them.
    for (const edge of laid.edges || []) {
      const {carrier, run} = graph.edges.find(one => one.id === edge.id);
      // A bundle bends on a wider arc than a single conductor, as it does in
      // the cabinet: the radius follows the weight of what is being bent.
      const d = (edge.sections || []).map(section => PFUI.roundedPath(
        [section.startPoint, ...(section.bendPoints || []), section.endPoint], 14)).join(" ");
      if (!d) continue;
      const domains = carrierDomains(ctx, carrier);
      const quiet = domains.size > 0 && ![...domains].some(domain => ctx.domains.has(domain));
      // Only the members this end actually carries count as followed. A trunk
      // that carries none of them is not on the potential being traced.
      const followed = !quiet && carries(ctx, run);
      const state = ctx.mark("instances", carrier.id);
      const chosen = ctx.selected.kind === "instances" && ctx.selected.id === carrier.id;
      const made = material(ctx, carrier);
      const group = svg("g", {"data-carrier": carrier.id, "data-route": edge.id,
        "data-carrier-material": made || "mixed",
        class: `carrier ${carrier.kind} ${made} ${state} ${quiet ? "quiet" : ""} ${followed ? "carrying" : ""}` +
          (chosen ? " selected" : "") + (followed || chosen ? " on-trace" : "")});
      group.append(svg("path", {d, class: "carrier-casing"}), svg("path", {d, class: "carrier-fill"}));
      const hit = svg("path", {d, class: "carrier-hit"});
      // Safe as the first click of a double-click: a carrier that carries the
      // focus is already part of it, so choosing it says which assembly it is
      // and leaves the potential being followed exactly where it was.
      activate(hit, () => ctx.select("instances", carrier.id));
      hit.dataset.open = carrier.id;
      hit.setAttribute("aria-label", `${carrier.id} · ${runLabel(carrier)}`);
      group.append(hit, svg("title", {}, `${carrier.id}\n${runLabel(carrier)}`));
      const placedLabel = (edge.labels || [])[0];
      if (placedLabel) {
        const text = svg("text", {x: placedLabel.x + placedLabel.width / 2,
          y: placedLabel.y + placedLabel.height - 3, "text-anchor": "middle",
          class: "carrier-label"}, placedLabel.text);
        text.addEventListener("click", () => ctx.select("instances", carrier.id));
        text.dataset.open = carrier.id;
        group.appendChild(text);
      }
      canvas.appendChild(group);
    }

    for (const carrier of plan.carriers.filter(one => one.common)) {
      const node = placed.get(`branch:${carrier.id}`);
      if (!node) continue;
      const selected = ctx.selected.kind === "instances" && ctx.selected.id === carrier.id;
      const x = node.x + node.width / 2, y = node.y + node.height / 2;
      const group = svg("g", {"data-carrier-branch": carrier.id,
        class: `carrier-branch-point ${carrier.kind} ${material(ctx, carrier)} ` +
          `${ctx.mark("instances", carrier.id)} ${selected ? "selected on-trace" : ""}`});
      // A ring, never a filled dot: the ends meet here on the sheet, and their
      // meeting joins nothing. Where the bundle really divides is inside it.
      const ring = svg("circle", {cx: x, cy: y, r: BRANCH, class: "carrier-branch"});
      activate(ring, () => ctx.select("instances", carrier.id));
      ring.dataset.open = carrier.id;
      ring.setAttribute("aria-label", `${carrier.id} · ${PF.identity(carrier.instance).type}`);
      group.append(ring, svg("title", {},
        `${carrier.id}\n${carrier.ends.length} ends left common by this carrier`));
      canvas.appendChild(group);
    }
    // An end landed on nothing: the carrier has it, so the drawing shows it
    // with its recorded hardware, or a plain lead end if no housing is recorded.
    let loose = 0;
    for (const carrier of plan.carriers) for (const end of carrier.ends.filter(one => !one.at)) {
      const node = placed.get(`open:${end.id}`);
      if (!node) continue;
      loose += 1;
      const x = node.x + node.width / 2, y = node.y + node.height / 2;
      const name = end.access ? PF.boundaryName(end.access) : end.io;
      const onFocus = end.access?.contacts.some(contact => contact.port && ctx.highlight.ports.has(contact.port));
      const group = svg("g", {"data-open-end": end.id,
        class: `carrier-open-end ${onFocus ? "on-trace" : ""}`});
      const ring = svg("g", {class: "carrier-free-end"});
      ring.append(svg("rect", {x: x - 10, y: y - 10, width: 20, height: 20, class: "boundary-hit"}),
        ...mark(end.access?.kind || "leads", x - TAB / 2, y));
      activate(ring, () => end.access ? ctx.selectBoundary(end.access.id) : ctx.select("instances", carrier.id));
      if (end.access?.owners.length === 1)
        ring.dataset.open = end.access.owners[0];
      ring.setAttribute("aria-label", `${carrier.id} · ${name} · landed on nothing`);
      group.append(ring, svg("title", {}, `${carrier.id} · ${name}`));
      const caption = (node.labels || [])[0];
      if (caption) group.appendChild(svg("text", {x: node.x + caption.x + caption.width / 2,
        y: node.y + caption.y + caption.height - 2, "text-anchor": "middle", class: "boundary-label"},
        caption.text));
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
      const group = svg("g", {"data-equipment": body.id, transform: `translate(${node.x},${node.y})`,
        class: followed || selected ? "on-trace" : ""});
      const shape = svg("rect", {x: 0, y: 0, width: node.width, height: node.height, rx: 5,
        class: `box ${body.instance.aspects?.assembly ? "assembly" : ""} ${ctx.mark("instances", body.id)}` +
          ` ${followed ? "highlight" : ""} ${selected ? "selected" : ""}`});
      activate(shape, () => ctx.select("instances", body.id));
      shape.setAttribute("aria-label", `${body.id} · ${identity.type}`);
      if (body.instance.kind === "module") shape.dataset.open = body.id;
      group.append(shape,
        svg("text", {x: 14, y: 26, class: "node-title"}, short(localName(body.id), 22)),
        svg("text", {x: 14, y: 41, class: "node-subtitle"}, short(identity.type, 26)));
      for (const one of body.access) {
        const port = (node.ports || []).find(item => item.id === `access:${one.id}`);
        if (!port) continue;
        const east = port.x > node.width / 2;
        const wall = east ? node.width : 0, direction = east ? 1 : -1;
        const y = port.y + TAB / 2;
        // `from` is where the caption is measured from: the mark itself, except
        // for a plug standing out of its own wall, whose name stays inside.
        const drawAccess = (access, x, atY, {outside = false, flange = outside ? -direction : 0,
          from = x, mate = null} = {}) => {
          const domains = accessDomains(ctx, access);
          const quiet = domains.size > 0 && ![...domains].some(domain => ctx.domains.has(domain));
          if (quiet) quietened += 1;
          const carrying = access.contacts.some(contact => contact.port && ctx.highlight.ports.has(contact.port));
          const hardware = access.owners.length === 1 ? access.owners[0] : null;
          const selected = ctx.selected.kind === "boundary" && ctx.selected.id === access.id ||
            hardware && ctx.selected.kind === "instances" && ctx.selected.id === hardware;
          const point = svg("g", {"data-boundary": access.id, "data-access-kind": access.kind,
            "data-access-side": outside ? "carrier" : "equipment",
            ...(hardware ? {"data-component": hardware} : {}), ...(mate ? {"data-mate": mate} : {}),
            class: `boundary-access ${quiet ? "quiet" : ""} ${carrying ? "carrying" : ""} ${selected ? "selected" : ""}`});
          const text = accessCaption(access, outside);
          const arrangedLabel = outside && port.labels?.find(label => label.id === `access-label:${access.id}`);
          const textX = arrangedLabel ? port.x + arrangedLabel.x : from + (outside ? direction : -direction) * TAB;
          const textY = arrangedLabel ? port.y + arrangedLabel.y + arrangedLabel.height - 3 : atY - 10;
          const toward = outside ? direction : -direction;
          const reach = text.length * 6.2 + TAB * 2;
          point.append(svg("rect", {x: Math.min(x, from) - (toward > 0 ? TAB / 2 : reach), y: atY - 24,
              width: Math.abs(x - from) + reach + TAB / 2, height: 34, class: "boundary-hit"}),
            ...mark(access.kind, x - TAB / 2, atY, flange),
            svg("text", {x: textX, y: textY,
              "text-anchor": arrangedLabel || toward > 0 ? "start" : "end", class: "boundary-label"}, text));
          if (arrangedLabel) point.appendChild(svg("rect", {x: textX, y: textY - 12,
            width: arrangedLabel.width, height: arrangedLabel.height, class: "boundary-hit"}));
          activate(point, () => ctx.selectBoundary(access.id));
          if (hardware) point.dataset.open = hardware;
          point.setAttribute("aria-label", hardware || `${access.scope} · ${PF.boundaryName(access)}`);
          point.appendChild(svg("title", {}, hardware || `${access.scope} · ${PF.boundaryName(access)}`));
          group.appendChild(point);
        };
        // The enclosure owns the inner half; each carrier owns its outer half.
        // Separate targets expose both parts without inventing mating evidence.
        const insideX = wall - direction * TAB / 2;
        // Half of a pair plugged straight into the next body. The receptacle
        // sits inside its wall as every body's half does; the plug stands out
        // of its own wall across the gap, flange home against the receptacle,
        // the way a carrier's plug is drawn. With no plug stated it is a plain
        // housing meeting the other, and claims no gender.
        const join = joined.get(one.id);
        if (join) {
          if (join.outside) drawAccess(one, wall + direction * TAB / 2, y,
            {flange: join.plug ? direction : 0, from: insideX, mate: join.mate.id});
          else drawAccess(one, insideX, y, {mate: join.mate.id});
          continue;
        }
        drawAccess(one, insideX, y);
        const landings = landingsOf(one);
        const gap = clearance(one);
        if (gap) {
          const carrying = one.contacts.some(contact => contact.port && ctx.highlight.ports.has(contact.port));
          group.appendChild(svg("path", {d: `M ${wall} ${y} L ${wall + direction * gap} ${y}`,
            class: `boundary-detail boundary-unresolved ${carrying ? "carrying" : ""}`,
            "data-attachment": one.id}));
        }
        const declared = landings.filter(({end}) => end.access);
        declared.forEach(({end}, index) => {
          const outsideX = wall + direction * (gap + TAB / 2);
          const outsideY = y + (index - (declared.length - 1) / 2) * ROW;
          if (outsideY !== y) group.appendChild(svg("path", {
            d: `M ${wall} ${y} L ${wall + direction * gap} ${y} L ${wall + direction * gap} ${outsideY}`,
            class: "boundary-detail boundary-unresolved"}));
          drawAccess(end.access, outsideX, outsideY, {outside: true});
        });
        if (gap && !declared.length) group.appendChild(svg("path", {
          d: `M ${wall + direction * gap} ${y} L ${wall + direction * (gap + TAB)} ${y}`,
          class: "boundary-detail boundary-unresolved"}));
      }
      canvas.appendChild(group);
    }
    ctx.setLayout({width: Math.max(laid.width || 0, 400), height: Math.max(laid.height || 0, 250)});

    const notices = [];
    if (quietened) notices.push(`${quietened} access points are in a hidden domain`);
    // A body plugged into several others needs an arrangement no example has
    // shown yet. Leaving those mates off without a word would read as none.
    if (unjoined) notices.push(`${unjoined} ${unjoined === 1 ? "mate" : "mates"} between equipment here not drawn: ` +
      "a body plugged into several others is not arranged yet");
    ctx.notice(notices.join(" · "));
    ctx.status("");
    ctx.finish(ticket, {view: "layout", provider: "interconnections",
      availability: chosen.availability, carriers: String(plan.carriers.length),
      mates: String(joined.size / 2),
      boundaries: String(canvas.querySelectorAll("[data-boundary]").length)});
  }
  // Which derived mates between two bodies here are drawn joined, and how.
  // Only a pair whose bodies mate with nothing else on the sheet is joined: a
  // body plugged into several others would need them arranged around it, and
  // no example shows that yet. A housing a carrier also lands on, or one in
  // two mates, is not one face of a pair either.
  function pairUp(plan, landingsOf) {
    const partners = new Map();
    for (const mate of plan.mates) for (const [one, other] of [mate.ends, [...mate.ends].reverse()]) {
      if (!partners.has(one.body)) partners.set(one.body, new Set());
      partners.get(one.body).add(other.body);
    }
    const pairs = new Map(), joined = new Map();
    let unjoined = 0;
    for (const mate of plan.mates) {
      const alone = mate.ends.every(end => partners.get(end.body).size === 1);
      const free = mate.ends.every(end => !landingsOf(end.access).length && !joined.has(end.access.id));
      if (!alone || !free) { unjoined += 1; continue; }
      const id = `pair:${mate.ends.map(end => end.body).sort().join("+")}`;
      if (!pairs.has(id)) pairs.set(id, {id, bodies: mate.ends.map(end => end.body), mates: []});
      const pair = pairs.get(id);
      // The plug is the half that stands out across the gap. Where neither or
      // both housings say they are one, the second stands out, drawn plain.
      const plugs = mate.ends.filter(end => end.role === "plug");
      const out = plugs.length === 1 ? plugs[0] : mate.ends[1];
      for (const end of mate.ends) joined.set(end.access.id,
        {mate, row: pair.mates.length, outside: end === out, plug: plugs.length === 1 && end === out});
      pair.mates.push(mate);
    }
    return {pairs: [...pairs.values()], joined, unjoined};
  }
  const endpointId = end => end.atAccess ? `access:${end.atAccess}` : end.at || `open:${end.id}`;
  // A run names its carrier. The layouter is told the caption's size
  // so it keeps that room clear
  // instead of printing over a body.
  function caption(carrier) {
    const text = short(`${localName(carrier.id)} · ${runLabel(carrier)}`, 46);
    return {id: `caption:${carrier.id}`, text, width: text.length * 5.9, height: 13};
  }
  // An end is named the way every other access is named. That nothing is landed
  // on it is drawn — an open mark rather than a contact — and read from the key.
  function openCaption(end) {
    const text = short(end.access ? label(end.access) : end.io, 46);
    return {id: `caption:${end.id}`, text, width: text.length * 5.9, height: 13};
  }
  function accessCaption(access, outside = false) {
    const name = access.endpoint ? (access.endpoint.instance === access.scope
      ? access.endpoint.name : localName(access.endpoint.instance)) : PF.boundaryName(access);
    return short(outside ? `${localName(access.scope)}/${name}` : name, 34);
  }
  const label = access => `${PF.boundaryName(access)} · ${PF.accessKind(access.kind).toLowerCase()}`;
  // The hardware kind is enough context beside the carrier name.
  const runLabel = carrier => PF.identity(carrier.instance).type;
  // What a carrier is made of, read from the nets its own conductors sit on
  // rather than from its name or its part number. A run that carries nothing
  // but fluid lines is a pipe; one that carries nothing but conductors is
  // wiring; one that carries both is neither, and says so by taking no
  // material at all. The kind it was already classified as — harness or
  // cable — says how much it carries, which is a separate question.
  const material = (ctx, carrier) => {
    const domains = carrierDomains(ctx, carrier);
    if (domains.size !== 1) return "";
    return domains.has("fluidic") ? "pipe" : "wiring";
  };
  const carrierDomains = (ctx, carrier) => {
    const domains = new Set();
    for (const net of carrier.members.nets) {
      const domain = ctx.merged.nets.get(net)?.domain;
      if (domain) domains.add(domain);
    }
    return domains;
  };
  // Whether the followed potential runs through this particular run. Each run
  // answers for itself, so returning to a parent scope highlights the branches
  // that actually carry what is followed and leaves the others alone.
  function carries(ctx, run) {
    if ([...ctx.highlight.ports].some(id => run.ports.has(id))) return true;
    return [...ctx.highlight.nets].some(id => run.nets.has(id));
  }

  // Each kind of access gets its own mark, so a connector is not read as a set
  // of terminals. These distinguish what was recorded; none of them claims that
  // two halves mate. Where two meet, it is the derived mate that put them there.
  //
  // A carrier's connector is the plug it is, seen from the side as the loom
  // draws it: a pale shell with its dark flange pushed home against the
  // equipment's square. `wall` is the side the wall is on, or 0 for a mark
  // that is not a carrier's.
  function mark(kind, x, y, wall = 0) {
    const half = TAB / 2;
    if (kind === "connector" && wall)
      return [svg("rect", {x, y: y - half, width: TAB, height: TAB, rx: 3.5, class: "boundary-mark plug"}),
        svg("rect", {x: wall > 0 ? x + TAB - 4 : x, y: y - half + 1.5, width: 4, height: TAB - 3, rx: 1, class: "plug-flange"})];
    if (kind === "connector" || kind === "pads")
      return [svg("rect", {x, y: y - half, width: TAB, height: TAB, class: "boundary-mark"})];
    if (kind === "terminals" || kind === "entry")
      return [svg("rect", {x, y: y - half, width: TAB, height: TAB, class: "boundary-mark"}),
        svg("path", {d: `M ${x + half} ${y - half} L ${x + half} ${y + half}`, class: "boundary-detail"})];
    if (kind === "leads")
      return [svg("path", {d: `M ${x} ${y} L ${x + TAB} ${y}`, class: "boundary-mark exposed-leads"})];
    if (kind === "port")
      return [svg("circle", {cx: x + half, cy: y, r: half, class: "boundary-mark"})];
    return [svg("path", {d: `M ${x} ${y - half} L ${x + TAB} ${y} L ${x} ${y + half} Z`, class: "boundary-mark"})];
  }

  return {capability, render, accessDomains, material, pairUp};
})();
if (typeof module !== "undefined") module.exports = PFLayout;
