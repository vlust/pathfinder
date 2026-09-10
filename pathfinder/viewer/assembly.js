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
  const MARGIN = 60, BODY = 210, HEADER = 46, ROW = 26, GAP = 46, TAB = 13;

  // The equipment an interconnection drawing of this scope is about: the
  // assemblies and modules it contains, not the components inside them.
  const equipment = (ctx, scope) => ctx.merged.design.instances
    .filter(instance => instance.parent === scope && instance.kind === "module");

  // What this scope can show physically, and what it cannot. `unavailable` is a
  // statement about the recorded data, never about the reader's right to ask:
  // the view stays selected and says what is missing.
  function capability(ctx, scope) {
    // An authored layout is a claim about where hardware sits. It outranks an
    // arrangement the viewer invented to make the boundaries readable.
    const loom = PF.loom(ctx.merged, scope);
    if (loom) return {provider: "loom", availability: "ready", label: "Loom layout", loom};
    const bodies = equipment(ctx, scope);
    const declared = bodies.filter(instance => PF.boundariesOf(ctx.merged, instance.path).length);
    if (declared.length) return {provider: "interconnections",
      // Equipment whose external access nobody declared is still drawn and
      // counted, rather than left out to make the drawing look complete.
      availability: declared.length === bodies.length ? "ready" : "partial",
      label: "System interconnections", bodies, declared};
    return {provider: "none", availability: "unavailable", label: "No layout recorded",
      reason: bodies.length
        ? `No physical layout has been authored for ${localName(scope)}, and none of its equipment declares where it is reached from outside.`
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

  // Equipment and the points where it is reached from outside. What runs
  // between those points belongs to the harness that carries it and is not
  // drawn here, so nothing on this sheet claims two boundaries are connected.
  function interconnections(ctx, ticket, chosen) {
    const canvas = PFUI.$("canvas"), merged = ctx.merged;
    canvas.replaceChildren();
    canvas.setAttribute("aria-label", `System interconnections of ${ctx.scope}`);
    ctx.empty("");
    let y = MARGIN, quietened = 0, undeclared = 0;
    for (const instance of chosen.bodies) {
      const access = PF.boundariesOf(merged, instance.path);
      if (!access.length) undeclared += 1;
      const height = Math.max(HEADER + 24, HEADER + access.length * ROW + 12);
      const identity = PF.identity(instance);
      const selected = ctx.selected.kind === "instances" && ctx.selected.id === instance.path;
      const followed = [...ctx.highlight.ports].some(id => {
        const port = (ctx.highlight.snapshot === "previous" ? ctx.old : ctx.current)?.ports.get(id);
        return port && PF.within(port.instance, instance.path);
      });
      const group = svg("g", {"data-equipment": instance.path, transform: `translate(${MARGIN},${y})`});
      const body = svg("rect", {x: 0, y: 0, width: BODY, height,
        class: `box assembly ${ctx.mark("instances", instance.path)} ${followed ? "highlight" : ""} ${selected ? "selected" : ""}`});
      // Safe as the first click of a double-click: selecting equipment says
      // what it is, and never replaces the potential being followed.
      activate(body, () => ctx.select("instances", instance.path));
      body.setAttribute("aria-label", `${instance.path} · ${identity.type}`);
      body.addEventListener("dblclick", () => ctx.enter(instance.path));
      group.append(body,
        svg("text", {x: 14, y: 26, class: "node-title"}, short(localName(instance.path), 22)),
        svg("text", {x: 14, y: 41, class: "node-subtitle"}, short(identity.type, 26)));
      if (!access.length)
        group.appendChild(svg("text", {x: 14, y: HEADER + 16, class: "node-subtitle"},
          "no external access declared"));
      access.forEach((one, n) => {
        const cy = HEADER + 6 + n * ROW + TAB / 2;
        const domains = accessDomains(ctx, one);
        // A disabled domain quietens its access; the housing keeps its place.
        const quiet = domains.size > 0 && ![...domains].some(domain => ctx.domains.has(domain));
        if (quiet) quietened += 1;
        const carrying = one.contacts.some(contact =>
          contact.port && ctx.highlight.ports.has(contact.port));
        const point = svg("g", {"data-boundary": one.id, "data-access-kind": one.kind,
          class: `boundary-access ${quiet ? "quiet" : ""} ${carrying ? "carrying" : ""}` +
            (ctx.selected.kind === "boundary" && ctx.selected.id === one.id ? " selected" : "")});
        // The mark and its label are one target. A contact is a small thing to
        // aim at, and a name beside it is part of the same access.
        point.append(svg("rect", {x: BODY - TAB, y: cy - ROW / 2, width: 290, height: ROW,
            class: "boundary-hit"}),
          ...shape(one.kind, BODY - TAB / 2, cy),
          svg("text", {x: BODY + TAB + 6, y: cy + 4, class: "boundary-label"},
            short(`${PF.boundaryName(one)} · ${PF.accessKind(one.kind).toLowerCase()}`, 40)));
        const exposed = PF.exposedContacts(one);
        activate(point, () => ctx.selectBoundary(one.id));
        point.setAttribute("aria-label", `${PF.boundaryName(one)} · ${PF.accessKind(one.kind)}` +
          ` · ${exposed.length} of ${one.contacts.length} contacts carry ${one.io}`);
        point.appendChild(svg("title", {}, [`${instance.path} · ${PF.boundaryName(one)}`,
          `${PF.accessKind(one.kind)} carrying ${one.io}`,
          one.termination && one.termination !== one.kind
            ? `Terminating on ${PF.accessKind(one.termination).toLowerCase()} inside`
            : null].filter(Boolean).join("\n")));
        group.appendChild(point);
      });
      canvas.appendChild(group);
      y += height + GAP;
    }
    ctx.setLayout({width: MARGIN * 2 + BODY + 300, height: Math.max(y - GAP + MARGIN, 250)});

    const notices = ["arranged so the boundaries can be read; no distance here is a length"];
    if (undeclared) notices.unshift(
      `${undeclared} of ${chosen.bodies.length} pieces of equipment declare no external access`);
    if (quietened) notices.push(`${quietened} access points are in a hidden domain`);
    ctx.notice(notices.join(" · "));
    ctx.status("");
    ctx.finish(ticket, {view: "assembly", provider: "interconnections",
      availability: chosen.availability,
      boundaries: String(canvas.querySelectorAll("[data-boundary]").length)});
  }

  // Each kind of access gets its own mark, so a connector is not read as a set
  // of terminals. These distinguish what was recorded; none of them claims that
  // two halves mate.
  function shape(kind, x, y) {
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
