/* The loom sheet: where the harness physically runs.
 *
 * A run of harness is neither a wire nor a net, so it is drawn as neither: an
 * envelope, hollow and heavy, is the bundle itself. A conductor appears inside
 * one only when it is being followed, in its own physical colour, through the
 * sections it actually runs through — the drawing exposes a wire rather than
 * filling the loom with every wire at once.
 *
 * The coordinates come from the authored layout and are not measured. Every
 * dimension shown is the authored length of a section, and no length is ever
 * read back out of the drawing.
 */
const PFLoom = (() => {
  const {svg, activate, short, localName, quantity} = PFUI;
  const MARGIN = 120, BAND = 11;

  function render(ctx, ticket) {
    const canvas = PFUI.$("canvas"), merged = ctx.merged, scope = ctx.scope;
    const loom = PF.loom(merged, scope);
    const instance = merged.instances.get(scope);
    canvas.replaceChildren();
    PFUI.$("lens-notice").hidden = true;
    // The lens buttons belong to the schematic; a loom is not a lens on one.
    PFUI.$("show-overview").hidden = true;
    PFUI.$("legend-route").hidden = false;
    PFUI.$("legend-logical").hidden = true;
    for (const d of ["electrical","fluidic"]) document.querySelector(`.legend-domain.${d}`).hidden = true;
    canvas.setAttribute("aria-label", `Loom of ${scope}`);
    if (!loom) {
      // A harness with no authored layout is not a harness routed nowhere.
      // The schematic is still the drawing that answers connectivity.
      PFUI.$("lens-empty").hidden = false;
      PFUI.$("lens-empty").textContent =
        `No physical layout has been authored for ${localName(scope)}, so where its hardware sits and which run of harness carries what is not recorded. Its schematic remains available.`;
      ctx.setLayout({width: 400, height: 250});
      ctx.status("");
      ctx.finish(ticket, {view: "loom"});
      return;
    }
    PFUI.$("lens-empty").hidden = true;
    const {bounds} = loom;
    const width = bounds.maxX - bounds.minX + 2 * MARGIN, height = bounds.maxY - bounds.minY + 2 * MARGIN;
    const at = point => [point.at[0] - bounds.minX + MARGIN, point.at[1] - bounds.minY + MARGIN];
    ctx.setLayout({width: Math.max(width, 400), height: Math.max(height, 250)});

    // Sections first, so the hardware they run between sits on top of them.
    for (const section of loom.sections) {
      if (!section.from || !section.to) continue;
      const [x1, y1] = at(section.from), [x2, y2] = at(section.to);
      const d = `M ${x1} ${y1} L ${x2} ${y2}`;
      const length = Math.hypot(x2 - x1, y2 - y1) || 1;
      const normal = [-(y2 - y1) / length, (x2 - x1) / length];
      const chosen = ctx.selected.kind === "section" && ctx.selected.id === section.id;
      const followed = section.conductors.filter(({segment}) => ctx.highlight.segments.has(segment.id));
      const group = svg("g", {"data-section": section.id, "data-carries": (section.carries || []).join(" ")});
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
        // The same casing the schematic gives a wire, for the same reason: a
        // black conductor has to stay visible against whatever is behind it,
        // and the casing is what carries contrast rather than the colour.
        group.appendChild(svg("path", {d: path, class: "route-conductor-casing"}));
        const line = svg("path", {d: path, class: "route-conductor",
          style: `stroke:${colour.colours[0] || "var(--wire-unknown)"}`, "data-segment-id": segment.id});
        line.appendChild(svg("title", {}, `${localName(owner)} · ${colour.label}`));
        group.appendChild(line);
        colour.colours.slice(1).forEach((stripe, n) => group.appendChild(svg("path", {d: path,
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
        const group = svg("g", {"data-branch": point.id});
        const chosen = ctx.selected.kind === "branch" && ctx.selected.id === point.id;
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
        return port && PF.within(port.instance, point.instance);
      }).length;
      const selected = ctx.selected.kind === "instances" && ctx.selected.id === point.instance;
      const [w, h] = [124, 40];
      const group = svg("g", {"data-placed": point.instance,
        transform: `translate(${x},${y}) rotate(${point.rotation || 0})`});
      const rect = svg("rect", {x: -w / 2, y: -h / 2, width: w, height: h,
        class: `box route-placement ${ctx.mark("instances", point.instance)} ${followed ? "highlight" : ""} ${selected ? "selected" : ""}`});
      activate(rect, () => ctx.select("instances", point.instance));
      rect.setAttribute("aria-label", `${point.instance} · ${identity.type}`);
      group.append(rect,
        svg("text", {x: 0, y: -3, "text-anchor": "middle", class: "node-title"}, short(localName(point.instance), 16)),
        svg("text", {x: 0, y: 13, "text-anchor": "middle", class: "node-subtitle"},
          short(point.label || identity.type, 20)),
        svg("title", {}, `${point.instance}\n${identity.type}${point.rotation ? `\nRotated ${point.rotation}°` : ""}`));
      canvas.appendChild(group);
    }

    // What the layout does not say is said here rather than left out.
    const notices = [];
    if (loom.unrouted.length) notices.push(
      `${loom.unrouted.length} of ${loom.routed.length + loom.unrouted.length} cables and wires are on no route section: ${loom.unrouted.map(localName).join(", ")}`);
    if (!ctx.highlight.segments.size) notices.push("follow a conductor to see it exposed through its own route");
    if (loom.layout.source) notices.push(loom.layout.source);
    PFUI.$("lens-hidden").textContent = notices.join(" · ");
    PFUI.$("lens-notice").hidden = !notices.length;
    PFUI.$("lens-context").textContent =
      `${PF.identity(instance).type} · physical layout · ${loom.sections.length} route sections`;
    ctx.status("");
    ctx.finish(ticket, {view: "loom"});
  }
  return {render};
})();
if (typeof module !== "undefined") module.exports = PFLoom;
