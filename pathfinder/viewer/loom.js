/* The loom sheet: where the harness physically runs.
 *
 * A run of harness is neither a wire nor a net, so it is drawn as neither: an
 * envelope, hollow and heavy, is the bundle itself. A conductor appears inside
 * one only when it is being followed, in its own physical colour, through the
 * sections it actually runs through — the drawing exposes a wire rather than
 * filling the loom with every wire at once.
 *
 * Placement-only assemblies use the same sheet without harness sections.
 * The coordinates come from the authored layout and are not measured. Every
 * dimension shown is the authored length of a section, and no length is ever
 * read back out of the drawing.
 */
const PFLoom = (() => {
  const {svg, activate, short, localName, quantity} = PFUI;
  const MARGIN = 120, BAND = 11;
  // How much sheet a placed body would like: room for its name, and for its
  // face where the component has one. None of these is a dimension of a part,
  // and nothing reads one back out of the drawing.
  const BODY = {width: 124, face: 146, inner: 110, plain: 44,
    clear: 8, minWidth: 34, minHeight: 22, spread: 8};
  const TITLE = 7.8, SUBTITLE = 6.1;

  // The face a placement shows: its own, or the one component inside a wrapper
  // that has one. A wrapper keeps that component's real port IDs, so selection
  // and tracing reach the same contacts they always did.
  function faceOf(merged, instance) {
    let facePath = instance;
    let representation = PF.views(merged, facePath).find(one => !one.missing);
    if (!representation) {
      const faces = merged.design.instances.filter(one => one.path !== instance &&
        PF.within(one.path, instance)).flatMap(one => {
          const face = PF.views(merged, one.path).find(view => !view.missing);
          return face ? [{path: one.path, face}] : [];
        });
      if (faces.length === 1) { facePath = faces[0].path; representation = faces[0].face; }
    }
    return {facePath, representation};
  }

  // A placement says where a body stands, never how large it is, so the sheet
  // has to answer that itself. Drawn at the size its name and face want, a
  // body covers its neighbour wherever the arrangement is authored at rail
  // pitch — and a drawing that hides what it places is worse than one that
  // draws it small. So every body is measured against the room its neighbours
  // leave it, and gives up the axis where relief is cheapest. Nothing moves:
  // the coordinates are the authored arrangement, and that is what is drawn.
  function fit(bodies, spread) {
    const room = bodies.map(body => ({body, sx: 1, sy: 1}));
    const span = (a, b, axis) => (a.body.extent[axis] + b.body.extent[axis]) / 2;
    for (let i = 0; i < room.length; i++) for (let j = i + 1; j < room.length; j++) {
      const a = room[i], b = room[j];
      const apart = [0, 1].map(axis =>
        Math.abs(a.body.point.at[axis] - b.body.point.at[axis]) * spread);
      // Clearing on either axis is enough; two bodies side by side on a rail
      // are not overlapping because they share a row.
      if (apart.some((distance, axis) => distance >= span(a, b, axis) + BODY.clear)) continue;
      const relief = apart.map((distance, axis) =>
        Math.max(0, distance - BODY.clear) / span(a, b, axis));
      const axis = relief[0] >= relief[1] ? 0 : 1, key = axis ? "sy" : "sx";
      a[key] = Math.min(a[key], relief[axis]); b[key] = Math.min(b[key], relief[axis]);
    }
    return room;
  }

  // Bodies at the size this arrangement leaves them. Where the authored pitch
  // is tighter than the smallest body a reader could still name, the whole
  // coordinate space is spread until it fits — one factor for every placement,
  // which moves none of them relative to any other.
  function sized(merged, points) {
    const bodies = points.filter(point => point.kind === "placement").map(point => {
      const {facePath, representation} = faceOf(merged, point.instance);
      const natural = [BODY.width, representation
        ? (facePath === point.instance ? BODY.face : BODY.inner) : BODY.plain];
      const turn = (point.rotation || 0) * Math.PI / 180;
      const [across, along] = [Math.abs(Math.cos(turn)), Math.abs(Math.sin(turn))];
      return {point, facePath, representation, natural, size: natural,
        extent: [natural[0] * across + natural[1] * along, natural[0] * along + natural[1] * across]};
    });
    let spread = 1, room = fit(bodies, spread);
    const shortfall = Math.max(1, ...room.map(({body, sx, sy}) => Math.max(
      BODY.minWidth / (body.natural[0] * sx), BODY.minHeight / (body.natural[1] * sy))));
    // Two bodies authored at one point cannot be spread apart; they are drawn
    // at the smallest readable size and the layout says what it says.
    if (shortfall > 1) { spread = Math.min(shortfall, BODY.spread); room = fit(bodies, spread); }
    for (const {body, sx, sy} of room)
      body.size = [Math.max(BODY.minWidth, body.natural[0] * sx),
        Math.max(BODY.minHeight, body.natural[1] * sy)];
    return {bodies: new Map(bodies.map(body => [body.point, body])), spread};
  }

  // Called by the Assembly dispatch with the capability it already resolved, so
  // the sheet never has to decide whether it is the right drawing for a scope.
  function render(ctx, ticket, capability) {
    const canvas = PFUI.$("canvas"), merged = capability.idx, scope = ctx.scope;
    const provider = capability.provider;
    const loom = capability.loom || {points: [{kind: "placement", instance: scope, at: [0, 0]}],
      bounds: {minX: 0, maxX: 0, minY: 0, maxY: 0}, sections: [], routed: [], unrouted: [], layout: {}};
    const traced = ctx.highlight.snapshot === "previous" ? ctx.old : ctx.current;
    const sameSnapshot = traced === merged;
    const focusedPort = canvas.contains(document.activeElement) ? document.activeElement.dataset.portId : null;
    canvas.replaceChildren();
    canvas.setAttribute("aria-label", `${capability.label} of ${scope}`);
    ctx.empty("");
    const {bounds} = loom;
    const {bodies, spread} = sized(merged, loom.points);
    const width = (bounds.maxX - bounds.minX) * spread + 2 * MARGIN;
    const height = (bounds.maxY - bounds.minY) * spread + 2 * MARGIN;
    const at = point => [(point.at[0] - bounds.minX) * spread + MARGIN,
      (point.at[1] - bounds.minY) * spread + MARGIN];
    ctx.setLayout({width: Math.max(width, 400), height: Math.max(height, 250)});

    // Sections first, so the hardware they run between sits on top of them.
    let hiddenConductors = 0;
    for (const section of loom.sections) {
      if (!section.from || !section.to) continue;
      const [x1, y1] = at(section.from), [x2, y2] = at(section.to);
      const d = `M ${x1} ${y1} L ${x2} ${y2}`;
      const length = Math.hypot(x2 - x1, y2 - y1) || 1;
      const normal = [-(y2 - y1) / length, (x2 - x1) / length];
      const chosen = ctx.selected.kind === "section" && ctx.selected.id === section.id;
      // A disabled domain quietens its overlay; the bundle it runs inside is
      // physical and stays exactly where it is drawn.
      const carried = section.conductors.filter(({segment}) => sameSnapshot && ctx.highlight.segments.has(segment.id));
      const followed = carried.filter(({segment}) => ctx.domains.has(merged.nets.get(segment.a)?.domain));
      hiddenConductors += carried.length - followed.length;
      const group = svg("g", {"data-section": section.id, "data-carries": (section.carries || []).join(" "),
        class: followed.length || chosen ? "on-trace" : ""});
      group.append(svg("path", {d, class: `route-casing ${chosen ? "selected" : ""} ${followed.length ? "carrying" : ""}`}),
        svg("path", {d, class: "route-fill"}));
      // Only the followed conductors are exposed, spread across the width of
      // the bundle they run inside. They keep their own colour: a route does
      // not recolour a wire, it only says where the wire goes.
      followed.forEach(({owner, segment}, i) => {
        const colour = PF.wireColour(segment.attrs?.colour);
        const offset = (i - (followed.length - 1) / 2) * (BAND / Math.max(followed.length, 1));
        const [dx, dy] = [normal[0] * offset, normal[1] * offset];
        const path = `M ${x1 + dx} ${y1 + dy} L ${x2 + dx} ${y2 + dy}`;
        // Inside the envelope conductors lie side by side on its fill, so each
        // keeps a casing: a black conductor has to stay visible against its
        // neighbours, and the casing is what carries contrast there.
        group.appendChild(svg("path", {d: path, class: "route-conductor-casing"}));
        const line = svg("path", {d: path, class: "route-conductor",
          style: `stroke:${colour.inks?.[0] || "var(--wire-unknown)"}`, "data-segment-id": segment.id});
        line.appendChild(svg("title", {}, `${localName(owner)} · ${colour.label}`));
        group.appendChild(line);
        (colour.inks || []).slice(1).forEach((stripe, n) => group.appendChild(svg("path", {d: path,
          class: "route-conductor route-stripe", style: `stroke:${stripe}`,
          "stroke-dasharray": "6 12", "stroke-dashoffset": -n * 9})));
      });
      // The clickable area is the band itself rather than its centre line: a
      // run of harness has width on the sheet, and a line has none to aim at.
      const [nx, ny] = [normal[0] * 14, normal[1] * 14];
      const band = `M ${x1 + nx} ${y1 + ny} L ${x2 + nx} ${y2 + ny} L ${x2 - nx} ${y2 - ny} L ${x1 - nx} ${y1 - ny} Z`;
      const hit = svg("path", {d: band, class: "route-hit",
        "aria-label": `Route ${section.id} · ${(section.carries || []).length} cables · ${section.length ? quantity(section.length) : "length not authored"}`});
      activate(hit, () => ctx.selectAspect({kind: "section", id: section.id, section}));
      group.appendChild(hit);
      const label = [section.id, section.label, section.length ? quantity(section.length) : "length not authored"]
        .filter(Boolean).join(" · ");
      const caption = svg("text", {x: (x1 + x2) / 2 + normal[0] * 32, y: (y1 + y2) / 2 + normal[1] * 32 - 4,
        "text-anchor": "middle", class: "route-label"}, short(label, 46));
      caption.addEventListener("click", () => ctx.selectAspect({kind: "section", id: section.id, section}));
      group.appendChild(caption);
      group.appendChild(svg("title", {}, `${section.id}\n${(section.carries || []).map(localName).join(", ") || "carries nothing"}`));
      canvas.appendChild(group);
    }

    for (const point of loom.points) {
      const [x, y] = at(point);
      if (point.kind === "branch") {
        const chosen = ctx.selected.kind === "branch" && ctx.selected.id === point.id;
        const group = svg("g", {"data-branch": point.id, class: chosen ? "on-trace" : ""});
        // A breakout is drawn as a ring, not a box and not a dot: it is a place
        // in the harness, and nothing about it joins one conductor to another.
        const ring = svg("circle", {cx: x, cy: y, r: 11, class: `route-branch ${chosen ? "selected" : ""}`});
        ring.appendChild(svg("title", {}, `${point.label || point.id}\nThe bundle divides here; the conductors do not.`));
        activate(ring, () => ctx.selectAspect({kind: "branch", id: point.id, point}));
        ring.setAttribute("aria-label", `Breakout ${point.label || point.id}`);
        group.append(ring, svg("text", {x, y: y + 27, "text-anchor": "middle", class: "route-point-label"},
          short(point.label || point.id, 24)));
        canvas.appendChild(group);
        continue;
      }
      const placed = merged.instances.get(point.instance);
      const identity = placed ? PF.identity(placed) : {type: "Missing"};
      const followed = [...ctx.highlight.ports].filter(id => {
        const port = (ctx.highlight.snapshot === "previous" ? ctx.old : ctx.current)?.ports.get(id);
        return sameSnapshot && port && ctx.domains.has(port.domain) && PF.within(port.instance, point.instance);
      }).length;
      const selected = ctx.selected.kind === "instances" && ctx.selected.id === point.instance;
      const body = bodies.get(point);
      const {facePath, representation} = body;
      const [w, h] = body.size;
      const group = svg("g", {"data-placed": point.instance,
        transform: `translate(${x},${y}) rotate(${point.rotation || 0})`,
        class: followed || selected ? "on-trace" : ""});
      const rect = svg("rect", {x: -w / 2, y: -h / 2, width: w, height: h, rx: 4,
        class: `box route-placement ${ctx.mark("instances", point.instance)} ${followed ? "highlight" : ""} ${selected ? "selected" : ""}`});
      activate(rect, () => ctx.select("instances", point.instance));
      rect.setAttribute("aria-label", `${point.instance} · ${identity.type}`);
      rect.addEventListener("dblclick", () => ctx.enter(point.instance));
      // A body squeezed by its neighbours gives up what it can spare, in the
      // order a reader can spare it: the face goes before the type, and the
      // type before the name. Whatever is kept is cut to the width it has, so
      // the lettering stays inside the body it names.
      const fits = (text, room, advance) => short(text, Math.max(3, Math.floor(room / advance)));
      group.append(rect, svg("text", {x: 0, y: -h / 2 + 16, "text-anchor": "middle", class: "node-title"},
        fits(localName(point.instance), w - 16, TITLE)));
      if (h >= BODY.plain - 4) group.appendChild(
        svg("text", {x: 0, y: -h / 2 + 31, "text-anchor": "middle", class: "node-subtitle"},
          fits(point.label || identity.type, w - 14, SUBTITLE)));
      group.appendChild(
        svg("title", {}, `${point.instance}\n${identity.type}${point.rotation ? `\nRotated ${point.rotation}°` : ""}`));
      if (representation && h >= 86 && w >= 56) {
        const face = svg("svg", {x: -w / 2 + 12, y: -h / 2 + 42, width: w - 24, height: h - 52,
          viewBox: `0 0 ${representation.width} ${representation.height}`,
          "aria-label": `${representation.label} of ${facePath}`, "data-representation": representation.id});
        PFInspector.drawPhysical(ctx, face, representation, facePath, {idx: merged, filterDomains: true});
        face.appendChild(svg("title", {}, representation.source || "Authored component representation"));
        group.appendChild(face);
      }
      canvas.appendChild(group);
    }

    // Only transient visibility conditions belong beside the drawing.
    const notices = [];
    if (!ctx.domains.size) notices.push("No connection domains selected; physical hardware remains visible.");
    const hiddenPorts = [...ctx.highlight.ports].filter(id => {
      const port = traced?.ports.get(id);
      return port && PF.within(port.instance, scope) && !ctx.domains.has(port.domain);
    }).length;
    if (provider !== "loom" && hiddenPorts)
      notices.push(`${hiddenPorts} followed contacts are in a hidden domain`);
    if (hiddenConductors) notices.push(
      `${hiddenConductors} followed conductors run through this loom in a hidden domain`);
    if (!sameSnapshot && ctx.highlight.ports.size)
      notices.push("The followed potential belongs to another snapshot; its overlay is not shown on this layout.");
    if (!loom.points.length) ctx.empty(capability.unplaced?.length
      ? "No component placements recorded in this layout."
      : "This authored layout contains no placements or routes.");
    ctx.notice(notices.join(" · "));
    ctx.status("");
    ctx.finish(ticket, {view: "assembly", provider, availability: capability.availability,
      sections: String(loom.sections.length)});
    if (focusedPort) canvas.querySelector(`.pin-region[data-port-id="${CSS.escape(focusedPort)}"]`)?.focus({preventScroll:true});
  }
  return {render};
})();
if (typeof module !== "undefined") module.exports = PFLoom;
