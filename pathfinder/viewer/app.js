"use strict";
(() => {
  const $ = id => document.getElementById(id);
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
  const lensByScope = new Map();
  const activeLens = () => lensByScope.get(scope) || PF.defaultLens(merged,scope);
  let highlightNets = new Set(), highlightPorts = new Set(), highlightSegments = new Set();
  let traceResult = null, highlightSnapshot = "current", changesOnly = false, generation = 0, zoom = 1, lastLayout, lastProjection;
  const MIN_ZOOM = .1, MAX_ZOOM = 4, PAN_THRESHOLD = 4;
  const elk = new ELK();
  const short = (value, n = 42) => value.length > n ? value.slice(0, n - 1) + "…" : value;
  const mark = (kind, id) => changes[kind]?.get(id) || "";
  const el = (tag, text, className) => {
    const element = document.createElement(tag);
    if (text !== undefined) element.textContent = text;
    if (className) element.className = className;
    return element;
  };
  function button(text, action, className = "link") {
    const item = el("button", text, className); item.type = "button"; item.addEventListener("click", action); return item;
  }
  function link(kind, id, label = id) {
    const item = button(label, () => select(kind, id));
    item.title = id;
    return item;
  }
  const localName = path => String(path).split("/").at(-1);
  const netLabel = id => merged.nets.get(id)?.name || localName(id);
  function badge(kind, id) {
    const state = mark(kind, id);
    return el("span", state ? `${{added:"+",removed:"−",changed:"~"}[state]} ${state}` : "", `diff-mark ${state}`);
  }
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
    lastProjection = null;
    if (!merged.instances.has(scope)) scope = design.root;
    if (selected.kind === "connection") {
      if (!selected.edge?.nets.every(net => merged.nets.has(net))) selected = {kind:"instances", id:scope};
    } else if (!merged[selected.kind]?.has(selected.id)) selected = {kind:"instances", id:scope};
    for (const path of expanded) if (!merged.instances.has(path)) expanded.delete(path);
    for (const path of lensByScope.keys()) if (!merged.instances.has(path)) lensByScope.delete(path);
    $("summary").textContent = `${design.root} · ${design.instances.length} instances · ${design.ports.length} ports · ${design.nodes.length} nodes`;
    document.title = `${design.root} — Pathfinder`;
    $("comparison").hidden = !previous;
    $("comparison-legend").hidden = !previous;
    $("trace-snapshot").options[1].disabled = !previous;
    const counts = Object.values(changes).flatMap(values => [...values.values()]);
    $("diff-summary").textContent = `Compared with previous build: ${counts.filter(x=>x==="added").length} added · ${counts.filter(x=>x==="removed").length} removed · ${counts.filter(x=>x==="changed").length} changed records`;
    $("port-options").replaceChildren(...merged.design.ports.map(p => {const item=el("option"); item.value=p.id; return item;}));
  }
  function selectionPath() {
    if (selected.kind === "connection") {
      const socket = lastProjection?.sockets.get(selected.edge?.a);
      const box = socket && !socket.box.startsWith("@boundary") && !socket.box.startsWith("junction:") ? socket.box : scope;
      return selected.edge?.carrier || box;
    }
    const record = merged[selected.kind].get(selected.id);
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
      if (instance.kind === "module") {
        const open = control("→", () => enter(instance.path), "tree-open", "open", `Open drawing ${instance.path}`);
        open.dataset.openInstance = instance.path; row.appendChild(open);
      } else row.appendChild(el("span", undefined, "tree-spacer"));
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
    highlightNets = new Set(); highlightPorts = new Set(); highlightSegments = new Set(); traceResult = null;
    for (const net of nets) {
      const node = idx.netNode.get(net);
      for (const n of node?.nets || []) highlightNets.add(n);
      for (const p of node?.ports || []) highlightPorts.add(p);
    }
    for (const s of idx.design.segments) if (highlightNets.has(s.a) && highlightNets.has(s.b)) highlightSegments.add(s.id);
    $("trace-result").replaceChildren();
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
    scope = path; selected = {kind:"instances",id:path}; revealAncestors(path, true);
    renderTree(); renderDetail(); renderCanvas(); scrollTreeTo(path);
  }
  function refs(container, title, kind, ids) {
    if (!ids.length) return;
    container.appendChild(el("h3",title)); const list = el("ul",undefined,"record-list");
    for (const id of ids) {
      const item=el("li"); item.append(link(kind,id,kind === "nets" ? netLabel(id) : id),badge(kind,id)); list.appendChild(item);
    }
    container.appendChild(list);
  }
  function renderConnectionDetail(panel) {
    const edge = selected.edge, carrier = edge.carrier ? merged.instances.get(edge.carrier) : null;
    const unit = edge.domain === "fluidic" ? "line" : "conductor";
    const plural = count => `${count} ${count === 1 ? unit : unit + "s"}`;
    panel.replaceChildren();
    $("detail-title").textContent = edge.label;
    const state = [...edge.segments.map(id=>mark("segments",id)), ...edge.nets.map(id=>mark("nets",id))].find(Boolean) || "";
    panel.appendChild(el("span", state ? `${{added:"+",removed:"−",changed:"~"}[state]} ${state}` : "", `diff-mark ${state}`));
    panel.appendChild(el("p", `${carrier ? PF.identity(carrier).type : edge.bundle ? "Bundle" : "Connection"} · ${edge.domain === "fluidic" ? "Fluidic" : "Electrical"} · ${plural(edge.conductors)}`, "detail-identity"));
    if (carrier?.doc) for (const paragraph of PF.paragraphs(carrier.doc)) panel.appendChild(el("p", paragraph, "doc-text"));
    for (const [label, socketId] of [["From", edge.a], ["To", edge.b]]) {
      const socket = lastProjection?.sockets.get(socketId);
      if (!socket) continue;
      const row = el("p", undefined, "hint"), boundary = socket.box.startsWith("@boundary");
      const box = boundary ? scope : socket.box;
      row.append(document.createTextNode(`${label}: `));
      if (merged.instances.has(box)) row.appendChild(link("instances", box, localName(box) + (boundary ? " (this drawing)" : "")));
      else row.append(document.createTextNode(localName(socket.box)));
      row.append(document.createTextNode(` · ${socket.name}`));
      panel.appendChild(row);
    }
    if (edge.bundle) panel.appendChild(el("p", `Interface ${edge.bundle}. The ${unit}s below stay bundled on this sheet because the connection reaches a product drawn elsewhere.`, "hint"));
    if (carrier) {
      panel.appendChild(link("instances", carrier.path, `Carried by ${localName(carrier.path)}`));
      if (carrier.kind === "module") panel.appendChild(button("Open connection drawing", ()=>enter(carrier.path)));
    }
    const rows = PF.conductors(merged, edge);
    panel.appendChild(el("h3", `${unit[0].toUpperCase()}${unit.slice(1)}s (${rows.length})`));
    const list = el("ul", undefined, "record-list");
    for (const row of rows) {
      const item = el("li");
      item.appendChild(el("span", row.name, "conductor-name"));
      const facts = [row.attrs.colour, quantity(row.attrs.gauge), quantity(row.attrs.length), row.kind].filter(Boolean);
      if (facts.length) item.appendChild(el("span", facts.join(" · "), "conductor-meta"));
      const nets = el("span", undefined, "conductor-nets");
      for (const net of row.nets) nets.append(link("nets", net, netLabel(net)), badge("nets", net));
      item.appendChild(nets);
      if (row.segment) item.appendChild(badge("segments", row.segment));
      list.appendChild(item);
    }
    panel.appendChild(list);
  }
  const quantity = value => value && typeof value === "object" && "value" in value ? `${value.value} ${value.unit || ""}`.trim() : "";
  function renderDetail() {
    const panel = $("detail");
    if (selected.kind === "connection" && selected.edge) return renderConnectionDetail(panel);
    const {kind,id} = selected, record = merged[kind].get(id);
    $("detail-title").textContent = id; panel.replaceChildren();
    panel.appendChild(badge(kind,id));
    if (!record) return;
    if (kind === "instances") {
      const identity = PF.identity(record), domains = PF.instanceDomains(merged,id);
      panel.appendChild(el("p",identity.type,"detail-identity"));
      if (identity.purpose) panel.appendChild(el("p",identity.purpose,"detail-purpose"));
      if (selected.boundary) panel.appendChild(el("p","These are this module’s exposed connections to its parent drawing, not an additional component.","hint"));
      const chosen = PF.symbolFor(merged,record,activeLens()), placed = drawnAs(id);
      if (placed?.grouped) {
        panel.appendChild(el("p", "Independent domain drawings of one physical component.", "hint"));
        for (const part of placed.parts) panel.appendChild(el("p",
          `${PF.lenses[part.domain].label}: ${part.symbol?.drawn ? part.symbol.name : "labelled box"}` +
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
      panel.appendChild(el("p",domains.length ? `Connections: ${domains.map(d=>d === "electrical" ? "Electrical" : "Fluidic").join(" · ")}` : "No connection ports", "hint"));
      if (record.kind === "module") panel.appendChild(button("Open module",()=>enter(id)));
      if (record.parent) panel.appendChild(link("instances",record.parent,"Parent: "+record.parent));
      refs(panel,"Ports","ports", (merged.instancePorts.get(id)||[]).map(p=>p.id));
      for (const [name,binding] of Object.entries(record.io || {})) refs(panel,`IO · ${name}`,"nets",PF.bindingNets(merged,binding));
    } else if (kind === "ports") {
      panel.appendChild(link("instances",record.instance));
      refs(panel,"Net","nets",[record.net]);
      panel.append(button("Use as start",()=>setEndpoint("from",id)),button("Use as end",()=>setEndpoint("to",id)));
    } else if (kind === "nets") {
      const idx = snapshotFor(kind,id), node = idx.netNode.get(id);
      if (node) {
        refs(panel,"Node","nodes",[node.id]);
        refs(panel,`Connected ports (${node.ports.length})`,"ports",node.ports);
      }
    } else if (kind === "nodes") {
      refs(panel,"Member nets","nets",record.nets); refs(panel,"Member ports","ports",record.ports);
    } else if (kind === "segments") {
      refs(panel,"Endpoints","nets",[record.a,record.b]); refs(panel,"Owner","instances",[record.owner]);
    }
    const technical = el("details",undefined,"technical-record");
    technical.append(el("summary","Technical details"),el("pre",JSON.stringify(record,null,2))); panel.appendChild(technical);
    if (mark(kind,id) === "changed") {
      const fields = PF.changedKeys(old[kind].get(id),record);
      const geometryChanged = kind === "instances" && Object.values(record.symbol || {}).some(ref=>
        PF.stable(old.symbols.get(ref.name)) !== PF.stable(current.symbols.get(ref.name)));
      if (geometryChanged) panel.appendChild(el("p","Symbol geometry changed." + (!fields.length ? " Ports, nets, and connections are unchanged." : ""),"hint"));
      if (!geometryChanged && fields.length && fields.every(field=>field === "doc"))
        panel.appendChild(el("p","Only the documentation changed. Ports, nets, and connections are unchanged.","hint"));
      const details = el("details"), summary = el("summary","Previous value"); details.append(summary,el("pre",JSON.stringify(old[kind].get(id),null,2))); panel.appendChild(details);
    }
  }
  function setEndpoint(which,id) {
    $("route").open = true;
    $("trace-"+which).value = id;
    if (mark("ports",id) === "removed") $("trace-snapshot").value="previous";
  }
  function runTrace() {
    const idx = $("trace-snapshot").value === "previous" ? old : current;
    traceResult = idx ? PF.trace(idx,$("trace-from").value.trim(),$("trace-to").value.trim()) : {error:"No previous build loaded."};
    highlightSnapshot = idx === old ? "previous" : "current";
    highlightNets = new Set(traceResult.nets || []); highlightPorts = new Set(traceResult.ports || []); highlightSegments = new Set(traceResult.segments || []);
    const panel = $("trace-result"); panel.replaceChildren();
    if (traceResult.error) panel.appendChild(el("p",traceResult.error));
    else {
      panel.appendChild(el("p",`${traceResult.ports.length} ports · ${traceResult.segments.length} segments · ${traceResult.nets.length} nets on the shortest physical route (${highlightSnapshot}).`));
      const list=el("ol");
      for (const step of traceResult.steps) {const item=el("li"); item.appendChild(button(`${step.kind.slice(0,-1)} · ${step.id}`,()=>{
        selected=step; renderDetail();
        const r=idx[step.kind].get(step.id); const owner=r.instance || r.owner;
        if(owner) {scope=r.instance ? merged.instances.get(owner)?.parent || scope : owner; revealAncestors(selectionPath()); renderTree(); renderCanvas(); scrollTreeTo(selectionPath());}
      })); list.appendChild(item);}
      panel.appendChild(list);
    }
    renderCanvas();
  }
  function svg(tag, attrs = {}, text) {
    const node = document.createElementNS("http://www.w3.org/2000/svg",tag);
    for (const [key,value] of Object.entries(attrs)) node.setAttribute(key,String(value));
    if (text !== undefined) node.textContent=text;
    return node;
  }
  function activate(node, action) {
    node.setAttribute("tabindex","0"); node.setAttribute("role","button"); node.addEventListener("click",action);
    node.addEventListener("keydown",e=>{if(e.key === "Enter" || e.key === " "){e.preventDefault();action();}});
  }
  function stateOf(kind, ids) {
    const states=ids.map(id=>mark(kind,id));
    return states.includes("added") ? "added" : states.includes("removed") ? "removed" : states.includes("changed") ? "changed" : "";
  }
  function edgeState(edge) { return stateOf("segments",edge.segments) || stateOf("nets",edge.nets) || stateOf("nodes",edge.nets.map(n=>current.netNode.get(n)?.id || old?.netNode.get(n)?.id)); }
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
    $("highlight-summary").textContent = traceResult
      ? `Route highlighted · ${highlightPorts.size} ports · ${traceResult.segments.length} segments`
      : `${circuit}${highlightPorts.size} ports across ${owners.size} objects${highlightSnapshot === "previous" ? " (previous build)" : ""}`;
  }
  function renderLens(projection) {
    const lens = activeLens(), domain = PF.lenses[lens].domain;
    $("lens").value = lens;
    $("default-lens").hidden = !lensByScope.has(scope);
    $("default-lens").title = `Default: ${PF.lenses[PF.defaultLens(merged,scope)].label}`;
    $("lens-context").textContent = `${PF.identity(merged.instances.get(scope)).type} · ${domain ? (domain === "electrical" ? "Electrical" : "Fluidic") : "All domains"} connectivity view`;
    for (const d of ["electrical","fluidic"]) document.querySelector(`.legend-domain.${d}`).hidden = !!domain && domain !== d;
    const messages = [];
    if (projection.hidden.boxes || projection.hidden.edges) messages.push(`${projection.hidden.boxes} objects and ${projection.hidden.edges} connections hidden by this lens.`);
    const record = merged[selected.kind]?.get(selected.id);
    const domains = selected.kind === "instances" ? PF.instanceDomains(merged,selected.id) :
      selected.kind === "connection" ? [selected.edge?.domain].filter(Boolean) :
      [record?.domain || merged.nets.get(record?.a)?.domain].filter(Boolean);
    if (domain && domains.length && !domains.includes(domain)) messages.push("Selection is outside this lens; its details remain available.");
    if (domain) {
      const idx = highlightSnapshot === "previous" ? old : current;
      const hiddenPorts = [...highlightPorts].filter(id=>{const p=idx?.ports.get(id); return p && PF.within(p.instance,scope) && p.domain !== domain;}).length;
      if (hiddenPorts) messages.push(`${hiddenPorts} highlighted ports in this module are in the other domain.`);
    }
    $("lens-hidden").textContent = messages.join(" "); $("lens-notice").hidden = !messages.length;
    $("lens-empty").hidden = !!projection.boxes.length;
    $("lens-empty").textContent = `No objects to show in the ${PF.lenses[lens].label.toLowerCase()} lens. Try System overview or another module.`;
    $("canvas").setAttribute("aria-label",`${PF.lenses[lens].label} of ${scope}`);
  }
  // One projection per drawing and lens, so the inspector can say how an object
  // is drawn without repeating the work the canvas already did.
  function viewProjection() {
    const lens = activeLens();
    if (!lastProjection || lastProjection.scope !== scope || lastProjection.lens !== lens)
      lastProjection = Object.assign(PF.projectLens(merged,scope,lens),{scope,lens});
    return lastProjection;
  }
  function wrapText(text,limit) {
    const lines=[];
    for (const word of text.split(/\s+/)) {
      if (lines.length && lines.at(-1).length+word.length+1<=limit) lines[lines.length-1]+=" "+word;
      else lines.push(word);
    }
    return lines;
  }
  const captionOf = box => `${box.identity.type}${box.identity.purpose?" · "+box.identity.purpose:""}`;
  const drawnAs = path => viewProjection().boxes.find(box=>!box.boundary && box.instance?.path === path)?.symbol || null;
  // The border an anchor sits on decides which way its connection leaves.
  const anchorSide = PF.anchorSide;
  async function renderCanvas() {
    const ticket = ++generation;
    const lens = activeLens(), domain = PF.lenses[lens].domain;
    const projection = viewProjection();
    if (selected.kind === "connection") selected.edge = projection.edges.find(e=>e.id === selected.id) || selected.edge;
    renderLens(projection);
    let {boxes,edges,sockets} = projection;
    if (changesOnly) {
      edges=edges.filter(edge=>edgeState(edge));
      const connected=new Set(edges.flatMap(edge=>[sockets.get(edge.a).box,sockets.get(edge.b).box]));
      boxes=boxes.filter(box=>affected.has(box.id) || connected.has(box.id));
    }
    for(const box of boxes) {
      box.identity = box.instance ? PF.identity(box.instance) : null;
      const boundaryNets = box.boundary ? new Set(box.sockets.flatMap(s=>s.nets)) : null;
      // A box on the followed potential is recoloured, never resized or
      // relabelled: a highlight must not move the drawing it is read against.
      box.highlightCount = box.instance ? [...highlightPorts].filter(id=>{
        const port = (highlightSnapshot === "previous" ? old : current)?.ports.get(id);
        return port && PF.within(port.instance,box.instance.path) && (!domain || port.domain === domain) && (!boundaryNets || boundaryNets.has(port.net));
      }).length : 0;
      box.purposeLines = !box.boundary && box.identity?.purpose ? wrapText(box.identity.purpose,38) : [];
      box.headerHeight = 56 + box.purposeLines.length * 14;
      box.internalSegments = !box.symbol?.drawn && box.instance?.kind === "component"
        ? merged.design.segments.filter(segment=>segment.owner===box.id).map(segment=>({segment,
          a:box.sockets.find(s=>s.nets.includes(segment.a)),b:box.sockets.find(s=>s.nets.includes(segment.b))}))
          .filter(link=>link.a && link.b && link.a.id!==link.b.id) : [];
      if (box.internalSegments.length) box.headerHeight += 12;
    }
    // Contacts face the box they connect to, so a wire leaves one side and
    // arrives on the other instead of doubling back around its own box. Which
    // side that is depends on placement, so the graph is laid out twice: once to
    // learn the order of the boxes, once with the contacts turned to face it.
    const partners=new Map();
    for(const edge of edges) for(const [own,other] of [[edge.a,edge.b],[edge.b,edge.a]]) {
      if(!partners.has(own)) partners.set(own,[]);
      partners.get(own).push(sockets.get(other).box);
    }
    const fixedSides = PF.presentationSides(merged,boxes,edges,sockets);
    function build(sides) {
      const graph={id:"view",layoutOptions:{"elk.algorithm":"layered","elk.direction":"RIGHT","elk.spacing.nodeNode":"45","elk.layered.spacing.nodeNodeBetweenLayers":"100","elk.edgeRouting":"ORTHOGONAL","elk.padding":"[top=35,left=35,bottom=35,right=35]"}, children:[],edges:[]};
      for(const box of boxes) {
        // A symbol places its own contacts: the author fixed them, and the
        // drawing must not move a connection away from the shape it belongs to.
        const symbol=box.symbol?.drawn ? box.symbol.def : null;
        if(symbol) {
          box.width=symbol.width; box.height=symbol.height;
          // The caption is a node label so the layouter reserves room for it
          // above the shape instead of letting it land on a neighbour.
          const caption=[short(localName(box.instance.path),32),box.identity.type,...box.purposeLines];
          box.captionLines = caption;
          const north = box.sockets.some(socket=>fixedSides.get(socket.id) === "NORTH");
          const placement = north ? "OUTSIDE V_TOP H_LEFT" : "OUTSIDE V_TOP H_CENTER";
          graph.children.push({id:box.id,width:symbol.width,height:symbol.height,
            layoutOptions:{"elk.portConstraints":"FIXED_POS","elk.nodeLabels.placement":placement,"elk.spacing.labelNode":"12"},
            labels:[{id:"caption",text:caption.join("\n"),width:Math.max(...caption.map(line=>line.length))*7.8,height:caption.length*14+4}],
            ports:box.sockets.map(socket=>{
              const [x,y]=symbol.anchors[box.symbol.anchors.get(socket.id)];
              return {id:socket.id,width:6,height:6,x:x-3,y:y-3,
                layoutOptions:{"elk.port.side":box.symbol.sides?.get(socket.id) || anchorSide(symbol,x,y)}};
            })});
          continue;
        }
        const side=socket=>fixedSides.get(socket.id) || sides?.get(socket.id) || "WEST";
        const counts={WEST:0,EAST:0};
        const placed=[...box.sockets].sort((a,b)=>a.name.localeCompare(b.name,undefined,{numeric:true}))
          .map(socket=>({socket,side:side(socket),row:counts[side(socket)]++}));
        const rows=Math.max(counts.WEST,counts.EAST);
        const labelWidth = side => Math.max(0,...placed.filter(p=>p.side===side).map(p=>Math.min(p.socket.name.length,28)*6));
        const width=box.junction ? 16 : Math.max(200,labelWidth("WEST")+labelWidth("EAST")+(box.internalSegments.length?100:48),
          ...[box.identity?.type || "",...box.purposeLines].map(line=>line.length*6+24));
        const height=box.junction ? 16 : Math.max(92,rows*24+box.headerHeight+8);
        box.width=width; box.height=height;
        graph.children.push({id:box.id,width,height,
          layoutOptions:{"elk.portConstraints":sides || box.sockets.some(s=>fixedSides.has(s.id)) ? "FIXED_POS":"FREE"},
          ports:placed.map(({socket,side,row})=>({id:socket.id,width:6,height:6,
            x:box.junction?5:(side==="EAST" ? width-3 : -3),y:box.junction?5:box.headerHeight+row*24,
            layoutOptions:{"elk.port.side":side}}))});
      }
      // The probe pass only needs the order of the boxes; labels are left out
      // because free port placement with tiny junction nodes trips the layouter.
      for(const edge of edges) {
        const rank = id => ({EAST:1,WEST:-1}[fixedSides.get(id)] || 0);
        const [source,target] = rank(edge.a) < rank(edge.b) ? [edge.b,edge.a] : [edge.a,edge.b];
        graph.edges.push({id:edge.id,sources:[source],targets:[target],
          ...(sides ? {labels:[{text:short(edge.label),width:Math.min(edge.label.length,42)*6,height:14}]} : {})});
      }
      return graph;
    }
    $("layout-status").textContent="Laying out graph…";
    try {
      const probe=await elk.layout(build(null)).catch(()=>null);
      if(ticket !== generation) return;
      const centre=new Map((probe?.children || []).map(child=>[child.id,child.x+child.width/2]));
      const sides=new Map();
      for(const box of boxes) for(const socket of box.sockets) {
        const seen=(partners.get(socket.id) || []).map(id=>centre.get(id)).filter(x=>x !== undefined);
        const towards=seen.length ? seen.reduce((a,b)=>a+b,0)/seen.length : Infinity;
        sides.set(socket.id, towards >= (centre.get(box.id) ?? 0) ? "EAST" : "WEST");
      }
      const layout=await elk.layout(build(sides));
      if(ticket !== generation) return;
      const canvas=$("canvas"); canvas.replaceChildren();
      lastLayout={width:Math.max(layout.width || 400,400),height:Math.max(layout.height || 250,250)}; applyZoom();
      const edgeMap=new Map(edges.map(e=>[e.id,e]));
      const openable=(node,edge)=>{
        if(merged.instances.get(edge.carrier)?.kind === "module") node.addEventListener("dblclick",()=>enter(edge.carrier));
      };
      for(const route of layout.edges || []) {
        const edge=edgeMap.get(route.id), state=edgeState(edge);
        const active=edge.segments.some(id=>highlightSegments.has(id)) || ((!traceResult || !edge.segments.length) && edge.nets.some(id=>highlightNets.has(id)));
        const group=svg("g",{"data-edge-id":edge.id,"data-segments":edge.segments.join(" ")});
        for(const section of route.sections || []) {
          const points=[section.startPoint,...(section.bendPoints || []),section.endPoint];
          const d=points.map((p,i)=>`${i?"L":"M"}${p.x},${p.y}`).join(" ");
          const chosen=selected.kind==="connection"&&selected.id===edge.id;
          group.append(svg("path",{d,class:`edge ${edge.domain} ${edge.bundle?"bundle":""} ${state} ${active?"highlight":""} ${chosen?"selected":""}`}));
          const hit=svg("path",{d,class:"edge-hit","aria-label":`${edge.label} · ${edge.conductors} ${edge.domain==="fluidic"?"lines":"conductors"}`});
          activate(hit,()=>selectConnection(edge)); openable(hit,edge); group.appendChild(hit);
        }
        for(const label of route.labels || []) {
          const text=svg("text",{x:label.x,y:label.y+11,class:"edge-label"},short(edge.label));
          text.addEventListener("click",()=>selectConnection(edge)); openable(text,edge); group.appendChild(text);
        }
        const facts=[edge.carrier?`Carried by ${edge.carrier}`:null, edge.bundle?`Interface ${edge.bundle}`:null,
          `${edge.conductors} ${edge.domain==="fluidic"?"lines":"conductors"}`, state||null].filter(Boolean);
        group.appendChild(svg("title",{},`${edge.label}\n${facts.join(" · ")}`)); canvas.appendChild(group);
      }
      const boxMap=new Map(boxes.map(box=>[box.id,box]));
      for(const placed of layout.children || []) {
        const box=boxMap.get(placed.id), path=box.instance?.path;
        const count=box.highlightCount, symbol=box.symbol?.drawn ? box.symbol.def : null;
        const group=svg("g",{transform:`translate(${placed.x},${placed.y})`,"data-instance":box.id,"data-symbol":symbol?box.symbol.name:""});
        const rect=svg("rect",{width:placed.width,height:placed.height,rx:box.junction?8:0,class:`box ${symbol?(box.symbol.grouped?"symbol-group":"symbol-frame"):box.instance?.assembly?"assembly":""} ${box.boundary?"boundary":""} ${mark("instances",path)} ${count&&!symbol?"highlight":""} ${selected.kind==="instances"&&selected.id===path&&(box.boundary?selected.boundary===box.id:!selected.boundary)?"selected":""}`});
        if(path){ activate(rect,()=>select("instances",path,box.boundary?box.id:false)); rect.setAttribute("aria-label",`${path} · ${box.boundary?`${box.field} connections to parent`:box.identity.type}`); if(box.instance.kind==="module"&&!box.boundary) rect.addEventListener("dblclick",()=>enter(path)); }
        group.appendChild(rect);
        for (const {segment,a,b} of box.internalSegments) {
          const from=placed.ports.find(p=>p.id===a.id),to=placed.ports.find(p=>p.id===b.id);
          const d=`M ${from.x+3} ${from.y+3} L ${to.x+3} ${to.y+3}`;
          const wire=svg("path",{d,class:`edge internal-connection ${a.domain} ${mark("segments",segment.id)} ${highlightSegments.has(segment.id)?"highlight":""}`,"data-segment-id":segment.id});
          const hit=svg("path",{d,class:"edge-hit","aria-label":`${segment.kind} · ${a.name} to ${b.name}`});
          activate(hit,()=>select("segments",segment.id));
          group.append(wire,hit);
        }
        if(symbol){
          const drawArt = (def, target, active, attrs = {}) => {
            const art=svg("g",{...attrs,class:`symbol ${mark("instances",path)} ${active?"highlight":""}`});
            for(const stroke of def.draw)
              art.appendChild(svg("path",{d:stroke.d,class:stroke.fill&&stroke.fill!=="none"?`fill-${stroke.fill}`:""}));
            target.appendChild(art);
          };
          if (box.symbol.grouped) {
            for (const part of box.symbol.parts) {
              const active = part.sockets.length <= 2 && part.sockets.some(socket=>socket.nets.some(net=>highlightNets.has(net)));
              drawArt({draw:part.extensions},group,active);
              drawArt(part.def,group,active,{transform:`translate(${part.x},${part.y})`,
                "data-symbol-part":part.domain,"data-symbol-name":part.symbol?.drawn ? part.symbol.name : ""});
              group.appendChild(svg("text",{x:part.x+part.def.width/2,y:part.y-10,"text-anchor":"middle",class:"node-subtitle"},PF.lenses[part.domain].label));
            }
          } else drawArt(symbol,group,!!count && box.sockets.length <= 2);
          const caption=captionOf(box), label=placed.labels?.find(l=>l.id==="caption");
          const at={x:(label?.x ?? 0)+(label?.width ?? placed.width)/2, y:(label?.y ?? -40)+12};
          box.captionLines.forEach((line,i)=>{
            const text=svg("text",{x:at.x,y:at.y+i*14,"text-anchor":"middle",class:`${i?"node-subtitle":"node-title"} caption`},line);
            text.addEventListener("click",()=>select("instances",path));
            if(box.instance.kind==="module") text.addEventListener("dblclick",()=>enter(path));
            group.appendChild(text);
          });
          group.appendChild(svg("title",{},`${path}\n${caption}\nDrawn as ${box.symbol.name}`));
        } else if(!box.junction){
          const subtitle = box.boundary ? `${localName(path)} · ${box.field}` : box.identity.type;
          group.append(svg("text",{x:12,y:23,class:"node-title"},short(box.boundary?`${box.field} · to parent`:localName(path),28)),
            svg("text",{x:12,y:42,class:"node-subtitle"},short(`${subtitle}${mark("instances",path)?" · "+mark("instances",path):""}`,37)),
            svg("title",{},`${path}\n${subtitle}${box.identity.purpose?"\n"+box.identity.purpose:""}`));
          box.purposeLines.forEach((line,i)=>group.appendChild(svg("text",{x:12,y:61+i*14,class:"node-subtitle"},line)));
        }
        for(const [i,p] of (placed.ports || []).entries()) {
          const socket=sockets.get(p.id), active=socket.nets.some(n=>highlightNets.has(n));
          const dot=svg("circle",{cx:p.x+3,cy:p.y+3,r:socket.bundle?5:4,class:`socket ${socket.domain} ${stateOf("ports",socket.ports)||stateOf("nets",socket.nets)} ${active?"highlight":""}`,"data-port-id":socket.ports[0]||"","aria-label":socket.ports[0]||`${box.id} ${socket.name}`});
          activate(dot,()=>{ if(socket.ports.length) select("ports",socket.ports[0]); else if(socket.nets.length){ nodeHighlight(snapshotFor("nets",socket.nets[0]),socket.nets); selected={kind:"nets",id:socket.nets[0]}; renderDetail(); renderCanvas(); } });
          const detail=socket.bundle?`${socket.bundle} · ${socket.nets.length} ${socket.domain==="fluidic"?"lines":"conductors"}`:"one conductor";
          dot.appendChild(svg("title",{},`${socket.name} · ${detail}\n${socket.nets.map(netLabel).join("\n")}`)); group.appendChild(dot);
          if(symbol) {
            const [x,y]=[p.x+3,p.y+3], side=box.symbol.sides?.get(socket.id) || anchorSide(symbol,x,y);
            const label={WEST:{x:x+8,y:y-5,"text-anchor":"start"},EAST:{x:x-8,y:y-5,"text-anchor":"end"},
              NORTH:{x:x+7,y:y+13,"text-anchor":"start"},SOUTH:{x:x+7,y:y-7,"text-anchor":"start"}}[side];
            group.appendChild(svg("text",{...label,class:"socket-label anchor-label"},short(socket.name,14)));
          } else {
            const east=p.x>placed.width/2;
            if(!box.junction) group.appendChild(svg("text",{x:east?placed.width-12:12,y:p.y+(box.internalSegments.length?-3:7),"text-anchor":east?"end":"start",class:"socket-label"},short(socket.name,28)));
          }
        }
        canvas.appendChild(group);
      }
      $("layout-status").textContent=`${scope} · ${boxes.length} boxes · ${edges.length} connections${highlightPorts.size?` · ${highlightPorts.size} highlighted ports (${highlightSnapshot})`:""}`;
      renderHighlightStatus();
    } catch(error) { if(ticket===generation) $("layout-status").textContent=`Layout failed: ${error.message}`; }
  }
  $("lens").addEventListener("change",()=>{lensByScope.set(scope,$("lens").value);renderDetail();renderCanvas();});
  $("default-lens").addEventListener("click",()=>{lensByScope.delete(scope);renderDetail();renderCanvas();});
  $("show-overview").addEventListener("click",()=>{lensByScope.set(scope,"overview");renderDetail();renderCanvas();});
  $("search").addEventListener("input",renderSearch);
  $("reveal-selection").addEventListener("click",()=>{
    const path = selectionPath() || scope;
    if (changesOnly && !affected.has(path)) { changesOnly = false; $("changes-only").checked = false; renderCanvas(); }
    revealAncestors(path); renderTree(); scrollTreeTo(path);
  });
  $("changes-only").addEventListener("change",()=>{changesOnly=$("changes-only").checked;renderTree();renderCanvas();});
  $("trace-run").addEventListener("click",runTrace);
  function clearHighlight() {
    const followed = selected.kind === "connection";
    if (!highlightNets.size && !highlightPorts.size && !traceResult && !followed) return;
    highlightNets.clear(); highlightPorts.clear(); highlightSegments.clear(); traceResult = null;
    // The connection that was followed is part of the same gesture, so clearing
    // returns the drawing to its unselected state instead of leaving one edge marked.
    if (followed) { selected = {kind:"instances", id:scope}; renderDetail(); }
    $("trace-result").replaceChildren(); renderCanvas();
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
  refreshIndex();renderTree();renderDetail();renderCanvas();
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
          if(traceResult)runTrace(); else {highlightNets.clear();highlightPorts.clear();highlightSegments.clear();renderCanvas();}
        }
        $("live").textContent="Live · checking every second";
      } catch(error){$("live").textContent="Live paused · retrying";} finally {setTimeout(poll,1000);}
    }
    setTimeout(poll,1000);
  }
})();
