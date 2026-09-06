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
  let highlightNets = new Set(), highlightPorts = new Set(), highlightSegments = new Set();
  let traceResult = null, highlightSnapshot = "current", changesOnly = false, generation = 0, zoom = 1, lastLayout;
  const elk = new ELK();
  const short = (value, n = 42) => value.length > n ? value.slice(0, n - 1) + "…" : value;
  const mark = (kind, id) => changes[kind].get(id) || "";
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
    return button(label, () => select(kind, id));
  }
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
    if (!merged.instances.has(scope)) scope = design.root;
    if (!merged[selected.kind]?.has(selected.id)) selected = {kind:"instances", id:scope};
    for (const path of expanded) if (!merged.instances.has(path)) expanded.delete(path);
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
  function select(kind,id) {
    selected = {kind,id}; const idx = snapshotFor(kind,id);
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
    for (const id of ids) { const item=el("li"); item.append(link(kind,id),badge(kind,id)); list.appendChild(item); }
    container.appendChild(list);
  }
  function renderDetail() {
    const {kind,id} = selected, record = merged[kind].get(id), panel = $("detail");
    $("detail-title").textContent = id; panel.replaceChildren();
    panel.appendChild(badge(kind,id));
    if (!record) return;
    if (kind === "instances") {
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
    panel.appendChild(el("h3","Record")); panel.appendChild(el("pre",JSON.stringify(record,null,2)));
    if (mark(kind,id) === "changed") {
      const details = el("details"), summary = el("summary","Previous value"); details.append(summary,el("pre",JSON.stringify(old[kind].get(id),null,2))); panel.appendChild(details);
    }
  }
  function setEndpoint(which,id) {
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
  async function renderCanvas() {
    const ticket = ++generation;
    const projection = PF.project(merged,scope);
    let {boxes,edges,sockets} = projection;
    if (changesOnly) {
      edges=edges.filter(edge=>edgeState(edge));
      const connected=new Set(edges.flatMap(edge=>[sockets.get(edge.a).box,sockets.get(edge.b).box]));
      boxes=boxes.filter(box=>affected.has(box.id) || connected.has(box.id));
    }
    const graph={id:"view",layoutOptions:{"elk.algorithm":"layered","elk.direction":"RIGHT","elk.spacing.nodeNode":"45","elk.layered.spacing.nodeNodeBetweenLayers":"100","elk.edgeRouting":"ORTHOGONAL","elk.padding":"[top=35,left=35,bottom=35,right=35]"}, children:[],edges:[]};
    for(const box of boxes) {
      const width=box.junction ? 16 : 254, height=box.junction ? 16 : Math.max(92,Math.ceil(box.sockets.length/2)*24+62);
      box.width=width; box.height=height;
      graph.children.push({id:box.id,width,height,layoutOptions:{"elk.portConstraints":"FIXED_POS"},ports:box.sockets.map((s,i)=>({id:s.id,width:6,height:6,x:box.junction?5:(i%2 ? width-3 : -3),y:box.junction?5:52+Math.floor(i/2)*24,layoutOptions:{"elk.port.side":i%2?"EAST":"WEST"}}))});
    }
    for(const edge of edges) graph.edges.push({id:edge.id,sources:[edge.a],targets:[edge.b],labels:[{text:short(edge.label),width:Math.min(edge.label.length,42)*6,height:14}]});
    $("layout-status").textContent="Laying out graph…";
    try {
      const layout=await elk.layout(graph);
      if(ticket !== generation) return;
      const canvas=$("canvas"); canvas.replaceChildren();
      lastLayout={width:Math.max(layout.width || 400,400),height:Math.max(layout.height || 250,250)}; applyZoom();
      const edgeMap=new Map(edges.map(e=>[e.id,e]));
      for(const route of layout.edges || []) {
        const edge=edgeMap.get(route.id), state=edgeState(edge);
        const active=edge.segments.some(id=>highlightSegments.has(id)) || ((!traceResult || !edge.segments.length) && edge.nets.some(id=>highlightNets.has(id)));
        const group=svg("g",{"data-edge-id":edge.id,"data-segments":edge.segments.join(" ")});
        for(const section of route.sections || []) {
          const points=[section.startPoint,...(section.bendPoints || []),section.endPoint];
          const d=points.map((p,i)=>`${i?"L":"M"}${p.x},${p.y}`).join(" ");
          group.append(svg("path",{d,class:`edge ${edge.domain} ${edge.bundle?"bundle":""} ${state} ${active?"highlight":""}`}));
          const hit=svg("path",{d,class:"edge-hit","aria-label":edge.label});
          activate(hit,()=>select(edge.segments.length?"segments":"nets",edge.segments[0] || edge.nets[0])); group.appendChild(hit);
        }
        for(const label of route.labels || []) {
          const text=svg("text",{x:label.x,y:label.y+11,class:"edge-label"},short(edge.label));
          text.addEventListener("click",()=>select(edge.segments.length?"segments":"nets",edge.segments[0] || edge.nets[0])); group.appendChild(text);
        }
        group.appendChild(svg("title",{},`${edge.label}\n${edge.segments.length} segments · ${edge.nets.length} nets${state?" · "+state:""}`)); canvas.appendChild(group);
      }
      const boxMap=new Map(boxes.map(box=>[box.id,box]));
      for(const placed of layout.children || []) {
        const box=boxMap.get(placed.id), path=box.instance?.path;
        const count=path ? [...highlightPorts].filter(id=>{
          const port=(highlightSnapshot==="previous"?old:current)?.ports.get(id); return port && PF.within(port.instance,path);
        }).length : 0;
        const group=svg("g",{transform:`translate(${placed.x},${placed.y})`,"data-instance":box.id});
        const rect=svg("rect",{width:placed.width,height:placed.height,rx:box.junction?8:0,class:`box ${box.instance?.assembly?"assembly":""} ${box.boundary?"boundary":""} ${mark("instances",path)} ${count?"highlight":""} ${selected.kind==="instances"&&selected.id===path?"selected":""}`});
        if(path){ activate(rect,()=>select("instances",path)); rect.setAttribute("aria-label",path); if(box.instance.kind==="module"&&!box.boundary) rect.addEventListener("dblclick",()=>enter(path)); }
        group.appendChild(rect);
        if(!box.junction){
          group.append(svg("text",{x:12,y:23,class:"node-title"},short(box.boundary?"Boundary · "+path.split("/").at(-1):path.split("/").at(-1),30)),
            svg("text",{x:12,y:40,class:"node-subtitle"},`${box.instance.assembly?.kind || box.instance.kind}${mark("instances",path)?" · "+mark("instances",path):""}`));
          if(count){group.append(svg("rect",{x:placed.width-57,y:8,width:47,height:22,rx:0,class:"badge-bg"}),svg("text",{x:placed.width-33,y:23,"text-anchor":"middle",class:"badge"},String(count)));}
        }
        for(const [i,p] of (placed.ports || []).entries()) {
          const socket=sockets.get(p.id), active=socket.nets.some(n=>highlightNets.has(n));
          const dot=svg("circle",{cx:p.x+3,cy:p.y+3,r:socket.bundle?5:4,class:`socket ${socket.domain} ${stateOf("ports",socket.ports)||stateOf("nets",socket.nets)} ${active?"highlight":""}`,"data-port-id":socket.ports[0]||"","aria-label":socket.ports[0]||`${box.id} ${socket.name}`});
          activate(dot,()=>{ if(socket.ports.length) select("ports",socket.ports[0]); else if(socket.nets.length){ nodeHighlight(snapshotFor("nets",socket.nets[0]),socket.nets); selected={kind:"nets",id:socket.nets[0]}; renderDetail(); renderCanvas(); } });
          dot.appendChild(svg("title",{},`${socket.name}${socket.bundle?" · "+socket.bundle:""}\n${socket.nets.join("\n")}`)); group.appendChild(dot);
          if(!box.junction) group.appendChild(svg("text",{x:i%2?placed.width-12:12,y:p.y+7,"text-anchor":i%2?"end":"start",class:"socket-label"},short(socket.name,19)));
        }
        canvas.appendChild(group);
      }
      $("layout-status").textContent=`${scope} · ${boxes.length} boxes · ${edges.length} connections${highlightPorts.size?` · ${highlightPorts.size} highlighted ports (${highlightSnapshot})`:""}`;
    } catch(error) { if(ticket===generation) $("layout-status").textContent=`Layout failed: ${error.message}`; }
  }
  $("search").addEventListener("input",renderSearch);
  $("reveal-selection").addEventListener("click",()=>{
    const path = selectionPath() || scope;
    if (changesOnly && !affected.has(path)) { changesOnly = false; $("changes-only").checked = false; renderCanvas(); }
    revealAncestors(path); renderTree(); scrollTreeTo(path);
  });
  $("changes-only").addEventListener("change",()=>{changesOnly=$("changes-only").checked;renderTree();renderCanvas();});
  $("trace-run").addEventListener("click",runTrace);
  $("clear").addEventListener("click",()=>{highlightNets.clear();highlightPorts.clear();highlightSegments.clear();traceResult=null;$("trace-result").replaceChildren();renderCanvas();});
  $("zoom-in").addEventListener("click",()=>{zoom=Math.min(3,zoom*1.25);applyZoom();});
  $("zoom-out").addEventListener("click",()=>{zoom=Math.max(.1,zoom/1.25);applyZoom();});
  $("fit").addEventListener("click",()=>{if(lastLayout){zoom=Math.min(1,($("components").clientWidth-20)/lastLayout.width);applyZoom();}});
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
