/* The schematic sheet: what is connected to what, laid out by ELK.
 *
 * This drawing answers connectivity. Where the hardware physically sits is the
 * loom's subject, and the two never share a coordinate system — they share the
 * instances, ports, and conductors they are both drawings of.
 */
const PFSchematic = (() => {
  const {svg, activate, short, localName, domainLabel, wrapText, roundedPath, cachedLayout} = PFUI;
  // How far a wire's corner is eased, in drawing units: enough to read as a
  // bend in a conductor, small enough that neighbouring runs stay parallel.
  const CORNER = 8;
  const round = value => Math.round(value * 100) / 100;
  // A caption stacks a mono name over sans lines; the sans face stands taller
  // above its baseline, so the lines are spaced for it rather than for mono.
  const CAPTION_LINE = 15;
  const layOut = cachedLayout(new ELK());
  const anchorSide = PF.anchorSide;
  const captionOf = box => `${box.identity.type}${box.identity.purpose?" · "+box.identity.purpose:""}`;

  // What this drawing is not showing, and why. Filtering never removes a fact
  // from the design, so everything hidden is counted rather than forgotten.
  function renderDomainState(ctx, projection) {
    const active = ctx.domains, merged = ctx.merged;
    const messages = [];
    if (projection.hidden.boxes || projection.hidden.edges)
      messages.push(`${projection.hidden.boxes} objects and ${projection.hidden.edges} connections hidden by the domain filter.`);
    const selected = ctx.selected, record = merged[selected.kind]?.get(selected.id);
    const domains = selected.kind === "instances" ? PF.instanceDomains(merged,selected.id) :
      selected.kind === "connection" ? [selected.edge?.domain].filter(Boolean) :
      [record?.domain || merged.nets.get(record?.a)?.domain].filter(Boolean);
    if (domains.length && !domains.some(domain=>active.has(domain)))
      messages.push("Selection is outside the shown domains; its details remain available.");
    // A followed potential survives a domain being switched off. Saying how much
    // of it is out of sight is the difference between a filter and a loss.
    if (active.size < PF.DOMAINS.length) {
      const idx = ctx.highlight.snapshot === "previous" ? ctx.old : ctx.current;
      const hiddenPorts = [...ctx.highlight.ports].filter(id=>{
        const port = idx?.ports.get(id);
        return port && PF.within(port.instance,ctx.scope) && !active.has(port.domain);
      }).length;
      if (hiddenPorts) messages.push(`${hiddenPorts} highlighted ports in this module are in a hidden domain.`);
    }
    // Both domains off is a state the reader chose, not a broken drawing: the
    // connections go, the objects the graph classifies in neither stay.
    if (!active.size) messages.unshift("No connection domains are selected, so no connections are drawn.");
    ctx.notice(messages);
    const label = active.size ? `${[...active].map(domainLabel).join(" and ")} connectivity` : "Connectivity";
    ctx.empty(projection.boxes.length ? "" :
      active.size ? `Nothing in this scope is connected in the ${[...active].map(domainLabel).join(" or ").toLowerCase()} domain. Try another domain or another module.`
        : "No connection domains are selected, and nothing in this scope is drawn without them.");
    PFUI.$("canvas").setAttribute("aria-label",`${label} of ${ctx.scope}`);
  }
  // A conductor is one plain line in its insulation colour, striped where the
  // insulation is. Following, selection and comparison recolour the line as
  // they do any other connection; the colour is back as soon as they end.
  // Beside fluidic lines the domain colour is the distinction that matters, so
  // there a conductor is drawn as any electrical connection is. A net
  // connection has no conductor to draw: it is continuity the design states
  // without an authored wire, so it stays a quiet dashed hairline.
  function paintWire(target, d, classes, colour, coloured, attrs = {}) {
    if(colour.logical) {
      const link=svg('path',{d,class:`${classes} logical-link ${coloured?'':'domain-ink'}`,...attrs});
      link.appendChild(svg('title',{},colour.label));
      target.appendChild(link);
      return;
    }
    if(!coloured) { target.appendChild(svg('path',{d,class:classes,...attrs})); return; }
    const group=svg('g',{'data-wire-colour':colour.label,class:'wire-paint-group'});
    group.appendChild(svg('title',{},colour.label));
    group.appendChild(svg('path',{d,class:`${classes} wire-paint`,style:`--wire:${colour.inks?.[0] || 'var(--wire-unknown)'}`,...attrs}));
    const state=classes.replace(/\bedge\b/,'');
    (colour.inks || []).slice(1).forEach((stroke,i)=>group.appendChild(svg('path',{
      d,class:`wire-paint wire-stripe ${state}`,style:`--wire:${stroke}`,
      'stroke-dasharray':`5 ${colour.colours.length===3?19:10}`,'stroke-dashoffset':-i*8})));
    target.appendChild(group);
  }
  // Continuity inside a component says which of its pins are one node, and a
  // straight line between each pair says that badly twice over: five pins on a
  // jumper bar become a fan of separate wires converging on one, and two pins
  // on the same side of the box are joined along the border, where there is
  // nothing to see. So each node gets a spine inside the box and every pin on
  // it takes a stub out to that spine, which is what a bar inside a terminal
  // is. Nodes never share a spine, because sharing one would say they are one.
  function internalRoutes(box, placed) {
    const at = new Map((placed.ports || []).map(port => [port.id, {x: port.x + 3, y: port.y + 3}]));
    const root = new Map(), find = id => { while (root.get(id) !== id) id = root.get(id); return id; };
    for (const {a, b} of box.internalLinks) {
      for (const id of [a.id, b.id]) if (!root.has(id)) root.set(id, id);
      root.set(find(a.id), find(b.id));
    }
    const nodes = new Map();
    for (const id of root.keys()) {
      if (!nodes.has(find(id))) nodes.set(find(id), []);
      if (at.has(id)) nodes.get(find(id)).push(at.get(id));
    }
    // A node whose pins share one row needs no spine: the stub is already the
    // whole connection, and bending it would only add a corner to a straight line.
    const spread = [...nodes].filter(([, pins]) => pins.some(pin => pin.y !== pins[0].y))
      .sort((a, b) => Math.min(...a[1].map(p => p.y)) - Math.min(...b[1].map(p => p.y)));
    const spine = new Map(spread.map(([node], i) => [node, placed.width * (i + 1) / (spread.length + 1)]));
    return new Map(box.internalLinks.map(({link, a, b}) => {
      const from = at.get(a.id), to = at.get(b.id), x = spine.get(find(a.id));
      return [link.id, x === undefined
        ? `M ${from.x} ${from.y} L ${to.x} ${to.y}`
        // A pin level with its spine still names the spine it meets.
        : from.y === to.y ? `M${from.x},${from.y} L${x},${from.y} L${to.x},${to.y}`
        : roundedPath([from, {x, y:from.y}, {x, y:to.y}, to], CORNER / 2)];
    }));
  }
  // ELK routes orthogonal polylines. Mark their intersections using authored
  // nets, not the transitive potential (two wires joined elsewhere still cross).
  function crossings(routes, edgeMap) {
    const sections = new Map(), segments = [], marks = new Map();
    for (const route of routes) for (const section of route.sections || []) {
      const points = [section.startPoint, ...(section.bendPoints || []), section.endPoint];
      const spans = points.slice(1).map((b, i) => {
        const a = points[i], horizontal = a.y === b.y;
        return {a, b, horizontal, edge:edgeMap.get(route.id), jumps:[],
          length:Math.hypot(b.x-a.x, b.y-a.y)};
      });
      sections.set(section, spans); segments.push(...spans.filter(s=>s.length));
    }
    const inside = (n, a, b) => n >= Math.min(a,b) && n <= Math.max(a,b);
    const room = (s, p) => Math.min(Math.hypot(p.x-s.a.x,p.y-s.a.y), Math.hypot(p.x-s.b.x,p.y-s.b.y));
    for (let i=0; i<segments.length; i++) for (const b of segments.slice(i+1)) {
      const a = segments[i];
      if (a.edge === b.edge || a.horizontal === b.horizontal) continue;
      const h = a.horizontal ? a : b, v = a.horizontal ? b : a;
      const p = {x:v.a.x, y:h.a.y};
      if (!inside(p.x,h.a.x,h.b.x) || !inside(p.y,v.a.y,v.b.y)) continue;
      // A meeting of two corners alone has no through wire to mark.
      if (!room(h,p) && !room(v,p)) continue;
      const connected = a.edge.domain === b.edge.domain && !a.edge.bundle && !b.edge.bundle &&
        a.edge.conductors === 1 && b.edge.conductors === 1 && a.edge.nets.some(n=>b.edge.nets.includes(n));
      const span = room(h,p) >= Math.min(5,room(v,p)) ? h : v;
      const under = span === h ? v : h;
      const key = `${p.x},${p.y}:${connected ? "join" : span.edge.id}`, existing = marks.get(key);
      if (existing) {
        if (!connected) existing.under.add(under.edge);
        continue;
      }
      marks.set(key, {...p, connected, span, edge:span.edge, under:new Set([under.edge])});
    }
    const bridges = [], junctions = [];
    for (const mark of marks.values()) {
      if (mark.connected) { junctions.push(mark); continue; }
      const span = mark.span;
      let radius = Math.min(5, room(span,mark));
      for (const other of marks.values()) if (other !== mark && other.span === span)
        radius = Math.min(radius, Math.hypot(other.x-mark.x,other.y-mark.y)/2);
      if (radius <= 0) continue;
      const direction = span.horizontal ? Math.sign(span.b.x-span.a.x) : Math.sign(span.b.y-span.a.y);
      const start = span.horizontal ? {x:mark.x-direction*radius,y:mark.y} : {x:mark.x,y:mark.y-direction*radius};
      const end = span.horizontal ? {x:mark.x+direction*radius,y:mark.y} : {x:mark.x,y:mark.y+direction*radius};
      const control = span.horizontal ? {x:mark.x,y:mark.y-2*radius} : {x:mark.x+2*radius,y:mark.y};
      const curve = `Q${control.x},${control.y} ${end.x},${end.y}`;
      const jump = {...mark, start, end, curve, d:`M${start.x},${start.y} ${curve}`};
      span.jumps.push(jump); bridges.push(jump);
    }
    // A route turns on a small arc rather than a mitre. The arc gives way to
    // everything that has a claim on the corner: half of either leg, so a jog
    // stays a jog, and any jump that sits close to the bend.
    const clearance = (span, from) => Math.min(...span.jumps.map(jump =>
      Math.min(...[jump.start, jump.end].map(p => Math.hypot(p.x-from.x, p.y-from.y)))), Infinity);
    const paths = new Map();
    for (const [section, spans] of sections) {
      let d = `M${section.startPoint.x},${section.startPoint.y}`;
      for (const span of spans)
        span.jumps.sort((a,b)=>Math.hypot(a.x-span.a.x,a.y-span.a.y)-Math.hypot(b.x-span.a.x,b.y-span.a.y));
      spans.forEach((span, i) => {
        for (const jump of span.jumps) d += ` L${jump.start.x},${jump.start.y} ${jump.curve}`;
        const next = spans[i+1];
        const r = next && next.length && span.length && span.horizontal !== next.horizontal
          ? Math.min(CORNER, span.length/2, next.length/2, clearance(span, span.b), clearance(next, next.a)) : 0;
        if (r < .5) { d += ` L${span.b.x},${span.b.y}`; return; }
        const toward = (p, q, t) => ({x:round(p.x+(q.x-p.x)/Math.hypot(q.x-p.x,q.y-p.y)*t), y:round(p.y+(q.y-p.y)/Math.hypot(q.x-p.x,q.y-p.y)*t)});
        const inAt = toward(span.b, span.a, r), outAt = toward(next.a, next.b, r);
        d += ` L${inAt.x},${inAt.y} Q${span.b.x},${span.b.y} ${outAt.x},${outAt.y}`;
      });
      paths.set(section,d);
    }
    return {paths, bridges, junctions};
  }
  async function render(ctx, ticket) {
    const merged = ctx.merged, active = ctx.domains, electrical = active.has("electrical");
    const coloured = electrical && !active.has("fluidic");
    const projection = ctx.projection();
    if (ctx.selected.kind === "connection") ctx.selected.edge = projection.edges.find(e=>e.id === ctx.selected.id) || ctx.selected.edge;
    renderDomainState(ctx, projection);
    let {boxes,edges,sockets} = projection;
    const {mark, stateOf, edgeState} = ctx;
    if (ctx.changesOnly) {
      edges=edges.filter(edge=>edgeState(edge));
      const connected=new Set(edges.flatMap(edge=>[sockets.get(edge.a).box,sockets.get(edge.b).box]));
      boxes=boxes.filter(box=>ctx.affected.has(box.id) || connected.has(box.id));
    }
    for(const box of boxes) {
      box.identity = box.instance ? PF.identity(box.instance) : null;
      const boundaryNets = box.boundary ? new Set(box.sockets.flatMap(s=>s.nets)) : null;
      // A box on the followed potential is recoloured, never resized or
      // relabelled: a highlight must not move the drawing it is read against.
      box.highlightCount = box.instance ? [...ctx.highlight.ports].filter(id=>{
        const port = (ctx.highlight.snapshot === "previous" ? ctx.old : ctx.current)?.ports.get(id);
        return port && PF.within(port.instance,box.instance.path) && active.has(port.domain) && (!boundaryNets || boundaryNets.has(port.net));
      }).length : 0;
      // Circuit-only purposes belong in the inspector; the drawing already
      // names those nets on its wires (not again in terminal/ferrule captions).
      const circuitPurpose = box.identity?.purpose && box.sockets.some(socket=>socket.nets.some(net=>
        merged.nets.get(net)?.name?.split('.').at(-1) === box.identity.purpose));
      box.purposeLines = !box.boundary && box.identity?.purpose && !circuitPurpose ? wrapText(box.identity.purpose,38) : [];
      box.headerHeight = 56 + box.purposeLines.length * 14;
      // A link names its two ports, so each end finds the contact drawn for
      // that port; a contact drawn only by net is found by the net it carries.
      const socketFor = (port, net) => box.sockets.find(s=>s.ports.includes(port)) || box.sockets.find(s=>s.nets.includes(net));
      box.internalLinks = !box.symbol?.drawn && box.instance?.kind === "component"
        ? merged.design.links.filter(link=>link.component===box.id).map(link=>{
            const [netA, netB] = PF.linkNets(merged, link);
            return {link, a:socketFor(link.a, netA), b:socketFor(link.b, netB)};
          }).filter(link=>link.a && link.b && link.a.id!==link.b.id) : [];
      if (box.internalLinks.length) box.headerHeight += 12;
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
    // A parent net with one destination belongs beside that pin. Reserve its
    // label space on the hardware node, then draw a straight lead after layout.
    // Shared parent nets keep their routed branches and junctions.
    const boundaryIds=new Set(boxes.filter(box=>box.boundary).map(box=>box.id));
    const attached=new Map(), attachedSockets=new Set();
    for (const edge of edges) {
      const a=sockets.get(edge.a), b=sockets.get(edge.b);
      if (boundaryIds.has(a.box)===boundaryIds.has(b.box)) continue;
      const [parent,pin]=boundaryIds.has(a.box)?[a,b]:[b,a], side=fixedSides.get(pin.id);
      if (!['WEST','EAST'].includes(side) || edges.filter(e=>e.a===parent.id || e.b===parent.id).length!==1) continue;
      // The tag already names the parent net; a lead whose label names the same
      // field (`x10.fill_out` beside the tag `cab.fill_out`) only repeats it.
      const field=name=>String(name).split('.').at(-1);
      const label=parent.name===edge.label || field(parent.name)===field(edge.label) ? null : short(edge.label);
      const length=Math.max(44,label?label.length*6+20:0);
      attached.set(edge.id,{edge,parent,pin,side,label,length}); attachedSockets.add(parent.id);
    }
    function build(sides) {
      const graph={id:"view",layoutOptions:{"elk.algorithm":"layered","elk.direction":"RIGHT","elk.spacing.nodeNode":"45","elk.layered.spacing.nodeNodeBetweenLayers":"100","elk.edgeRouting":"ORTHOGONAL","elk.padding":"[top=35,left=35,bottom=35,right=35]"}, children:[],edges:[]};
      for(const box of boxes) {
        if (box.boundary && box.sockets.every(socket=>attachedSockets.has(socket.id))) continue;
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
            labels:[{id:"caption",text:caption.join("\n"),width:Math.max(...caption.map(line=>line.length))*7.8,height:caption.length*CAPTION_LINE+4}],
            ports:box.sockets.map(socket=>{
              const [x,y]=symbol.anchors[box.symbol.anchors.get(socket.id)];
              return {id:socket.id,width:6,height:6,x:x-3,y:y-3,
                layoutOptions:{"elk.port.side":box.symbol.sides?.get(socket.id) || anchorSide(symbol,x,y)}};
            })});
          continue;
        }
        const side=socket=>fixedSides.get(socket.id) || sides?.get(socket.id) || "WEST";
        const counts={WEST:0,EAST:0};
        const placed=box.sockets.filter(socket=>!attachedSockets.has(socket.id)).sort((a,b)=>(a.physicalName || a.name).localeCompare(b.physicalName || b.name,undefined,{numeric:true}))
          .map(socket=>({socket,side:side(socket),row:counts[side(socket)]++}));
        const rows=Math.max(counts.WEST,counts.EAST);
        const labelWidth = side => Math.max(0,...placed.filter(p=>p.side===side).map(p=>Math.min((p.socket.label || p.socket.name).length,28)*6));
        const width=box.boundary ? Math.max(60,...placed.map(p=>p.socket.name.length*6.5+24)) : box.junction ? 16 : Math.max(200,labelWidth("WEST")+labelWidth("EAST")+(box.internalLinks.length?100:48),
          ...[box.identity?.type || "",...box.purposeLines].map(line=>line.length*6+24));
        const height=box.boundary ? Math.max(24,rows*24) : box.junction ? 16 : Math.max(92,rows*24+box.headerHeight+8);
        box.width=width; box.height=height;
        graph.children.push({id:box.id,width,height,
          layoutOptions:{"elk.portConstraints":sides || box.sockets.some(s=>fixedSides.has(s.id)) ? "FIXED_POS":"FREE"},
          ports:placed.map(({socket,side,row})=>({id:socket.id,width:6,height:6,
            x:box.junction?5:(side==="EAST" ? width-3 : -3),y:box.junction?5:(box.boundary?9:box.headerHeight)+row*24,
            layoutOptions:{"elk.port.side":side}}))});
      }
      for (const child of graph.children) for (const side of ['WEST','EAST']) {
        const pins=[...attached.values()].filter(item=>item.pin.box===child.id && item.side===side);
        if (!pins.length) continue;
        const width=Math.max(...pins.map(item=>item.length+item.parent.name.length*6.5+18));
        // ELK ignores empty labels, even with explicit dimensions. This label
        // only reserves space; the individual net tags are painted below.
        (child.labels ||= []).push({id:`parent-space-${side}`,text:pins.map(item=>item.parent.name).join('\n'),width,height:child.height,
          layoutOptions:{'elk.nodeLabels.placement':`OUTSIDE V_CENTER H_${side==='WEST'?'LEFT':'RIGHT'}`}});
      }
      // The probe pass only needs the order of the boxes; labels are left out
      // because free port placement with tiny junction nodes trips the layouter.
      for(const edge of edges) {
        if (attached.has(edge.id)) continue;
        const rank = id => ({EAST:1,WEST:-1}[fixedSides.get(id)] || 0);
        const [source,target] = rank(edge.a) < rank(edge.b) ? [edge.b,edge.a] : [edge.a,edge.b];
        graph.edges.push({id:edge.id,sources:[source],targets:[target],
          ...(sides ? {labels:[{text:short(edge.label),width:Math.min(edge.label.length,42)*6,height:14}]} : {})});
      }
      return graph;
    }
    const slow = setTimeout(()=>{ if(!ctx.stale(ticket)) ctx.status("Laying out graph…"); },200);
    try {
      const probe=await layOut(build(null)).catch(()=>null);
      if(ctx.stale(ticket)) return;
      const centre=new Map((probe?.children || []).map(child=>[child.id,child.x+child.width/2]));
      const sides=new Map();
      for(const box of boxes) for(const socket of box.sockets) {
        const seen=(partners.get(socket.id) || []).map(id=>centre.get(id)).filter(x=>x !== undefined);
        const towards=seen.length ? seen.reduce((a,b)=>a+b,0)/seen.length : Infinity;
        sides.set(socket.id, towards >= (centre.get(box.id) ?? 0) ? "EAST" : "WEST");
      }
      const layout=await layOut(build(sides));
      if(ctx.stale(ticket)) return;
      for (const {edge,parent,pin,side,label,length} of attached.values()) {
        const node=layout.children.find(node=>node.id===pin.box), port=node.ports.find(port=>port.id===pin.id);
        const start={x:node.x+port.x+3,y:node.y+port.y+3};
        const end={x:start.x+(side==='WEST'?-length:length),y:start.y};
        let boundary=layout.children.find(node=>node.id===parent.box);
        if (!boundary) {
          boundary={id:parent.box,x:0,y:0,width:0,height:0,ports:[]}; layout.children.push(boundary);
        }
        boundary.ports.push({id:parent.id,x:end.x-boundary.x-3,y:end.y-boundary.y-3,parentSide:side});
        (layout.edges ||= []).push({id:edge.id,sections:[{startPoint:start,endPoint:end}],
          labels:label?[{x:Math.min(start.x,end.x)+10,y:start.y-18,text:label}]:[]});
      }
      const canvas=PFUI.$("canvas"); canvas.replaceChildren();
      ctx.setLayout({width:Math.max(layout.width || 400,400),height:Math.max(layout.height || 250,250)});
      const edgeMap=new Map(edges.map(e=>[e.id,e]));
      const crossing = crossings(layout.edges || [], edgeMap);
      // A connection is on the focus when it carries one of its conductors or
      // runs on one of its nets, and it is the subject when it was chosen.
      const carrying = edge => edge.links.some(id=>ctx.highlight.links.has(id)) ||
        edge.nets.some(id=>ctx.highlight.nets.has(id));
      const chosen = edge => ctx.selected.kind==="connection" && ctx.selected.id===edge.id;
      const onEdgeFocus = edge => carrying(edge) || chosen(edge);
      const edgeClasses = edge => `edge ${edge.domain} ${edge.bundle?"bundle":""} ${edgeState(edge)} ${
        carrying(edge) ? "highlight" : ""} ${chosen(edge) ? "selected" : ""}`;
      const openable=(node,edge)=>{
        if(merged.instances.get(edge.carrier)?.kind === "module") node.dataset.open=edge.carrier;
      };
      // Clearance belongs only to the wire underneath a bridge. Painting a
      // paper halo over the sheet also erased neighbouring wires, the ends of
      // adjacent jumps, and even the bridge's own continuation at bends.
      const defs=svg("defs"), masks=new Map();
      for (const bridge of crossing.bridges) for (const under of bridge.under) {
        if (!masks.has(under.id)) {
          const id=`crossing-mask-${masks.size}`;
          const mask=svg("mask",{id,maskUnits:"userSpaceOnUse",x:0,y:0,width:layout.width,height:layout.height,style:"mask-type:luminance"});
          mask.appendChild(svg("rect",{width:layout.width,height:layout.height,fill:"white"}));
          masks.set(under.id,mask); defs.appendChild(mask);
        }
        const classes=edgeClasses(bridge.edge);
        const stroke=classes.includes('selected')?4.5:2.4;
        masks.get(under.id).appendChild(svg("path",{d:bridge.d,class:"crossing-cut",style:`stroke-width:${stroke+3}px`}));
      }
      canvas.appendChild(defs);
      // A connection on the focus is drawn after the ones that are not, so it
      // runs over its neighbours instead of under them. Order is the only way
      // to say that on a sheet where every wire is the same kind of object.
      const raised=[];
      for(const route of layout.edges || []) {
        const edge=edgeMap.get(route.id), state=edgeState(edge);
        const onFocus=onEdgeFocus(edge);
        const group=svg("g",{"data-edge-id":edge.id,"data-links":edge.links.join(" "),
          class:onFocus?"on-trace":""});
        const ink=svg("g", masks.has(edge.id)?{mask:`url(#${masks.get(edge.id).id})`}:{});
        group.appendChild(ink);
        for(const section of route.sections || []) {
          const d=crossing.paths.get(section), classes=edgeClasses(edge);
          if(electrical && edge.domain==='electrical') paintWire(ink,d,classes,PF.edgeColour(merged,edge),coloured);
          else ink.append(svg("path",{d,class:classes}));
          const hit=svg("path",{d,class:"edge-hit","aria-label":`${edge.label} · ${edge.conductors} ${edge.conductors>1?"connections":edge.domain==="fluidic"?"lines":"conductors"}`});
          if(coloured) hit.appendChild(svg('title',{},PF.edgeColour(merged,edge).label));
          activate(hit,()=>ctx.selectConnection(edge)); openable(hit,edge); group.appendChild(hit);
        }
        for(const label of route.labels || []) {
          const text=svg("text",{x:label.x,y:label.y+11,class:"edge-label"},short(edge.label));
          text.addEventListener("click",()=>ctx.selectConnection(edge)); openable(text,edge); group.appendChild(text);
        }
        const facts=[edge.carrier?`Carried by ${edge.carrier}`:null, edge.bundle?`Interface ${edge.bundle}`:null,
          `${edge.conductors} ${edge.conductors>1?"connections":edge.domain==="fluidic"?"lines":"conductors"}`, state||null].filter(Boolean);
        group.appendChild(svg("title",{},`${edge.label}\n${facts.join(" · ")}`));
        if(onFocus) raised.push(group); else canvas.appendChild(group);
      }
      for(const group of raised) canvas.appendChild(group);
      // Jumps and junctions belong to the wires they sit on, so they stand
      // back or stand forward with them rather than as one layer of their own.
      const marks = svg("g", {class:"crossing-marks"});
      const raisedMarks = svg("g", {class:"crossing-marks on-trace"});
      const layerFor = edge => onEdgeFocus(edge) ? raisedMarks : marks;
      for (const bridge of crossing.bridges) {
        const group = svg("g", {class:"wire-jump", "data-crossing-edge":bridge.edge.id});
        const hit = svg("path", {d:bridge.d, class:"edge-hit"});
        hit.addEventListener("click",()=>ctx.selectConnection(bridge.edge)); openable(hit,bridge.edge);
        group.appendChild(hit); layerFor(bridge.edge).appendChild(group);
      }
      for (const junction of crossing.junctions) {
        const dot = svg("circle", {cx:junction.x,cy:junction.y,r:4,class:`junction-dot ${edgeClasses(junction.edge)}`});
        dot.appendChild(svg("title", {}, "Connected junction"));
        dot.addEventListener("click",()=>ctx.selectConnection(junction.edge)); layerFor(junction.edge).appendChild(dot);
      }
      canvas.append(marks, raisedMarks);
      const boxMap=new Map(boxes.map(box=>[box.id,box]));
      for(const placed of layout.children || []) {
        const box=boxMap.get(placed.id), path=box.instance?.path;
        const count=box.highlightCount, symbol=box.symbol?.drawn ? box.symbol.def : null;
        const selected=ctx.selected;
        // Hardware is on the focus when one of its own contacts is, or when it
        // is the subject. Everything else on the sheet stands back.
        const onFocus=!!count || (selected.kind==="instances"&&selected.id===path) ||
          box.internalLinks.some(({link})=>ctx.highlight.links.has(link.id)) ||
          box.sockets.some(socket=>socket.nets.some(net=>ctx.highlight.nets.has(net)));
        const group=svg("g",{transform:`translate(${placed.x},${placed.y})`,"data-instance":box.id,
          "data-symbol":symbol?box.symbol.name:"",class:onFocus?"on-trace":""});
        if (box.boundary) {
          for (const p of placed.ports || []) {
            const socket=sockets.get(p.id), x=p.x+3, y=p.y+3, east=p.parentSide?p.parentSide==='WEST':x>placed.width/2, sign=east?-1:1;
            const active=socket.nets.some(net=>ctx.highlight.nets.has(net));
            const tag=svg("g",{class:`parent-net ${socket.domain} ${stateOf("nets",socket.nets)} ${active?"highlight":""}`,
              "data-parent-net":socket.id,"aria-label":`${socket.name} · connection to parent drawing`});
            tag.appendChild(svg("path",{d:`M${x+sign*6},${y-4} L${x},${y} L${x+sign*6},${y+4}`,class:"net-tag-tip"}));
            tag.appendChild(svg("text",{x:x+sign*11,y:y+3.5,"text-anchor":east?"end":"start",class:"net-tag-label"},socket.name));
            tag.appendChild(svg("circle",{cx:x,cy:y,r:0,class:"socket boundary-anchor"}));
            tag.appendChild(svg("title",{},`${socket.name}\nContinues in the parent drawing\n${socket.nets.map(ctx.netLabel).join("\n")}`));
            activate(tag,()=>ctx.selectNet(socket.nets)); group.appendChild(tag);
          }
          canvas.appendChild(group); continue;
        }
        const rect=svg("rect",{width:placed.width,height:placed.height,rx:box.junction?8:symbol?4:5,class:`box ${symbol?(box.symbol.grouped?"symbol-group":"symbol-frame"):box.instance?.assembly?"assembly":""} ${box.boundary?"boundary":""} ${mark("instances",path)} ${count&&!symbol?"highlight":""} ${selected.kind==="instances"&&selected.id===path&&(box.boundary?selected.boundary===box.id:!selected.boundary)?"selected":""}`});
        if(path){ activate(rect,()=>ctx.select("instances",path,box.boundary?box.id:false)); rect.setAttribute("aria-label",`${path} · ${box.boundary?`${box.field} connections to parent`:box.identity.type}`); if(box.instance.kind==="module"&&!box.boundary) rect.dataset.open=path; }
        group.appendChild(rect);
        // Pins of one node share their spine, so a followed or changed link
        // is drawn over the quiet ones rather than under them.
        const routes=internalRoutes(box,placed);
        const attention=({link})=>(mark("links",link.id)?1:0)+(ctx.highlight.links.has(link.id)?2:0);
        for (const {link,a,b} of [...box.internalLinks].sort((x,y)=>attention(x)-attention(y))) {
          const d=routes.get(link.id);
          const wire=svg("path",{d,class:`edge internal-connection ${a.domain} ${mark("links",link.id)} ${ctx.highlight.links.has(link.id)?"highlight":""}`,"data-link-id":link.id});
          const hit=svg("path",{d,class:"edge-hit","aria-label":`${link.kind || link.role} · ${a.name} to ${b.name}`});
          activate(hit,()=>ctx.select("links",link.id));
          if(electrical && a.domain==='electrical') {
            paintWire(group,d,wire.getAttribute('class'),PF.edgeColour(merged,{links:[link.id],nets:PF.linkNets(merged,link),conductors:1}),coloured,{'data-link-id':link.id});
            hit.appendChild(svg('title',{},PF.wireColour(link.attrs?.colour).label));
            group.appendChild(hit);
          } else group.append(wire,hit);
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
              const active = part.sockets.length <= 2 && part.sockets.some(socket=>socket.nets.some(net=>ctx.highlight.nets.has(net)));
              drawArt({draw:part.extensions},group,active);
              drawArt(part.def,group,active,{transform:`translate(${part.x},${part.y})`,
                "data-symbol-part":part.domain,"data-symbol-name":part.symbol?.drawn ? part.symbol.name : ""});
              group.appendChild(svg("text",{x:part.x+part.def.width/2,y:part.y-10,"text-anchor":"middle",class:"node-subtitle"},domainLabel(part.domain)));
            }
          } else drawArt(symbol,group,!!count && box.sockets.length <= 2);
          const caption=captionOf(box), label=placed.labels?.find(l=>l.id==="caption");
          const at={x:(label?.x ?? 0)+(label?.width ?? placed.width)/2, y:(label?.y ?? -40)+12};
          box.captionLines.forEach((line,i)=>{
            const text=svg("text",{x:at.x,y:at.y+i*CAPTION_LINE,"text-anchor":"middle",class:`${i?"node-subtitle":"node-title"} caption`},line);
            text.addEventListener("click",()=>ctx.select("instances",path));
            if(box.instance.kind==="module") text.dataset.open=path;
            group.appendChild(text);
          });
          group.appendChild(svg("title",{},`${path}\n${caption}\nDrawn as ${box.symbol.name}`));
        } else if(!box.junction){
          // The header band sits just inside the frame so the frame stays one
          // unbroken line; it stops short of the first contact row.
          const band=box.purposeLines.length*14+50, w=placed.width, r=4.25, i=.75;
          group.append(svg("path",{class:"node-header",d:`M${i},${band} V${i+r} Q${i},${i} ${i+r},${i} H${w-i-r} Q${w-i},${i} ${w-i},${i+r} V${band} Z`}),
            svg("path",{class:"node-rule",d:`M0,${band} H${w}`}));
          const subtitle = box.boundary ? `${localName(path)} · ${box.field}` : box.identity.type;
          group.append(svg("text",{x:12,y:23,class:"node-title"},short(box.boundary?`${box.field} · to parent`:localName(path),28)),
            svg("text",{x:12,y:42,class:"node-subtitle"},short(`${subtitle}${mark("instances",path)?" · "+mark("instances",path):""}`,37)),
            svg("title",{},`${path}\n${subtitle}${box.identity.purpose?"\n"+box.identity.purpose:""}`));
          box.purposeLines.forEach((line,i)=>group.appendChild(svg("text",{x:12,y:61+i*14,class:"node-subtitle"},line)));
        }
        for(const [i,p] of (placed.ports || []).entries()) {
          const socket=sockets.get(p.id), active=socket.nets.some(n=>ctx.highlight.nets.has(n));
          const dot=svg("circle",{cx:p.x+3,cy:p.y+3,r:socket.bundle?5:4,class:`socket ${socket.domain} ${stateOf("ports",socket.ports)||stateOf("nets",socket.nets)} ${active?"highlight":""}`,"data-port-id":socket.ports[0]||"","aria-label":socket.ports[0]||`${box.id} ${socket.name}`});
          activate(dot,()=>{ if(socket.ports.length) ctx.followPort(socket.ports[0]); else if(socket.nets.length) ctx.selectNet(socket.nets); });
          const detail=socket.bundle?`${socket.bundle} · ${socket.nets.length} connections`:"one conductor";
          dot.appendChild(svg("title",{},`${socket.label || socket.name} · ${detail}\n${socket.nets.map(ctx.netLabel).join("\n")}`)); group.appendChild(dot);
          if(symbol) {
            const [x,y]=[p.x+3,p.y+3], side=box.symbol.sides?.get(socket.id) || anchorSide(symbol,x,y);
            const label={WEST:{x:x+8,y:y-5,"text-anchor":"start"},EAST:{x:x-8,y:y-5,"text-anchor":"end"},
              NORTH:{x:x+7,y:y+13,"text-anchor":"start"},SOUTH:{x:x+7,y:y-7,"text-anchor":"start"}}[side];
            const contactLabel = box.instance.kind === "component" ? socket.physicalName || socket.name : socket.label || socket.name;
            group.appendChild(svg("text",{...label,class:"socket-label anchor-label"},short(contactLabel,28)));
          } else {
            const east=p.x>placed.width/2;
            if(!box.junction) group.appendChild(svg("text",{x:east?placed.width-12:12,y:p.y+(box.internalLinks.length?-3:7),"text-anchor":east?"end":"start",class:"socket-label"},short(socket.label || socket.name,28)));
          }
        }
        canvas.appendChild(group);
      }
      clearTimeout(slow); ctx.status("");
      ctx.finish(ticket, {view:"connectivity"});
    } catch(error) { clearTimeout(slow); if(!ctx.stale(ticket)) ctx.status(`Layout failed: ${error.message}`); }
  }
  return {render, paintWire, crossings};
})();
if (typeof module !== "undefined") module.exports = PFSchematic;
