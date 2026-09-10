/* The viewer shell: what is selected, what is being viewed, and the panels.
 *
 * The state lives here, and the drawings and the inspector read it through one
 * context object. That is what lets the schematic and the loom be two drawings
 * of one design: switching between them changes which renderer runs, never
 * which hardware is selected or which potential is being followed.
 */
"use strict";
(() => {
  const {$, el, button, localName, domainLabel, STATES} = PFUI;
  $("theme").value = document.documentElement.dataset.theme;
  $("theme").addEventListener("change", () => {
    document.documentElement.dataset.theme = $("theme").value;
    try { localStorage.setItem("pf-theme", $("theme").value); } catch (_) { /* Storage is optional. */ }
  });
  let design = JSON.parse($("design").textContent);
  const previous = JSON.parse($("previous").textContent);
  let current, old, merged, changes, affected;
  let scope = design.root, selected = {kind: "instances", id: design.root};
  const expanded = new Set([design.root]);
  // The view is the question being asked and the domains are which connection
  // domains answer it. Both belong to the reader rather than to a scope: moving
  // into a cabinet changes the object under study, never the question.
  const VIEWS = {connectivity: "Connectivity", assembly: "Assembly", bom: "BOM"};
  let view = "connectivity", lastDrawing = "connectivity", domains = new Set(PF.DOMAINS);
  // One viewport per drawing of one scope in one domain set. A table's scroll
  // and a sheet's pan answer to different gestures, so they never share a slot.
  const viewports = new Map();
  const reports = new Map();
  function reportState(path = scope) {
    if (!reports.has(path)) reports.set(path, {sort:"part", descending:false, collapsed:new Set(), top:0, left:0});
    return reports.get(path);
  }
  function updateReport(next) {
    rememberViewport(); Object.assign(reportState(), next); renderCanvas();
  }
  function selectBom(row) {
    selected = {kind:"bom", id:row.id, scope};
    renderDetail(); renderTree(); renderCanvas();
  }
  function locateInstance(path) {
    const instance = merged.instances.get(path);
    if (!instance) return;
    enter(instance.parent || path); setView(lastDrawing); select("instances",path);
  }
  const domainMask = () => PF.DOMAINS.filter(d => domains.has(d)).join("+") || "none";
  const viewportKey = () => `${scope}|${view}|${domainMask()}`;
  let shownViewport = null;
  let highlightNets = new Set(), highlightPorts = new Set(), highlightSegments = new Set();
  let highlightSnapshot = "current", changesOnly = false, generation = 0, zoom = 1, lastLayout, lastProjection;
  const MIN_ZOOM = .1, MAX_ZOOM = 4, PAN_THRESHOLD = 4;
  const mark = (kind, id) => changes[kind]?.get(id) || "";
  function link(kind, id, label = id) {
    const item = button(label, () => select(kind, id));
    item.title = id;
    return item;
  }
  const netLabel = id => merged.nets.get(id)?.name || localName(id);
  function badge(kind, id) {
    const state = mark(kind, id);
    return el("span", state ? `${STATES[state]} ${state}` : "", `diff-mark ${state}`);
  }
  function stateOf(kind, ids) {
    const states=ids.map(id=>mark(kind,id));
    return states.includes("added") ? "added" : states.includes("removed") ? "removed" : states.includes("changed") ? "changed" : "";
  }
  const edgeState = edge => stateOf("segments",edge.segments) || stateOf("nets",edge.nets) ||
    stateOf("nodes",edge.nets.map(n=>current.netNode.get(n)?.id || old?.netNode.get(n)?.id));
  // The nearest assembly around some hardware that has authored a layout: the
  // one that can say where this piece of it runs.
  function assemblyWithLayout(path) {
    let at = merged.instances.get(path)?.parent;
    while (at) {
      if (merged.instances.get(at)?.layout) return at;
      at = merged.instances.get(at)?.parent;
    }
    return null;
  }
  // One projection per scope and domain set, so the inspector can say how an
  // object is drawn without repeating the work the canvas already did.
  function viewProjection() {
    const mask = domainMask();
    if (!lastProjection || lastProjection.scope !== scope || lastProjection.mask !== mask)
      lastProjection = Object.assign(PF.projectConnectivity(merged,scope,domains),{scope,mask});
    return lastProjection;
  }
  const drawnAs = path => viewProjection().boxes.find(box=>!box.boundary && box.instance?.path === path)?.symbol || null;
  // The physical projection of a scope, kept beside the logical one. The
  // inspector reads it to say what lands on a boundary without the drawing
  // having to be the one on screen.
  const plans = new Map();
  function assemblyPlan(path) {
    if (!path) return null;
    if (!plans.has(path)) plans.set(path, PF.interconnect(merged, path));
    return plans.get(path);
  }
  // The status line reports only what needs attention: a layout that is taking
  // long enough to notice, or one that failed. What the drawing contains is the
  // drawing's job to show, so a finished render says nothing.
  function status(text) { const line = $("layout-status"); line.textContent = text; line.hidden = !text; }
  // The shared context every panel reads. Nothing here is a copy: a getter
  // returns the one piece of state the shell owns, so a drawing and the
  // inspector can never disagree about what is selected.
  const ctx = {
    get design() { return design; },
    get current() { return current; },
    get old() { return old; },
    get merged() { return merged; },
    get changes() { return changes; },
    get affected() { return affected; },
    get scope() { return scope; },
    get selected() { return selected; },
    get domains() { return domains; },
    get view() { return view; },
    get lastDrawing() { return lastDrawing; },
    get changesOnly() { return changesOnly; },
    get highlight() { return {nets: highlightNets, ports: highlightPorts, segments: highlightSegments, snapshot: highlightSnapshot}; },
    mark, link, badge, netLabel, stateOf, edgeState, assemblyWithLayout,
    projection: viewProjection, plan: assemblyPlan, drawnAs, snapshotFor, status,
    select, selectConnection, selectAspect, selectBoundary, selectNet, followNet, enter, setView,
    reportState, updateReport, selectBom, locateInstance,
    selectionPath, stale: ticket => ticket !== generation,
    empty: showEmpty, notice: showNotice,
    setLayout(size) { lastLayout = size; restoreViewport(); },
    finish(ticket, data) {
      if (ticket !== generation) return;
      Object.assign($("canvas").dataset, {scope, view, domains: domainMask(), render: String(ticket),
        highlighted: String(highlightPorts.size), snapshot: highlightSnapshot, ...data});
      renderHighlightStatus();
    },
  };
  function refreshIndex() {
    current = PF.index(design); old = previous ? PF.index(previous) : null;
    merged = PF.index(PF.union(previous, design)); changes = PF.compare(previous, design);
    affected = new Set();
    for (const kind of PF.kinds) for (const id of changes[kind].keys()) {
      const record = merged[kind].get(id);
      const owners = kind === "instances" ? [id] : kind === "ports" ? [record.instance] : record.owner ? [record.owner] :
        kind === "nodes" ? record.ports.map(p => merged.ports.get(p)?.instance) : [];
      for (let path of owners.filter(Boolean)) while (path) {
        affected.add(path); path = merged.instances.get(path)?.parent;
      }
    }
    lastProjection = null; plans.clear();
    if (!merged.instances.has(scope)) scope = design.root;
    if (selected.kind === "connection") {
      if (!selected.edge?.nets.every(net => merged.nets.has(net))) selected = {kind:"instances", id:scope};
    } else if (selected.kind === "bom") {
      if (!merged.instances.has(selected.scope)) selected = {kind:"instances",id:scope};
    } else if (selected.kind === "boundary") {
      // A boundary access survives a rebuild when the design still resolves it.
      if (!merged.boundaries.has(selected.id)) selected = {kind:"instances", id:scope};
    } else if (selected.kind === "section" || selected.kind === "branch") {
      // A run of harness survives a rebuild when the layout still declares it.
      const loom = PF.loom(merged, scope);
      const kept = selected.kind === "section" ? loom?.sections.some(s => s.id === selected.id)
        : loom?.points.some(p => p.id === selected.id);
      if (!kept) selected = {kind:"instances", id:scope};
    } else if (!merged[selected.kind]?.has(selected.id)) selected = {kind:"instances", id:scope};
    for (const path of expanded) if (!merged.instances.has(path)) expanded.delete(path);
    for (const key of viewports.keys()) if (!merged.instances.has(key.split("|")[0])) viewports.delete(key);
    $("summary").textContent = `${design.root} · ${design.instances.length} instances · ${design.ports.length} ports · ${design.nodes.length} nodes`;
    document.title = `${design.root} — Pathfinder`;
    $("comparison").hidden = !previous;
    $("comparison-legend").hidden = !previous;
    const counts = Object.values(changes).flatMap(values => [...values.values()]);
    $("diff-summary").textContent = `Compared with previous build: ${counts.filter(x=>x==="added").length} added · ${counts.filter(x=>x==="removed").length} removed · ${counts.filter(x=>x==="changed").length} changed records`;
  }
  function selectionPath() {
    if (selected.kind === "bom") return selected.scope;
    // A boundary belongs to the module whose boundary it is, wherever it is
    // drawn: selecting CAB-1's connector from the stand root selects CAB-1.
    if (selected.kind === "boundary") return merged.boundaries.get(selected.id)?.scope || scope;
    if (selected.kind === "section" || selected.kind === "branch") return scope;
    if (selected.kind === "connection") {
      const socket = lastProjection?.sockets.get(selected.edge?.a);
      const box = socket && !socket.box.startsWith("@boundary") && !socket.box.startsWith("junction:") ? socket.box : scope;
      return selected.edge?.carrier || box;
    }
    const record = merged[selected.kind]?.get(selected.id);
    return selected.kind === "instances" ? selected.id : record?.instance || record?.owner ||
      merged.ports.get(record?.ports?.[0])?.instance;
  }
  function revealAncestors(path, includeSelf = false) {
    let at = merged.instances.get(path);
    if (!includeSelf) at = merged.instances.get(at?.parent);
    while (at) { expanded.add(at.path); at = merged.instances.get(at.parent); }
  }
  function scrollTreeTo(path) {
    const row = [...$("instances").querySelectorAll(".tree-row")].find(row => row.dataset.path === path);
    if (!row || !row.getClientRects().length) return;
    const viewport = $("tree-scroll"), bounds = viewport.getBoundingClientRect(), target = row.getBoundingClientRect();
    if (target.top < bounds.top) viewport.scrollTop += target.top - bounds.top;
    else if (target.bottom > bounds.bottom) viewport.scrollTop += target.bottom - bounds.bottom;
  }
  function inspectInDrawing(kind, id) {
    rememberViewport();
    const record = merged[kind].get(id);
    scope = kind === "instances" ? record.parent || id : record.owner || scope;
    // A search result must be locatable even when the comparison filter hid it.
    if (changesOnly && !affected.has(kind === "instances" ? id : record.owner)) {
      changesOnly = false; $("changes-only").checked = false;
    }
    select(kind, id);
  }
  function renderTree() {
    const viewport = $("tree-scroll"), scroll = viewport.scrollTop;
    const focused = $("instances").contains(document.activeElement) ? document.activeElement : null;
    const focusPath = focused?.dataset.treePath, focusAction = focused?.dataset.treeAction;
    const selectedPath = selectionPath();
    const children = new Map();
    for (const i of merged.design.instances) {
      if (!children.has(i.parent)) children.set(i.parent, []);
      children.get(i.parent).push(i);
    }
    function branch(instance) {
      if (changesOnly && !affected.has(instance.path)) return null;
      const item = el("li"), name = instance.path.split("/").at(-1);
      const row = el("div", undefined, `tree-row ${selectedPath === instance.path ? "selected" : ""}`);
      row.dataset.path = instance.path;
      function control(text, action, className, actionName, label) {
        const node = button(text, action, className);
        node.dataset.treePath = instance.path; node.dataset.treeAction = actionName;
        node.setAttribute("aria-label", label); node.title = label;
        return node;
      }
      const choose = control(undefined, () => inspectInDrawing("instances", instance.path),
        `tree-select ${instance.assembly ? "assembly" : ""} ${mark("instances",instance.path)}`, "select", `Select ${instance.path}`);
      choose.dataset.instance = instance.path;
      choose.setAttribute("aria-pressed", String(selectedPath === instance.path));
      choose.append(el("span", name, "tree-name"), badge("instances", instance.path));
      const descendants = (children.get(instance.path) || []).map(branch).filter(Boolean);
      if (descendants.length) {
        const isExpanded = expanded.has(instance.path);
        const toggle = control(isExpanded ? "▾" : "▸", () => {
          if (expanded.has(instance.path)) expanded.delete(instance.path); else expanded.add(instance.path);
          renderTree();
        }, "tree-toggle", "toggle", `${isExpanded ? "Collapse" : "Expand"} ${instance.path}`);
        toggle.dataset.toggle = instance.path; toggle.setAttribute("aria-expanded", String(isExpanded));
        row.appendChild(toggle);
        const list = el("ul"); list.hidden = !isExpanded; list.append(...descendants);
        item.append(row, list);
      } else { row.appendChild(el("span", undefined, "tree-spacer")); item.appendChild(row); }
      row.appendChild(choose);
      if (scope === instance.path) {
        const viewing = el("span", "Viewing", "tree-viewing");
        row.setAttribute("aria-current", "location"); row.appendChild(viewing);
      }
      {
        const open = control("→", () => enter(instance.path), "tree-open", "open", `Open drawing ${instance.path}`);
        open.dataset.openInstance = instance.path; row.appendChild(open);
      }
      return item;
    }
    $("instances").replaceChildren(...(children.get(null) || []).map(branch).filter(Boolean));
    viewport.scrollTop = scroll;
    if (focusPath) {
      const controls = [...$("instances").querySelectorAll("button")];
      let target = controls.find(node => node.dataset.treePath === focusPath && node.dataset.treeAction === focusAction && node.getClientRects().length);
      let parent = merged.instances.get(focusPath)?.parent;
      while (!target && parent) {
        target = controls.find(node => node.dataset.treePath === parent && node.dataset.treeAction === "toggle" && node.getClientRects().length);
        parent = merged.instances.get(parent)?.parent;
      }
      target?.focus({preventScroll:true});
    }
    const crumb = []; let at = merged.instances.get(scope);
    while (at) { crumb.unshift(at); at = merged.instances.get(at.parent); }
    $("breadcrumb").replaceChildren(...crumb.flatMap((i,n) => {
      const part = button(i.path.split("/").at(-1), () => enter(i.path));
      part.title = i.path;
      if (i.path === scope) part.setAttribute("aria-current", "location");
      return [ ...(n ? [el("span","/")] : []), part ];
    }));
  }
  function renderSearch() {
    const matches = PF.search(merged, $("search").value);
    $("results").replaceChildren(...matches.slice(0,100).map(({kind,id}) => {
      const item = el("li");
      const record = merged[kind].get(id);
      const result = button(undefined, () => inspectInDrawing(kind,id), "search-result");
      result.dataset.resultId = id; result.title = id;
      const name = kind === "instances" ? id.split("/").at(-1) : record.name || id;
      const parent = kind === "instances" ? record.parent : record.owner;
      result.append(el("span", name, "result-name"), el("span", parent ? `${kind === "nets" ? "Net · " : ""}in ${parent}` : "Design root", "result-context"), badge(kind,id));
      item.appendChild(result); return item;
    }));
    if (matches.length > 100) $("results").appendChild(el("li",`${matches.length} matches; refine your search to see more.`));
  }
  function snapshotFor(kind, id) { return mark(kind,id) === "removed" ? old : current; }
  function nodeHighlight(idx, nets) {
    highlightSnapshot = idx === old ? "previous" : "current";
    highlightNets = new Set(); highlightPorts = new Set(); highlightSegments = new Set();
    for (const net of nets) {
      const node = idx.netNode.get(net);
      for (const n of node?.nets || []) highlightNets.add(n);
      for (const p of node?.ports || []) highlightPorts.add(p);
    }
    for (const s of idx.design.segments) if (highlightNets.has(s.a) && highlightNets.has(s.b)) highlightSegments.add(s.id);
  }
  // A connection is a view-level object: the physical link a drawing shows,
  // rather than one arbitrary net or segment inside it.
  function selectConnection(edge) {
    const removed = edge.nets.some(id => mark("nets",id) === "removed") || edge.segments.some(id => mark("segments",id) === "removed");
    selected = {kind:"connection", id:edge.id, edge};
    // Following a connection follows its whole potential, through every module,
    // assembly, and component it reaches.
    nodeHighlight(removed ? old : current, edge.nets);
    renderDetail(); renderTree(); renderCanvas();
  }
  // A run of harness and a breakout are view-level objects too: they belong to
  // the layout rather than to the connection graph, and selecting one says
  // what it carries without asserting any continuity.
  function selectAspect(selection) {
    selected = selection;
    renderDetail(); renderTree(); renderCanvas();
  }
  // Selecting a boundary opens its contacts. It follows nothing: a connector
  // is not one potential, and choosing which of its contacts to follow is the
  // reader's next move rather than a consequence of clicking the housing.
  function selectBoundary(id) {
    if (!merged.boundaries.has(id)) return;
    selected = {kind:"boundary", id};
    revealAncestors(selectionPath());
    renderDetail(); renderTree(); renderCanvas(); scrollTreeTo(selectionPath());
  }
  function selectNet(nets) {
    nodeHighlight(snapshotFor("nets",nets[0]),nets);
    selected = {kind:"nets",id:nets[0]};
    renderDetail(); renderCanvas();
  }
  function followNet(id) {
    nodeHighlight(snapshotFor("nets", id), [id]);
    PFInspector.refreshHighlight(ctx); renderCanvas();
  }
  function select(kind,id,boundary = false) {
    selected = {kind,id,boundary}; const idx = snapshotFor(kind,id);
    const record = idx?.[kind].get(id);
    if (record && kind !== "instances") {
      const nets = kind === "ports" ? [record.net] : kind === "nets" ? [id] : kind === "segments" ? [record.a,record.b] : kind === "nodes" ? record.nets : [];
      nodeHighlight(idx,nets);
    }
    revealAncestors(selectionPath());
    renderDetail(); renderTree(); renderCanvas(); scrollTreeTo(selectionPath());
  }
  function enter(path) {
    rememberViewport();
    scope = path; selected = {kind:"instances",id:path}; revealAncestors(path, true);
    renderTree(); renderViewChoice(); renderDetail(); renderCanvas(); scrollTreeTo(path);
  }
  // Changing the view changes the question, never the answer already found: the
  // selection and the followed potential are the reader's place in the design.
  function setView(name) {
    if (!Object.hasOwn(VIEWS, name) || name === view) return;
    rememberViewport();
    view = name;
    if (name !== "bom") lastDrawing = name;
    renderViewChoice(); renderDetail(); renderCanvas();
  }
  // Each domain is its own switch. Turning one off never turns the other on,
  // and turning both off is a state the viewer has to answer for rather than
  // a state it refuses to enter.
  function toggleDomain(domain) {
    if (!PF.DOMAINS.includes(domain)) return;
    rememberViewport();
    if (domains.has(domain)) domains.delete(domain); else domains.add(domain);
    lastProjection = null;
    renderViewChoice(); renderDetail(); renderCanvas();
  }
  function setDomains(next) {
    rememberViewport();
    domains = PF.domainSet(next);
    lastProjection = null;
    renderViewChoice(); renderDetail(); renderCanvas();
  }
  const renderDetail = () => PFInspector.render(ctx);
  function applyZoom() {
    if (!lastLayout) return;
    $("canvas").setAttribute("viewBox",`0 0 ${lastLayout.width} ${lastLayout.height}`);
    $("canvas").style.width = `${lastLayout.width*zoom}px`; $("canvas").style.height = `${lastLayout.height*zoom}px`;
  }
  // Zooming holds one point still — the pointer for the wheel, the centre of the
  // view for the buttons — so whatever is being read stays where it was. The
  // drawing is drawn at the zoom factor, so a client offset is zoom times a
  // point in the graph's own coordinates.
  function zoomTo(next, clientX, clientY) {
    const stage = $("components"), canvas = $("canvas");
    next = Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, next));
    if (!lastLayout) { zoom = next; return; }
    if (Math.abs(next - zoom) < 1e-4) return;
    const bounds = stage.getBoundingClientRect();
    const x = clientX ?? bounds.left + stage.clientWidth/2, y = clientY ?? bounds.top + stage.clientHeight/2;
    const before = canvas.getBoundingClientRect();
    const held = {x:(x - before.left)/zoom, y:(y - before.top)/zoom};
    zoom = next; applyZoom();
    const after = canvas.getBoundingClientRect();
    stage.scrollLeft += after.left + held.x*zoom - x;
    stage.scrollTop += after.top + held.y*zoom - y;
  }
  // A sheet keeps where it was left, per scope, drawing, and domain set: coming
  // back to a drawing should return to the part of it that was being read, and
  // two drawings of one scope have no reason to share a corner of the paper.
  function rememberViewport() {
    if (view === "bom") {
      const host = $("report"); Object.assign(reportState(), {top:host.scrollTop, left:host.scrollLeft});
      return;
    }
    if (!shownViewport || !lastLayout) return;
    const stage = $("components");
    viewports.set(shownViewport, {zoom, left: stage.scrollLeft, top: stage.scrollTop});
  }
  function restoreViewport() {
    const key = viewportKey();
    if (key === shownViewport) { applyZoom(); return; }
    shownViewport = key;
    const saved = viewports.get(key);
    if (saved) zoom = saved.zoom;
    applyZoom();
    if (saved) $("components").scrollTo(saved.left, saved.top);
  }
  function fitToView() {
    if (!lastLayout) return;
    const stage = $("components");
    zoom = Math.max(MIN_ZOOM, Math.min(1,(stage.clientWidth-20)/lastLayout.width,(stage.clientHeight-20)/lastLayout.height));
    applyZoom(); stage.scrollTo(0,0);
  }
  function renderHighlightStatus() {
    const status = $("highlight-status");
    status.hidden = !highlightPorts.size && !highlightNets.size;
    if (status.hidden) return;
    const idx = highlightSnapshot === "previous" ? old : current;
    const owners = new Set([...highlightPorts].map(id=>idx?.ports.get(id)?.instance).filter(Boolean));
    const names = new Set([...highlightNets].map(id=>netLabel(id).split(".").at(-1)));
    const circuit = names.size === 1 ? `${[...names][0]} · ` : "";
    $("highlight-summary").textContent =
      `${circuit}${highlightPorts.size} ports across ${owners.size} objects${highlightSnapshot === "previous" ? " (previous build)" : ""}`;
  }
  // Both views are offered at every scope. Whether this scope has the data to
  // answer either is the view's own business to report: a control that vanished
  // when the answer was "nothing recorded" would hide the question as well.
  function renderViewChoice() {
    const focused = document.activeElement;
    const restore = focused?.dataset?.viewChoice || focused?.dataset?.domainChoice;
    $("view-choices").replaceChildren(...Object.entries(VIEWS).filter(([name]) => name !== "bom").map(([name,label]) => {
      const choice = button(label, () => setView(name), "toolbar-choice");
      choice.dataset.viewChoice = name;
      choice.setAttribute("aria-pressed", String(view === name));
      return choice;
    }));
    $("bom-choice").setAttribute("aria-pressed", String(view === "bom"));
    $("domain-choices").replaceChildren(...PF.DOMAINS.map(domain => {
      const choice = button(domainLabel(domain), () => toggleDomain(domain), "toolbar-choice");
      choice.dataset.domainChoice = domain;
      choice.setAttribute("aria-pressed", String(domains.has(domain)));
      return choice;
    }));
    // Toggling a domain re-renders the control that was pressed, so the focus
    // has to be put back on it or the keyboard loses its place mid-gesture.
    if (restore) document.querySelector(
      `[data-view-choice="${restore}"],[data-domain-choice="${restore}"]`)?.focus({preventScroll:true});
    const capability = view === "assembly" ? PFAssembly.capability(ctx, scope) : null;
    renderViewContext(capability);
    renderLegend(capability);
  }
  // The scope's own name for what is being shown. The renderers describe their
  // content; naming the view and the scope is the shell's job.
  function renderViewContext(capability) {
    const identity = PF.identity(merged.instances.get(scope));
    $("view-context").textContent = [identity.type, VIEWS[view], capability?.label].filter(Boolean).join(" · ");
  }
  function renderLegend(capability) {
    $("drawing-legend").hidden = view === "bom";
    for (const domain of PF.DOMAINS)
      document.querySelector(`.legend-domain.${domain}`).hidden = !domains.has(domain);
    // Wire colours are authored material, so the connectivity drawing paints
    // them whenever the electrical domain is on — the combined view included.
    const wired = domains.has("electrical") && view === "connectivity";
    document.querySelector(".legend-domain.electrical").textContent =
      wired ? "Wire colours · grey if unspecified" : "Electrical";
    $("legend-logical").hidden = !wired;
    // A legend names what is actually on the sheet, so which representation
    // Assembly chose decides which physical keys are worth showing.
    $("legend-route").hidden = capability?.provider !== "loom";
    $("legend-boundary").hidden = capability?.provider !== "interconnections";
    $("legend-open-end").hidden = capability?.provider !== "interconnections";
  }
  // A message about what this drawing is not showing, and the toggles that
  // would show it. It is a status line, never a replacement for the drawing.
  function showNotice(messages) {
    const lines = (Array.isArray(messages) ? messages : [messages]).filter(Boolean);
    $("view-hidden").textContent = lines.join(" ");
    $("view-notice").hidden = !lines.length;
    $("show-all-domains").hidden = domains.size === PF.DOMAINS.length;
  }
  // What the drawing cannot show, said in the drawing's own place, with the
  // actions that would answer the question a different way.
  function showEmpty(text, actions = []) {
    $("view-empty").hidden = !text;
    $("view-empty-text").textContent = text || "";
    $("view-empty-actions").replaceChildren(...actions.map(item => button(item.label, item.action, "empty-action")));
  }
  async function renderCanvas() {
    const ticket = ++generation;
    delete $("canvas").dataset.render;
    renderViewChoice();
    const isReport = view === "bom";
    $("components").hidden = isReport; $("report").hidden = !isReport;
    for (const id of ["zoom-in", "zoom-out", "fit"]) $(id).hidden = isReport;
    if (isReport) {
      // Hide the canvas and invalidate its active viewport slot, so returning
      // restores the saved drawing even if no other drawing ran in between.
      shownViewport = null;
      return PFBom.render(ctx, ticket);
    }
    if (view === "assembly") return PFAssembly.render(ctx, ticket);
    await PFSchematic.render(ctx, ticket);
  }
  $("show-all-domains").addEventListener("click",()=>setDomains(PF.DOMAINS));
  $("bom-choice").addEventListener("click",()=>setView("bom"));
  $("report").addEventListener("scroll",()=>{
    if (view === "bom") Object.assign(reportState(), {top:$("report").scrollTop,left:$("report").scrollLeft});
  });
  $("search").addEventListener("input",renderSearch);
  $("changes-only").addEventListener("change",()=>{changesOnly=$("changes-only").checked;renderTree();renderCanvas();});
  function clearHighlight() {
    const followed = ["connection","section","branch"].includes(selected.kind);
    if (!highlightNets.size && !highlightPorts.size && !followed) return;
    highlightNets.clear(); highlightPorts.clear(); highlightSegments.clear();
    // The connection that was followed is part of the same gesture, so clearing
    // returns the drawing to its unselected state instead of leaving one edge marked.
    if (followed) { selected = {kind:"instances", id:scope}; renderDetail(); }
    PFInspector.refreshHighlight(ctx);
    renderCanvas();
  }
  $("clear").addEventListener("click",clearHighlight);
  document.addEventListener("keydown",event=>{
    if (event.key === "Escape" && !event.target.matches("input,select,textarea")) clearHighlight();
  });
  $("zoom-in").addEventListener("click",()=>zoomTo(zoom*1.25));
  $("zoom-out").addEventListener("click",()=>zoomTo(zoom/1.25));
  $("fit").addEventListener("click",fitToView);
  // The drawing is browsed the way any graphical canvas is: the wheel zooms
  // about the pointer, and a right drag pans, so a large sheet never needs a
  // scrollbar and the left button stays free to select. Scrollbars stay
  // available for anyone who prefers them.
  const stage = $("components");
  stage.addEventListener("wheel",event=>{
    if (!lastLayout || !event.deltaY) return;
    event.preventDefault();
    const unit = event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? stage.clientHeight : 1;
    zoomTo(zoom*Math.exp(-event.deltaY*unit*.0015),event.clientX,event.clientY);
  },{passive:false});
  // Panning starts past a small threshold, so a right click that never moves
  // stays a click rather than a nudge of the sheet.
  let pan = null;
  stage.addEventListener("contextmenu",event=>event.preventDefault());
  stage.addEventListener("pointerdown",event=>{
    if (event.button !== 2 || event.pointerType === "touch") return;
    pan = {id:event.pointerId,x:event.clientX,y:event.clientY,left:stage.scrollLeft,top:stage.scrollTop,moving:false};
  });
  stage.addEventListener("pointermove",event=>{
    if (!pan || event.pointerId !== pan.id) return;
    const dx = event.clientX-pan.x, dy = event.clientY-pan.y;
    if (!pan.moving) {
      if (Math.hypot(dx,dy) < PAN_THRESHOLD) return;
      pan.moving = true; stage.classList.add("panning");
      try { stage.setPointerCapture(pan.id); } catch (_) { /* The pointer may already be gone. */ }
    }
    stage.scrollLeft = pan.left-dx; stage.scrollTop = pan.top-dy;
  });
  function endPan(event) {
    if (!pan || (event && event.pointerId !== pan.id)) return;
    if (pan.moving) stage.classList.remove("panning");
    pan = null;
  }
  stage.addEventListener("pointerup",endPan);
  stage.addEventListener("pointercancel",endPan);
  refreshIndex();
  // A design may still declare the lens it was written for. That seeds the
  // domains once, at the door; from then on the toggles say what is shown, and
  // no later rebuild or navigation quietly re-applies the author's choice.
  domains = PF.initialDomains(merged, design.root);
  renderTree();renderViewChoice();renderDetail();renderCanvas();
  if(location.protocol === "http:" || location.protocol === "https:") {
    let content=PF.stable(design);
    async function poll() {
      try {
        const response=await fetch(new URL("design.json",location.href),{cache:"no-store"});
        if(!response.ok) throw new Error(`HTTP ${response.status}`);
        const next=await response.json();
        if(next.root!==design.root || !PF.kinds.every(kind=>Array.isArray(next[kind]))) throw new Error("Invalid design graph");
        const fingerprint=PF.stable(next);
        if(fingerprint!==content){
          design=next;content=fingerprint;refreshIndex();renderTree();renderSearch();renderDetail();
          highlightNets.clear();highlightPorts.clear();highlightSegments.clear();renderCanvas();
        }
        $("live").textContent="Live · checking every second";
      } catch(error){$("live").textContent="Live paused · retrying";} finally {setTimeout(poll,1000);}
    }
    setTimeout(poll,1000);
  }
})();
