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
  let drawingSnapshot = null;
  const drawingIndex = () => drawingSnapshot === "previous" && old ? old : merged;
  const expanded = new Set([design.root]);
  // The view is the question being asked and the domains are which connection
  // domains answer it. Both belong to the reader rather than to a scope: moving
  // into a cabinet changes the object under study, never the question.
  const VIEWS = {schematic: "Schematic", layout: "Layout", bom: "BOM", validation:"Validation"};
  // A drawing that cannot be opened stays in the toolbar and says why. None
  // is switched off: where hardware sits comes from the formboard or layout
  // file beside a sheet, and a scope without one says so itself.
  const UNAVAILABLE = {};
  const reportProviders = {bom:PFBom, validation:PFValidation};
  const isReportView = (name = view) => Object.hasOwn(reportProviders,name);
  let freshness = {state:location.protocol === "file:" ? "offline" : "checking"};
  let view = "schematic", lastDrawing = "schematic", domains = new Set(PF.DOMAINS);
  // One viewport per drawing of one scope in one domain set. A table's scroll
  // and a sheet's pan answer to different gestures, so they never share a slot.
  const viewports = new Map();
  const reports = new Map();
  function reportState(path = scope, name = view) {
    const key=JSON.stringify([path,name]);
    if (!reports.has(key)) reports.set(key, name==="validation"
      ? {sort:"outcome",outcome:"all",descending:false,expanded:null,retained:null,top:0,left:0}
      : {sort:"part",descending:false,collapsed:new Set(),top:0,left:0});
    return reports.get(key);
  }
  function selectFinding(row) {
    const state=reportState(scope,"validation");
    if(state.expanded===row.id){state.expanded=null;state.retained=null;}
    else {
      state.expanded=row.id;
      state.retained={finding:row.current || row.previous,index:row.current ? current : old};
    }
    renderCanvas();
  }
  function revealFindings() {
    reportState(scope,"validation").outcome="all";
    changesOnly=false;$("changes-only").checked=false;setDomains(PF.DOMAINS);
  }
  function locateSubject(ref,snapshotName,open=false) {
    const idx=snapshotName==="previous" ? old : current;
    if(!idx)return;
    const resolved=PF.subject(idx,ref),owner=resolved.owners[0] || ref.scope;
    if(!owner)return;
    rememberViewport();
    drawingSnapshot=snapshotName;lastProjection=null;
    scope=ref.scope || (open ? owner : idx.instances.get(owner)?.parent || owner);
    view=lastDrawing;
    // Keep the finding selected. Locating evidence never follows its potential.
    if(selected.kind!=="finding") selected={kind:"instances",id:owner};
    revealAncestors(scope,true);renderTree();renderDetail();renderCanvas();scrollTreeTo(owner);
  }
  function updateReport(next) {
    rememberViewport(); Object.assign(reportState(), next); renderCanvas();
  }
  function selectBom(row) {
    drawingSnapshot=null;lastProjection=null;
    selected = {kind:"bom", id:row.id, scope};
    renderDetail(); renderTree(); renderCanvas();
  }
  function locateInstance(path) {
    drawingSnapshot=null;lastProjection=null;
    const instance = merged.instances.get(path);
    if (!instance) return;
    enter(instance.parent || path); setView(lastDrawing); select("instances",path);
  }
  const domainMask = () => PF.DOMAINS.filter(d => domains.has(d)).join("+") || "none";
  const viewportKey = () => `${scope}|${view}|${domainMask()}|${drawingSnapshot || "current"}`;
  let shownViewport = null;
  // Following a potential is the viewer's one highlight. Hardware is selected,
  // which changes what the panel describes and nothing else; a potential is
  // followed, which marks it on every sheet at once. Keeping them apart is
  // what makes a trace readable: a drawing where choosing anything lights
  // something up has no highlight left to spend on the thing being traced.
  let highlightNets = new Set(), highlightPorts = new Set(), highlightConductors = new Set();
  let highlightInstances = new Set(), followed = null;
  let highlightSnapshot = "current", changesOnly = false, generation = 0, zoom = 1, shownZoom = 1, settleZoom, lastLayout, lastProjection;
  const MIN_ZOOM = .1, MAX_ZOOM = 4, PAN_THRESHOLD = 4;
  // Opening a sheet fits it, but not below the size at which its lettering can
  // still be read: a sheet too large for that opens at this scale instead, and
  // Fit remains the way to see all of it at once.
  const OPEN_ZOOM = .4;
  const mark = (kind, id) => changes[kind]?.get(id) || "";
  function link(kind, id, label = id) {
    const item = button(label, () => select(kind, id));
    item.title = id;
    return item;
  }
  const netLabel = id => PF.netName(merged, id, scope);
  function badge(kind, id) {
    const state = mark(kind, id);
    return el("span", state ? `${STATES[state]} ${state}` : "", `diff-mark ${state}`);
  }
  function stateOf(kind, ids) {
    const states=ids.map(id=>mark(kind,id));
    return states.includes("added") ? "added" : states.includes("removed") ? "removed" : states.includes("changed") ? "changed" : "";
  }
  const edgeState = edge => stateOf("instances",edge.conductors) || stateOf("nets",edge.nets) ||
    stateOf("nodes",edge.nets.map(n=>current.netNode.get(n)?.id || old?.netNode.get(n)?.id));
  // The nearest assembly around some hardware that has authored a layout: the
  // one that can say where this piece of it runs.
  function assemblyWithLayout(path) {
    let at = merged.instances.get(path)?.parent;
    while (at) {
      if (PF.laidOut(merged, at)) return at;
      at = merged.instances.get(at)?.parent;
    }
    return null;
  }
  // One projection per scope and domain set, so the inspector can say how an
  // object is drawn without repeating the work the canvas already did.
  function viewProjection() {
    const mask = domainMask();
    if (!lastProjection || lastProjection.scope !== scope || lastProjection.mask !== mask)
      lastProjection = Object.assign(PF.projectSchematic(drawingIndex(),scope,domains),{scope,mask});
    return lastProjection;
  }
  const drawnAs = path => viewProjection().boxes.find(box=>!box.boundary && box.instance?.path === path)?.symbol || null;
  // The physical projection of a scope, kept beside the logical one. The
  // inspector reads it to say what lands on a boundary without the drawing
  // having to be the one on screen.
  const plans = new Map();
  function assemblyPlan(path) {
    if (!path) return null;
    const key=JSON.stringify([path,drawingSnapshot]);
    if (!plans.has(key)) plans.set(key, PF.interconnect(drawingIndex(), path));
    return plans.get(key);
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
    get merged() { return drawingIndex(); },
    get changes() { return changes; },
    get affected() { return affected; },
    get scope() { return scope; },
    get selected() { return selected; },
    get domains() { return domains; },
    get view() { return view; },
    get freshness() { return freshness; },
    get lastDrawing() { return lastDrawing; },
    get changesOnly() { return changesOnly; },
    // Whether any drawing reads a layout. None does until the files are read.
    get layouts() { return !Object.hasOwn(UNAVAILABLE, "layout"); },
    get highlight() { return {nets: highlightNets, ports: highlightPorts, conductors: highlightConductors,
      instances: highlightInstances, followed, snapshot: highlightSnapshot}; },
    mark, link, badge, netLabel, stateOf, edgeState, assemblyWithLayout,
    projection: viewProjection, plan: assemblyPlan, drawnAs, snapshotFor, status,
    select, selectConnection, selectAspect, selectBoundary, selectNet, followNet, followPort, enter, setView,
    reportState, updateReport, selectBom, locateInstance, selectFinding, locateSubject, revealFindings,
    selectionPath, stale: ticket => ticket !== generation,
    empty: showEmpty, notice: showNotice,
    setLayout(size) { lastLayout = size; restoreViewport(); },
    finish(ticket, data) {
      if (ticket !== generation) return;
      Object.assign($("canvas").dataset, {scope, view, domains: domainMask(), render: String(ticket),
        highlighted: String(highlightPorts.size), snapshot: highlightSnapshot, designSnapshot:drawingSnapshot || "current", ...data});
      // One attribute carries the trace to the stylesheet, which is what lets
      // the sheet stand back as a whole while the potential stands forward.
      if (followed) $("canvas").dataset.following = "true"; else delete $("canvas").dataset.following;
      renderHighlightStatus();
      const row=selected.kind==="finding" ? PFValidation.report(current,old,selected.scope).rows.find(row=>row.id===selected.id) : null;
      const evidence=drawingSnapshot==="previous" ? row?.previous : row?.finding;
      const owners=evidence?.coverage || [];
      for(const node of $("canvas").querySelectorAll("[data-instance],[data-placed],[data-port-id]")) {
        const owner=node.dataset.instance || node.dataset.placed || drawingIndex().ports.get(node.dataset.portId)?.instance;
        node.classList.toggle("finding-subject",!!owner && owners.some(path=>PF.within(path,owner)));
      }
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
    } else if (["bom","finding"].includes(selected.kind)) {
      if (!merged.instances.has(selected.scope)) selected = {kind:"instances",id:scope};
    } else if (selected.kind === "boundary") {
      // A boundary access survives a rebuild when the design still resolves it.
      if (!merged.boundaries.has(selected.id)) selected = {kind:"instances", id:scope};
    } else if (selected.kind === "mounting") {
      // A rail, a duct or a bracket survives a rebuild when the layout still has it.
      const arranged = merged.arrangements.get(selected.scope);
      const [what, id] = selected.id.split(/:(.*)/s);
      const kept = what === "rail" ? arranged?.rails?.[id] : what === "duct" ? arranged?.ducts?.[id]
        : arranged?.items?.find(item => item.id === id);
      if (!kept) selected = {kind:"instances", id:scope};
    } else if (selected.kind === "section" || selected.kind === "branch") {
      // A run of harness survives a rebuild when the layout still declares it.
      const loom = PF.loom(merged, scope);
      const kept = selected.kind === "section" ? loom?.sections.some(s => s.id === selected.id)
        : loom?.points.some(p => p.id === selected.id);
      if (!kept) selected = {kind:"instances", id:scope};
    } else if (!merged[selected.kind]?.has(selected.id)) selected = {kind:"instances", id:scope};
    for (const path of expanded) if (!merged.instances.has(path)) expanded.delete(path);
    for (const key of viewports.keys()) if (!merged.instances.has(key.split("|")[0])) viewports.delete(key);
    $("summary").textContent = design.root;
    document.title = `${design.root} — Pathfinder`;
    $("comparison").hidden = !previous;
    $("comparison-legend").hidden = !previous;
    const counts = Object.values(changes).flatMap(values => [...values.values()]);
    $("diff-summary").textContent = `Compared with previous build: ${counts.filter(x=>x==="added").length} added · ${counts.filter(x=>x==="removed").length} removed · ${counts.filter(x=>x==="changed").length} changed records`;
  }
  function selectionPath() {
    if (["bom","finding"].includes(selected.kind)) return selected.scope;
    // A boundary belongs to the module whose boundary it is, wherever it is
    // drawn: selecting CAB-1's connector from the stand root selects CAB-1.
    if (selected.kind === "boundary") return merged.boundaries.get(selected.id)?.scope || scope;
    if (selected.kind === "section" || selected.kind === "branch") return scope;
    if (selected.kind === "mounting") return selected.scope;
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
    rememberViewport();drawingSnapshot=null;lastProjection=null;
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
      // The tree is one of the sheets a trace is read on, not a separate index
      // of the design: it marks every branch the potential passes through, so
      // the path down to traced hardware is readable without opening anything.
      const row = el("div", undefined, `tree-row ${selectedPath === instance.path ? "selected" : ""} ` +
        `${highlightInstances.has(instance.path) ? "on-trace" : ""}`);
      row.dataset.path = instance.path;
      function control(text, action, className, actionName, label) {
        const node = button(text, action, className);
        node.dataset.treePath = instance.path; node.dataset.treeAction = actionName;
        node.setAttribute("aria-label", label); node.title = label;
        return node;
      }
      const choose = control(undefined, () => inspectInDrawing("instances", instance.path),
        `tree-select ${instance.aspects?.assembly ? "assembly" : ""} ${mark("instances",instance.path)}`, "select", `Select ${instance.path}`);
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
  function snapshotFor(kind, id) { return drawingSnapshot==="previous" && old?.[kind]?.has(id) ? old : mark(kind,id) === "removed" ? old : current; }
  // The drawing at rest: nothing followed, nothing standing back.
  function resetTrace() {
    highlightNets = new Set(); highlightPorts = new Set(); highlightConductors = new Set();
    highlightInstances = new Set(); followed = null;
  }
  // Following a potential: everything the node reaches, wherever it goes. A
  // conductor belongs to it only when both its ends are on the node, because a
  // wire that leaves the potential is not part of it. Which hardware is on it
  // is derived rather than stated — a piece of hardware is on the potential
  // because one of its contacts or one of its conductors is, never because of
  // what it is called.
  function nodeHighlight(idx, nets) {
    highlightSnapshot = idx === old ? "previous" : "current";
    highlightNets = new Set(); highlightPorts = new Set(); highlightConductors = new Set();
    highlightInstances = new Set();
    for (const net of nets) {
      const node = idx.netNode.get(net);
      for (const n of node?.nets || []) highlightNets.add(n);
      for (const p of node?.ports || []) highlightPorts.add(p);
    }
    for (const conductor of idx.conductors.values())
      if (highlightNets.has(conductor.a.net) && highlightNets.has(conductor.b.net)) highlightConductors.add(conductor.instance);
    const reach = path => { while (path) { highlightInstances.add(path); path = idx.instances.get(path)?.parent; } };
    for (const id of highlightPorts) reach(idx.ports.get(id)?.instance);
    for (const path of highlightConductors) reach(path);
    followed = highlightNets.size ? nets[0] || null : null;
  }
  // A connection is a view-level object: the physical run a drawing shows,
  // rather than one arbitrary net or conductor inside it.
  function selectConnection(edge) {
    const removed = edge.nets.some(id => mark("nets",id) === "removed") || edge.conductors.some(id => mark("instances",id) === "removed");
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
    const access = merged.boundaries.get(id);
    if (!access) return;
    // A single piece of exposed hardware is selected just like that same
    // component elsewhere. Groups spanning several parts keep their contact view.
    if (access.owners.length === 1 && merged.instances.has(access.owners[0]))
      return select("instances", access.owners[0]);
    selected = {kind:"boundary", id};
    revealAncestors(selectionPath());
    renderDetail(); renderTree(); renderCanvas(); scrollTreeTo(selectionPath());
  }
  function selectNet(nets) {
    nodeHighlight(snapshotFor("nets",nets[0]),nets);
    selected = {kind:"nets",id:nets[0]};
    renderDetail(); renderTree(); renderCanvas();
  }
  function followNet(id) {
    nodeHighlight(snapshotFor("nets", id), [id]);
    PFInspector.refreshHighlight(ctx); renderTree(); renderCanvas();
  }
  // A contact, wherever it is drawn — a pin on a sheet, a cavity on a face, a
  // terminal point on a placed part. Choosing one follows its potential and
  // opens the part it belongs to, because that is the one gesture the reader
  // makes: this pin, where does it go, and what am I holding while it goes
  // there. The contact table stays on screen to take the next one.
  function followPort(id) {
    const idx = snapshotFor("ports", id), port = idx?.ports.get(id);
    if (!port) return;
    selected = {kind: "instances", id: port.instance};
    nodeHighlight(idx, [port.net]);
    revealAncestors(port.instance);
    renderDetail(); renderTree(); renderCanvas(); scrollTreeTo(port.instance);
  }
  function select(kind,id,boundary = false) {
    selected = {kind,id,boundary}; const idx = snapshotFor(kind,id);
    const record = idx?.[kind].get(id);
    if (record && kind !== "instances") {
      const nets = kind === "ports" ? [record.net] : kind === "nets" ? [id] : kind === "nodes" ? record.nets : [];
      nodeHighlight(idx,nets);
    }
    // Choosing hardware changes what the panel describes and nothing else. The
    // potential being followed is the reader's place in the design: it is not
    // a casualty of reading the parts it passes through, and the first click
    // of a double-click never disturbs it.
    revealAncestors(selectionPath());
    renderDetail(); renderTree(); renderCanvas(); scrollTreeTo(selectionPath());
  }
  function enter(path) {
    rememberViewport();drawingSnapshot=null;lastProjection=null;
    scope = path; selected = {kind:"instances",id:path}; revealAncestors(path, true);
    renderTree(); renderViewChoice(); renderDetail(); renderCanvas(); scrollTreeTo(path);
  }
  // Opening something by double-click goes to a drawing of it. A part with no
  // layout to show — a cable, a splice — would open on an empty page, so it
  // opens on its schematic, which is the drawing it does have.
  function open(path) {
    if (view === "layout" && PFLayout.capability(ctx, path).provider === "none") view = lastDrawing = "schematic";
    enter(path);
  }
  // Changing the view changes the question, never the answer already found: the
  // selection and the followed potential are the reader's place in the design.
  function setView(name) {
    if (!Object.hasOwn(VIEWS, name) || Object.hasOwn(UNAVAILABLE, name) || name === view) return;
    rememberViewport();
    view = name;
    if (!isReportView(name)) lastDrawing = name;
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
  function renderDetail() {
    const centralValidation=view==="validation", inspector=document.querySelector(".inspector");
    inspector.hidden=centralValidation;
    document.querySelector(".workspace").classList.toggle("validation-focus",centralValidation);
    if (!centralValidation) PFInspector.render(ctx);
  }
  function applyZoom() {
    if (!lastLayout) return;
    const canvas = $("canvas");
    clearTimeout(settleZoom); shownZoom = zoom;
    canvas.style.transform = ""; canvas.style.willChange = "";
    Object.assign($("zoom-extent").style, {left:"", top:""});
    canvas.setAttribute("viewBox",`0 0 ${lastLayout.width} ${lastLayout.height}`);
    canvas.style.width = `${lastLayout.width*zoom}px`; canvas.style.height = `${lastLayout.height*zoom}px`;
    // One screen pixel in drawing units: the floor under the thinnest strokes.
    canvas.style.setProperty("--hairline", `${1/zoom}px`);
  }
  // Zooming holds one point still — the pointer for the wheel, the centre of the
  // view for the buttons — so whatever is being read stays where it was. The
  // drawing is drawn at the zoom factor, so a client offset is zoom times a
  // point in the graph's own coordinates.
  //
  // Redrawing a large sheet at a new size restyles and repaints every element
  // in it, which is far too slow to do once per wheel tick. While the wheel is
  // turning, the sheet already drawn is scaled as a picture (shownZoom), which
  // the compositor does for free; once the wheel rests, the sheet is redrawn
  // at the zoom it arrived at, crisp again.
  function zoomTo(next, clientX, clientY, preview = false) {
    const stage = $("components"), canvas = $("canvas");
    next = Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, next));
    if (!lastLayout) { zoom = shownZoom = next; return; }
    if (Math.abs(next - shownZoom) < 1e-4) return;
    const bounds = stage.getBoundingClientRect();
    const x = clientX ?? bounds.left + stage.clientWidth/2, y = clientY ?? bounds.top + stage.clientHeight/2;
    const before = canvas.getBoundingClientRect();
    const held = {x:(x - before.left)/shownZoom, y:(y - before.top)/shownZoom};
    if (preview) {
      shownZoom = next;
      canvas.style.willChange = "transform"; canvas.style.transformOrigin = "0 0";
      canvas.style.transform = `scale(${shownZoom/zoom})`;
      clearTimeout(settleZoom); settleZoom = setTimeout(commitZoom, 180);
    } else { zoom = next; applyZoom(); }
    const after = canvas.getBoundingClientRect();
    // A transform alone does not reliably widen the scroll range in every
    // Chromium build, so the scaled picture's far corner is marked by an
    // element in the flow of layout; otherwise the scroll set below is clamped
    // and the point held drifts once it is near that corner.
    if (preview) Object.assign($("zoom-extent").style, {
      left:`${after.right - bounds.left - stage.clientLeft + stage.scrollLeft - 1}px`,
      top:`${after.bottom - bounds.top - stage.clientTop + stage.scrollTop - 1}px`});
    stage.scrollLeft += after.left + held.x*shownZoom - x;
    stage.scrollTop += after.top + held.y*shownZoom - y;
  }
  // The picture and the redrawn sheet share their top-left corner, so the
  // redraw lands exactly where the picture was.
  function commitZoom() {
    if (shownZoom === zoom) return;
    const stage = $("components"), canvas = $("canvas");
    const before = canvas.getBoundingClientRect();
    zoom = shownZoom; applyZoom();
    const after = canvas.getBoundingClientRect();
    stage.scrollLeft += after.left - before.left;
    stage.scrollTop += after.top - before.top;
  }
  // A sheet keeps where it was left, per scope, drawing, and domain set: coming
  // back to a drawing should return to the part of it that was being read, and
  // two drawings of one scope have no reason to share a corner of the paper.
  // A sheet seen for the first time opens whole where it can be read whole,
  // never above actual size, so the first look is all of it, not one corner.
  function rememberViewport() {
    if (isReportView()) {
      const host = $("report"); Object.assign(reportState(), {top:host.scrollTop, left:host.scrollLeft});
      return;
    }
    if (!shownViewport || !lastLayout) return;
    const stage = $("components");
    viewports.set(shownViewport, {zoom: shownZoom, left: stage.scrollLeft, top: stage.scrollTop});
  }
  function restoreViewport() {
    const key = viewportKey();
    if (key === shownViewport) { applyZoom(); return; }
    shownViewport = key;
    const saved = viewports.get(key);
    if (!saved) { fitToView(OPEN_ZOOM); return; }
    zoom = saved.zoom; applyZoom();
    $("components").scrollTo(saved.left, saved.top);
  }
  function fitToView(floor = MIN_ZOOM) {
    if (!lastLayout) return;
    const stage = $("components");
    zoom = Math.max(floor, Math.min(1,(stage.clientWidth-20)/lastLayout.width,(stage.clientHeight-20)/lastLayout.height));
    applyZoom(); stage.scrollTo(0,0);
  }
  function renderHighlightStatus() {
    const status = $("highlight-status");
    status.hidden = !highlightPorts.size && !highlightNets.size;
    if (status.hidden) return;
    const idx = highlightSnapshot === "previous" ? old : current;
    const owners = new Set([...highlightPorts].map(id=>idx?.ports.get(id)?.instance).filter(Boolean));
    // The trace names the potential in full — a name cut down to its last word
    // is not an identity — and the name is the way into the net's own record.
    // One control, where the trace is reported, rather than one in every row
    // of every table that happens to mention a net.
    const name = button(netLabel(followed), () => select("nets", followed), "link net-link");
    name.title = `Open net details: ${netLabel(followed)}`;
    $("highlight-summary").replaceChildren(document.createTextNode("Following "), name,
      document.createTextNode(` · ${highlightPorts.size} ports across ${owners.size} objects` +
        (highlightSnapshot === "previous" ? " (previous build)" : "")));
  }
  // Both views are offered at every scope. Whether this scope has the data to
  // answer either is the view's own business to report: a control that vanished
  // when the answer was "nothing recorded" would hide the question as well.
  function renderViewChoice() {
    const focused = document.activeElement;
    const restore = focused?.dataset?.viewChoice || focused?.dataset?.domainChoice;
    $("view-choices").replaceChildren(...Object.entries(VIEWS).filter(([name]) => !isReportView(name)).map(([name,label]) => {
      const choice = button(label, () => setView(name), "toolbar-choice");
      choice.dataset.viewChoice = name;
      choice.setAttribute("aria-pressed", String(view === name));
      if (Object.hasOwn(UNAVAILABLE, name)) { choice.disabled = true; choice.title = UNAVAILABLE[name]; }
      return choice;
    }));
    for(const name of Object.keys(reportProviders))
      $(`${name}-choice`).setAttribute("aria-pressed",String(view===name));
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
    const capability = view === "layout" ? PFLayout.capability(ctx, scope) : null;
    renderViewContext(capability);
    renderLegend(capability);
  }
  // The scope's own name for what is being shown. The renderers describe their
  // content; naming the view and the scope is the shell's job.
  function renderViewContext(capability) {
    const identity = PF.identity(merged.instances.get(scope));
    $("view-context").textContent = [identity.type, VIEWS[view], capability?.label, !isReportView() && drawingSnapshot==="previous" ? "Previous build" : null].filter(Boolean).join(" · ");
  }
  function renderLegend(capability) {
    $("drawing-legend").hidden = isReportView();
    for (const domain of PF.DOMAINS)
      document.querySelector(`.legend-domain.${domain}`).hidden = !domains.has(domain);
    // Wire colours are authored material, painted when the electrical domain is
    // read on its own. Beside fluidic lines the domain colour is what tells the
    // two apart, so the combined view draws every electrical connection in it.
    const wired = domains.has("electrical") && view === "schematic";
    const coloured = wired && !domains.has("fluidic");
    document.querySelector(".legend-domain.electrical").textContent =
      coloured ? "Wire colours · grey if unspecified" : "Electrical";
    $("legend-logical").hidden = !wired;
    $("legend-logical").classList.toggle("domain-ink", wired && !coloured);
    // The schematic shows the key for a contact that joins only in a state
    // when it draws one; no other view draws one.
    if (view !== "schematic") $("legend-conditional").hidden = true;
    // A legend names what is actually on the sheet, so which representation
    // Layout chose decides which physical keys are worth showing.
    $("legend-route").hidden = capability?.provider !== "loom";
    // A carrier key is earned by a carrier being drawn in that colour. Naming
    // a pipe on a sheet with no pipe on it would be a claim about the design.
    const carriers = capability?.provider === "interconnections" ? capability.plan.carriers : [];
    const inks = new Set(carriers.map(carrier => {
      const material = PFLayout.material(ctx, carrier);
      return material === "pipe" ? "pipe" : carrier.kind === "harness" ? "harness" : material;
    }));
    for (const ink of ["harness", "wiring", "pipe"]) $(`legend-${ink}`).hidden = !inks.has(ink);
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
    const isReport = isReportView();
    $("components").hidden = isReport; $("report").hidden = !isReport;
    for (const id of ["zoom-in", "zoom-out", "fit"]) $(id).hidden = isReport;
    if (isReport) {
      // Hide the canvas and invalidate its active viewport slot, so returning
      // restores the saved drawing even if no other drawing ran in between.
      shownViewport = null;
      return reportProviders[view].render(ctx, ticket);
    }
    if (view === "layout") return PFLayout.render(ctx, ticket);
    await PFSchematic.render(ctx, ticket);
  }
  $("show-all-domains").addEventListener("click",()=>setDomains(PF.DOMAINS));
  for(const name of Object.keys(reportProviders))
    $(`${name}-choice`).addEventListener("click",()=>setView(name));
  $("report").addEventListener("scroll",()=>{
    if (isReportView()) Object.assign(reportState(), {top:$("report").scrollTop,left:$("report").scrollLeft});
  });
  $("search").addEventListener("input",renderSearch);
  $("changes-only").addEventListener("change",()=>{changesOnly=$("changes-only").checked;renderTree();renderCanvas();});
  function clearHighlight() {
    const followed = ["connection","section","branch"].includes(selected.kind);
    if (!highlightNets.size && !highlightPorts.size && !followed) return;
    resetTrace();
    renderTree();
    // The connection that was followed is part of the same gesture, so clearing
    // returns the drawing to its unselected state instead of leaving one edge marked.
    if (followed) { selected = {kind:"instances", id:scope}; renderDetail(); }
    PFInspector.refreshHighlight(ctx);
    renderCanvas();
  }
  $("clear").addEventListener("click",clearHighlight);
  document.addEventListener("keydown",event=>{
    // A key pressed between two clicks makes them two clicks: releasing a
    // trace and choosing the same wire again is not asking to open it.
    lastRelease = null;
    if (event.key === "Escape" && !event.target.matches("input,select,textarea")) clearHighlight();
  });
  $("zoom-in").addEventListener("click",()=>zoomTo(shownZoom*1.25));
  $("zoom-out").addEventListener("click",()=>zoomTo(shownZoom/1.25));
  $("fit").addEventListener("click",() => fitToView());
  // The drawing is browsed the way any graphical canvas is: the wheel zooms
  // about the pointer, and a right drag pans, so a large sheet never needs a
  // scrollbar and the left button stays free to select. Scrollbars stay
  // available for anyone who prefers them.
  const stage = $("components");
  stage.addEventListener("wheel",event=>{
    if (!lastLayout || !event.deltaY) return;
    event.preventDefault();
    const unit = event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? stage.clientHeight : 1;
    zoomTo(shownZoom*Math.exp(-event.deltaY*unit*.0015),event.clientX,event.clientY,true);
  },{passive:false});
  // Double-clicking anything marked data-open opens its drawing. The pair of
  // clicks is recognised here rather than taken from the browser: the first
  // click redraws the sheet, and a browser counts a second click as a double
  // only when it lands on the element the first one pressed, which by then
  // has been replaced. So two clicks count as one double-click when they come
  // close together in time and place and land on the same openable thing,
  // whatever happened to the elements in between. Taking the second click
  // before it reaches the sheet also spares a redraw of a selection about to
  // be left behind.
  //
  // The pair is read from pointer releases, which always reach whatever is
  // under the pointer; a click whose press was redrawn away may instead be
  // given to the sheet itself. The click that follows an opening release is
  // swallowed, so it does not also select something in the drawing just opened.
  const DOUBLE_MS = 500, DOUBLE_PX = 6;
  let lastRelease = null, opened = false;
  const openable = event => {
    const at = target => target?.closest?.("[data-open]")?.dataset.open;
    return (event.target.isConnected && at(event.target)) || at(document.elementFromPoint(event.clientX,event.clientY));
  };
  $("canvas").addEventListener("pointerup",event=>{
    if (event.button !== 0) return;
    // A pair belongs to one drawing: a release on the sheet just opened
    // never completes a pair begun on the sheet it replaced.
    const path = openable(event), previous = lastRelease;
    lastRelease = path ? {path, scope, view, time:event.timeStamp, x:event.clientX, y:event.clientY} : null;
    if (!path || !merged.instances.has(path) || !previous || previous.path !== path ||
      previous.scope !== scope || previous.view !== view ||
      event.timeStamp - previous.time > DOUBLE_MS ||
      Math.hypot(event.clientX - previous.x, event.clientY - previous.y) > DOUBLE_PX) return;
    lastRelease = null; opened = true; open(path);
  },true);
  $("canvas").addEventListener("click",event=>{
    if (!opened) return;
    opened = false; event.stopPropagation();
  },true);
  // A release that opens nothing must not leave the next click swallowed.
  $("canvas").addEventListener("pointerdown",()=>{ opened = false; },true);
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
  function setFreshness(next) {
    if(PF.stable(next)===PF.stable(freshness))return;
    freshness=next;
    const banner=$("build-freshness");banner.hidden=["ready","offline"].includes(next.state);
    banner.dataset.state=next.state;
    banner.textContent=next.state==="failed" ? `Build failed — showing the last good design. ${next.error || ""}`
      : next.state==="building" ? "Building — showing the last good design and its checks."
      : "Build freshness unavailable — displayed checks may be stale.";
    renderDetail();if(view==="validation")renderCanvas();
  }
  refreshIndex();
  // A design may still declare the lens it was written for. That seeds the
  // domains once, at the door; from then on the toggles say what is shown, and
  // no later rebuild or navigation quietly re-applies the author's choice.
  domains = PF.initialDomains(merged, design.root);
  renderTree();renderViewChoice();renderDetail();renderCanvas();
  if(location.protocol === "http:" || location.protocol === "https:") {
    let content=PF.stable(design);
    async function readStatus() {
      const response=await fetch(new URL("build-status.json",location.href),{cache:"no-store"});
      if(response.status===404)return null; // Static servers and older exporters.
      if(!response.ok)throw new Error(`Build status HTTP ${response.status}`);
      if(!response.headers.get("content-type")?.includes("application/json"))return null;
      const value=await response.json();
      if(value.version!==1 || !["ready","building","failed"].includes(value.state) || typeof value.revision!=="string")
        throw new Error("Invalid build status");
      return value;
    }
    async function poll() {
      try {
        const before=await readStatus();
        const response=await fetch(new URL("design.json",location.href),{cache:"no-store"});
        if(!response.ok)throw new Error(`HTTP ${response.status}`);
        const next=await response.json();
        if(next.version!==PF.IR_VERSION || next.root!==design.root || !["instances","ports","nets"].every(kind=>Array.isArray(next[kind])))
          throw new Error("Invalid design graph");
        const after=before ? await readStatus() : null;
        if(before && (!after || before.revision!==after.revision)) {
          setFreshness({state:"building"});return;
        }
        const fingerprint=PF.stable(next);
        if(fingerprint!==content && (!after || after.state==="ready")) {
          design=next;content=fingerprint;rememberViewport();refreshIndex();renderTree();renderSearch();
          highlightNets.clear();highlightPorts.clear();highlightConductors.clear();renderDetail();renderCanvas();
        }
        setFreshness(after || {state:"unknown"});
        $("live").textContent=after?.state==="failed" ? "Live · build failed" : "Live · checking every second";
      } catch(error) {
        setFreshness({state:"unavailable",error:String(error)});$("live").textContent="Live paused · retrying";
      } finally {setTimeout(poll,1000);}
    }
    setTimeout(poll,1000);
  }
})();
