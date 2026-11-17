/* The schematic sheet: what is connected to what, laid out by ELK.
 *
 * This drawing answers what is connected to what. Where the hardware physically
 * sits is the layout's subject, and the two never share a coordinate system — they share the
 * instances, ports, and conductors they are both drawings of.
 */
const PFSchematic = (() => {
  const {svg, activate, short, localName, domainLabel, wrapText, roundedPath, cachedLayout, CHANGES, said, ticks} = PFUI;
  // How far a wire's corner is eased, in drawing units: enough to read as a
  // bend in a conductor, small enough that neighbouring runs stay parallel.
  // A line bends on a wide easing, so it reads as a line against the square
  // cards it joins and never as the edge of one.
  const CORNER = 14;
  const round = value => Math.round(value * 100) / 100;
  // A caption stacks a mono name over sans lines; the sans face stands taller
  // above its baseline, so the lines are spaced for it rather than for mono.
  const CAPTION_LINE = 15;
  const layOut = cachedLayout(new ELK());
  const anchorSide = PF.anchorSide;
  const captionOf = box => `${box.identity.type}${box.identity.purpose?" · "+box.identity.purpose:""}`;

  function renderDomainState(ctx) {
    const label = ctx.domains.size === 1 ? `${domainLabel([...ctx.domains][0])} schematic` : "Schematic";
    PFUI.$("canvas").setAttribute("aria-label",`${label} of ${ctx.scope}`);
  }
  // A conductor is one plain line in its insulation colour, striped where the
  // insulation is; one that states no colour is neutral grey and says so in
  // its hover text. Several conductors in one run are neutral ink. A connection
  // with no conductor behind it is continuity the design states without a
  // wire: a quiet dotted line. Following, selection and comparison recolour
  // the line as they do any other connection.
  function paintWire(target, d, classes, colour, attrs = {}) {
    if(colour.logical) {
      target.appendChild(svg('path',{d,class:`${classes} logical-link`,...attrs}));
      return;
    }
    const unstated = colour.label === 'Colour unspecified';
    if(!colour.colours.length && !unstated) { target.appendChild(svg('path',{d,class:classes,...attrs})); return; }
    const group=svg('g',{'data-wire-colour':colour.label,class:'wire-paint-group',...(unstated?{'data-colour':'unstated'}:{})});
    group.appendChild(svg('path',{d,class:`${classes} wire-paint`,style:`--wire:${colour.inks?.[0] || 'var(--wire-unknown)'}`,...attrs}));
    const state=classes.replace(/edge/,'');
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
  //
  // A pin's label sits on its row like a cell in a table, so the stub leaves
  // from the inner end of the label rather than from the frame, and the
  // spines stand in the room between the two columns of labels.
  function internalRoutes(box, placed, inset) {
    const at = new Map((placed.ports || []).map(port => {
      const x = port.x + 3, east = x > placed.width / 2;
      return [port.id, {x: east ? x - inset(port.id) : x + inset(port.id), y: port.y + 3, east}];
    }));
    const column = east => Math.max(0, ...[...at.values()].filter(p => p.east === east).map(p => east ? placed.width - p.x : p.x));
    const [left, right] = [column(false), placed.width - column(true)];
    const root = new Map(), find = id => { while (root.get(id) !== id) id = root.get(id); return id; };
    for (const {a, b} of box.joins) {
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
    const spine = new Map(spread.map(([node], i) => [node, left + (right - left) * (i + 1) / (spread.length + 1)]));
    return new Map(box.joins.map(({id, a, b}) => {
      const from = at.get(a.id), to = at.get(b.id), x = spine.get(find(a.id));
      return [id, x === undefined
        ? `M ${from.x} ${from.y} L ${to.x} ${to.y}`
        // A pin level with its spine still names the spine it meets.
        : from.y === to.y ? `M${from.x},${from.y} L${x},${from.y} L${to.x},${to.y}`
        : roundedPath([from, {x, y:from.y}, {x, y:to.y}, to], CORNER / 2)];
    }));
  }
  // ELK routes orthogonal polylines. Where two of them meet on one authored net
  // (not the transitive potential: two wires joined elsewhere still only
  // cross) the meeting is a join, and a dot says so. Every other crossing is
  // left as two plain lines: the dot is the only mark, so its absence is
  // already the statement that nothing connects there.
  function crossings(routes, edgeMap) {
    const sections = new Map(), segments = [], junctions = new Map();
    for (const route of routes) for (const section of route.sections || []) {
      const points = [section.startPoint, ...(section.bendPoints || []), section.endPoint];
      const spans = points.slice(1).map((b, i) => {
        const a = points[i];
        return {a, b, horizontal:a.y === b.y, edge:edgeMap.get(route.id), length:Math.hypot(b.x-a.x, b.y-a.y)};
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
      // A meeting of two corners alone has no through wire to join.
      if (!room(h,p) && !room(v,p)) continue;
      const connected = a.edge.domain === b.edge.domain && a.edge.nets.some(n=>b.edge.nets.includes(n));
      if (!connected) continue;
      const key = `${p.x},${p.y}`;
      if (!junctions.has(key)) junctions.set(key, {...p, edge:room(h,p) >= room(v,p) ? h.edge : v.edge});
    }
    // A route turns on a small arc rather than a mitre, never more than half
    // of either leg, so a jog stays a jog.
    const paths = new Map();
    for (const [section, spans] of sections) {
      let d = `M${section.startPoint.x},${section.startPoint.y}`;
      spans.forEach((span, i) => {
        const next = spans[i+1];
        const r = next && next.length && span.length && span.horizontal !== next.horizontal
          ? Math.min(CORNER, span.length/2, next.length/2) : 0;
        if (r < .5) { d += ` L${span.b.x},${span.b.y}`; return; }
        const toward = (p, q, t) => ({x:round(p.x+(q.x-p.x)/Math.hypot(q.x-p.x,q.y-p.y)*t), y:round(p.y+(q.y-p.y)/Math.hypot(q.x-p.x,q.y-p.y)*t)});
        const inAt = toward(span.b, span.a, r), outAt = toward(next.a, next.b, r);
        d += ` L${inAt.x},${inAt.y} Q${span.b.x},${span.b.y} ${outAt.x},${outAt.y}`;
      });
      paths.set(section,d);
    }
    return {paths, junctions:[...junctions.values()]};
  }
  async function render(ctx, ticket) {
    // Laid out from both domains, drawn in one: the parts keep their places
    // whichever domain is shown.
    const merged = ctx.merged, domain = ctx.domain, active = new Set([domain]), electrical = domain === "electrical";
    const shows = socket => socket.domain === domain;
    const drawnBox = box => box.sockets.length ? box.sockets.some(shows) :
      !box.boundary && (!box.instance || !PF.instanceDomains(merged, box.instance.path).length ||
        PF.instanceDomains(merged, box.instance.path).includes(domain));
    const projection = ctx.projection();
    if (ctx.selected.kind === "connection") ctx.selected.edge = projection.edges.find(e=>e.id === ctx.selected.id) || ctx.selected.edge;
    renderDomainState(ctx);
    let {boxes,edges,sockets} = projection;
    const {mark, stateOf, edgeState} = ctx;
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
      // The head holds the designator, the type and the purpose lines, and
      // ends where the first contact row begins.
      box.headerHeight = 64 + box.purposeLines.length * 14;
      // A part's own net joins its pins, so each pin finds the contact drawn
      // for it; a contact drawn only by net is found by the net it carries.
      // One net of several pins is drawn from its first pin to each of the
      // others: one junction, however many pins it has.
      const socketFor = port => box.sockets.find(s=>s.ports.includes(port)) ||
        box.sockets.find(s=>s.nets.includes(merged.ports.get(port)?.net));
      box.joins = !box.symbol?.drawn && box.instance?.kind === "component"
        ? [...merged.joins.keys()].filter(id=>merged.nets.get(id).owner===box.id).flatMap(id=>{
            const [first, ...others] = merged.nets.get(id).ports || [];
            return others.map((port, i)=>({id: others.length === 1 ? id : `${id}#${i + 1}`, net: id,
              a: socketFor(first), b: socketFor(port)}));
          }).filter(join=>join.a && join.b && join.a.id!==join.b.id) : [];
      if (box.joins.length) box.headerHeight += 12;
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
      // A core that is itself the lead keeps its label: the tag names the
      // net, and only the label says which cable it runs in.
      const field=name=>String(name).split('.').at(-1);
      const label=!edge.carrier && (parent.name===edge.label || field(parent.name)===field(edge.label)) ? null : short(edge.label);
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
        const width=box.boundary ? Math.max(60,...placed.map(p=>p.socket.name.length*6.5+24)) : box.junction ? 16 : Math.max(200,labelWidth("WEST")+labelWidth("EAST")+(box.joins.length?36+Math.max(64,box.joins.length*12):48),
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
      const routes = (layout.edges || []).filter(route => edgeMap.get(route.id)?.domain === domain);
      const crossing = crossings(routes, edgeMap);
      // A connection is on the focus when it carries one of its conductors or
      // runs on one of its nets, and it is the subject when it was chosen.
      const carrying = edge => edge.conductors.some(id=>ctx.highlight.conductors.has(id)) ||
        edge.nets.some(id=>ctx.highlight.nets.has(id));
      // The wire or core a pin of a box is the end of: a cable drawn as a
      // place shows each core's ends as its rows.
      const endOf = socket => {
        const ports = socket?.physicalPorts || [];
        const owner = ports.length === 1 ? merged.ports.get(ports[0])?.instance : null;
        return owner && merged.conductors.has(owner) ? owner : null;
      };
      // A line that is a wire or a core is that wire or core; a line through
      // a part drawn as a connection is that part; a line running into a
      // core's end on a cable's box is that core.
      const thing = edge => edge.conductors.length === 1 ? edge.conductors[0] : edge.carrier ||
        endOf(sockets.get(edge.a)) || endOf(sockets.get(edge.b)) || null;
      const chosen = edge => ctx.selected.kind==="instances" && (edge.conductors.includes(ctx.selected.id) ||
        edge.carrier===ctx.selected.id || thing(edge)===ctx.selected.id);
      // A line that is no conductor of its own (continuity into a module's
      // boundary) still stands for its potential: a click highlights it, and
      // selects nothing.
      const onePotential = edge => edge.nets.length > 0 &&
        new Set(edge.nets.map(net => merged.netNode.get(net)?.id ?? net)).size === 1;
      // A double click on a line carried by a module (a cable, a harness)
      // enters that module.
      const opens = edge => merged.instances.get(edge.carrier)?.kind === "module" ? edge.carrier : null;
      const onEdgeFocus = edge => carrying(edge) || chosen(edge);
      const edgeClasses = edge => `edge ${edge.domain} ${edgeState(edge)} ${
        carrying(edge) ? "highlight" : ""} ${chosen(edge) ? "selected" : ""}`;
      // A connection on the focus is drawn after the ones that are not, so it
      // runs over its neighbours instead of under them. Order is the only way
      // to say that on a sheet where every wire is the same kind of object.
      const raised=[];
      for(const route of routes) {
        const edge=edgeMap.get(route.id), state=edgeState(edge);
        const onFocus=onEdgeFocus(edge);
        const group=svg("g",{"data-edge-id":edge.id,"data-conductors":edge.conductors.join(" "),"data-nets":edge.nets.join(" "),
          class:onFocus?"on-trace":""});
        const ink=svg("g");
        group.appendChild(ink);
        for(const section of route.sections || []) {
          const d=crossing.paths.get(section), classes=edgeClasses(edge);
          if(edge.domain==='electrical') paintWire(ink,d,classes,PF.edgeColour(merged,edge));
          else ink.append(svg("path",{d,class:classes}));
          const hit=svg("path",{d,class:"edge-hit","aria-label":edge.label});
          if(thing(edge)) activate(hit,()=>ctx.pick("instances",thing(edge)));
          else if(onePotential(edge)) activate(hit,()=>ctx.followNet(edge.nets[0]));
          if(opens(edge)) hit.dataset.open=opens(edge);
          group.appendChild(hit);
        }
        for(const label of route.labels || []) {
          const text=svg("text",{x:label.x,y:label.y+11,class:"edge-label"},short(edge.label));
          if(thing(edge)) text.addEventListener("click",()=>ctx.pick("instances",thing(edge)));
          else if(onePotential(edge)) text.addEventListener("click",()=>ctx.followNet(edge.nets[0]));
          if(opens(edge)) text.dataset.open=opens(edge);
          group.appendChild(text);
        }
        // What the line's look says, in words: no conductor behind it, a
        // colour nobody stated, what a comparison found.
        const look=edge.domain==='electrical' ? PF.edgeColour(merged,edge) : {};
        group.appendChild(svg("title",{},said(edge.label, edge.carrier?`Carried by ${edge.carrier}`:null,
          look.logical?"No conductor authored":look.label==='Colour unspecified'?"Colour not stated":null, CHANGES[state])));
        if(onFocus) raised.push(group); else canvas.appendChild(group);
      }
      for(const group of raised) canvas.appendChild(group);
      // Junctions belong to the wires they sit on, so they stand back or
      // stand forward with them rather than as one layer of their own.
      const marks = svg("g", {class:"crossing-marks"});
      const raisedMarks = svg("g", {class:"crossing-marks on-trace"});
      const layerFor = edge => onEdgeFocus(edge) ? raisedMarks : marks;
      for (const junction of crossing.junctions) {
        const colour = junction.edge.domain==="electrical" ? PF.edgeColour(merged,junction.edge) : null;
        const dot = svg("circle", {cx:junction.x,cy:junction.y,r:4,class:`junction-dot ${edgeClasses(junction.edge)}`,
          ...(colour?.inks && !edgeState(junction.edge) ? {style:`fill:${colour.inks[0]}`} : {})});
        dot.appendChild(svg("title", {}, "Connected junction"));
        if(thing(junction.edge)) dot.addEventListener("click",()=>ctx.pick("instances",thing(junction.edge)));
        layerFor(junction.edge).appendChild(dot);
      }
      canvas.append(marks, raisedMarks);
      const boxMap=new Map(boxes.map(box=>[box.id,box]));
      for(const placed of layout.children || []) {
        const box=boxMap.get(placed.id), path=box.instance?.path;
        if (!drawnBox(box)) continue;
        const count=box.highlightCount, symbol=box.symbol?.drawn ? box.symbol.def : null;
        const selected=ctx.selected;
        // Hardware is on the focus when one of its own contacts is, or when it
        // is the subject. Everything else on the sheet stands back.
        const onFocus=!!count || (selected.kind==="instances"&&selected.id===path) ||
          box.joins.some(join=>ctx.highlight.nets.has(join.net)) ||
          box.sockets.some(socket=>socket.nets.some(net=>ctx.highlight.nets.has(net)));
        // A module's box, all of it, is entered by a double click.
        const group=svg("g",{transform:`translate(${placed.x},${placed.y})`,"data-instance":box.id,
          "data-symbol":symbol?box.symbol.name:"",class:onFocus?"on-trace":"",
          ...(box.instance?.kind==="module"&&!box.boundary?{"data-open":path}:{})});
        if (box.boundary) {
          for (const p of placed.ports || []) {
            if (!shows(sockets.get(p.id))) continue;
            const socket=sockets.get(p.id), x=p.x+3, y=p.y+3, east=p.parentSide?p.parentSide==='WEST':x>placed.width/2, sign=east?-1:1;
            const active=socket.nets.some(net=>ctx.highlight.nets.has(net));
            const tag=svg("g",{class:`parent-net ${socket.domain} ${stateOf("nets",socket.nets)} ${active?"highlight":""}`,
              "data-parent-net":socket.id,"aria-label":`${socket.name} · connection to parent drawing`});
            tag.appendChild(svg("path",{d:`M${x+sign*6},${y-4} L${x},${y} L${x+sign*6},${y+4}`,class:"net-tag-tip"}));
            tag.appendChild(svg("text",{x:x+sign*11,y:y+3.5,"text-anchor":east?"end":"start",class:"net-tag-label"},socket.name));
            tag.appendChild(svg("circle",{cx:x,cy:y,r:0,class:"socket boundary-anchor"}));
            tag.appendChild(svg("title",{},`${socket.name}\nContinues in the parent drawing\n${socket.nets.map(ctx.netLabel).join("\n")}`));
            group.appendChild(tag);
          }
          canvas.appendChild(group); continue;
        }
        // A part drawn in both domains is framed around the half shown: its
        // own height, unless a lead of it leaves through the bottom edge.
        const shownParts=box.symbol?.grouped ? box.symbol.parts.filter(part=>part.domain===domain) : [];
        const frameHeight=shownParts.length && !box.sockets.some(socket=>shows(socket) && box.symbol.sides?.get(socket.id)==="SOUTH")
          ? Math.max(...shownParts.map(part=>part.y+part.def.height))+24 : placed.height;
        const rect=box.junction ? null : svg("rect",{width:placed.width,height:frameHeight,rx:0,class:`box ${symbol?(box.symbol.grouped?"symbol-group":"symbol-frame"):box.instance?.aspects?.assembly?"assembly":""} ${box.boundary?"boundary":""} ${mark("instances",path)} ${count&&!symbol?"highlight":""} ${selected.kind==="instances"&&selected.id===path&&(box.boundary?selected.boundary===box.id:!selected.boundary)?"selected":""}`});
        if(rect && path){ activate(rect,()=>ctx.pick("instances",path)); rect.setAttribute("aria-label",`${path} · ${box.boundary?`${box.field} connections to parent`:box.identity.type}`); }
        if(rect) group.appendChild(rect);
        // Pins of one node share their spine, so a followed or changed link
        // is drawn over the quiet ones rather than under them.
        // How far into the box a pin's label reaches, which is where its
        // internal connection begins.
        const labelOf=socket=>short(socket.label || socket.name,28);
        const routes=internalRoutes(box,placed,id=>18+labelOf(sockets.get(id)).length*6);
        const attention=({net})=>(mark("nets",net)?1:0)+(ctx.highlight.nets.has(net)?2:0);
        // A conductor drawn on its own is coloured as its insulation; a
        // junction inside any other part is drawn in the part's ink.
        const colour = box.joins.length && merged.conductors.has(path)
          ? PF.edgeColour(merged,{conductors:[path],nets:[]}) : null;
        for (const {id,net,a,b} of [...box.joins].filter(join=>shows(join.a)).sort((x,y)=>attention(x)-attention(y))) {
          const d=routes.get(id);
          const wire=svg("path",{d,class:`edge internal-connection ${a.domain} ${mark("nets",net)} ${ctx.highlight.nets.has(net)?"highlight":""}`,"data-net-id":net,"data-join":id});
          const hit=svg("path",{d,class:"edge-hit","aria-label":`${box.identity.type} · ${a.name} to ${b.name}`});
          activate(hit,()=>ctx.pick("instances",path));
          if(colour && a.domain==='electrical') {
            paintWire(group,d,wire.getAttribute('class'),colour,{'data-net-id':net,'data-join':id});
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
            for (const part of box.symbol.parts.filter(part=>part.domain===domain)) {
              const active = part.sockets.length <= 2 && part.sockets.some(socket=>socket.nets.some(net=>ctx.highlight.nets.has(net)));
              drawArt({draw:part.extensions},group,active);
              drawArt(part.def,group,active,{transform:`translate(${part.x},${part.y})`,
                "data-symbol-part":part.domain,"data-symbol-name":part.symbol?.drawn ? part.symbol.name : ""});
            }
          } else drawArt(symbol,group,!!count && box.sockets.length <= 2);
          const caption=captionOf(box), label=placed.labels?.find(l=>l.id==="caption");
          const at={x:(label?.x ?? 0)+(label?.width ?? placed.width)/2, y:(label?.y ?? -40)+12};
          box.captionLines.forEach((line,i)=>{
            const text=svg("text",{x:at.x,y:at.y+i*CAPTION_LINE,"text-anchor":"middle",class:`${i?"node-subtitle":"node-title"} caption`},line);
            text.addEventListener("click",()=>ctx.pick("instances",path));
            group.appendChild(text);
          });
          group.appendChild(svg("title",{},said(path, caption, `Drawn as ${box.symbol.name}`, CHANGES[mark("instances",path)])));
        } else if(!box.junction){
          // The head sits just inside the frame so the frame stays one
          // unbroken line, and ends where the first contact row begins; a
          // rule divides what the part is from the contacts it offers. A card
          // carries registration marks on its corners, as a panel floating
          // above tesco's panes does.
          const band=box.purposeLines.length*14+55, w=placed.width, i=.75;
          group.append(svg("path",{class:"node-header",d:`M${i},${band} V${i} H${w-i} V${band} Z`}),
            svg("path",{class:"node-rule",d:`M0,${band} H${w}`}));
          if(!box.boundary) group.appendChild(svg("path",{class:"card-ticks",d:ticks(w,frameHeight)}));
          const subtitle = box.boundary ? `${localName(path)} · ${box.field}` : box.identity.type;
          group.append(svg("text",{x:12,y:24,class:"node-title"},short(box.boundary?`${box.field} · to parent`:localName(path),28)),
            svg("text",{x:12,y:43,class:"node-subtitle"},short(`${subtitle}${mark("instances",path)?" · "+mark("instances",path):""}`,37)),
            svg("title",{},said(path, subtitle, box.identity.purpose, CHANGES[mark("instances",path)])));
          box.purposeLines.forEach((line,i)=>group.appendChild(svg("text",{x:12,y:61+i*14,class:"node-subtitle node-purpose"},line)));
        }
        // A wire ends flush on the box, so a contact is the row it lands on
        // rather than a mark on the frame: the rows are ruled like a table and
        // the row itself is what a reader points at to follow its potential.
        const rows=[...new Set((placed.ports || []).map(p=>p.y+3))].sort((a,b)=>a-b);
        if(!symbol && !box.junction)
          rows.slice(1).forEach((y,i)=>group.appendChild(svg("path",{class:"node-rule pin-rule",d:`M0,${(rows[i]+y)/2} H${placed.width}`})));
        if(box.junction) {
          const colour=box.sockets[0]?.domain==="electrical" ? PF.edgeColour(merged,{conductors:[],nets:box.sockets[0].nets}) : null;
          const active=box.sockets.some(socket=>socket.nets.some(n=>ctx.highlight.nets.has(n)));
          const state=stateOf("nets",box.sockets.flatMap(s=>s.nets));
          group.appendChild(svg("circle",{cx:placed.width/2,cy:placed.height/2,r:4,
            class:`junction-dot ${box.sockets[0]?.domain || ""} ${state} ${active?"highlight":""}`,
            ...(colour?.inks && !state ? {style:`fill:${colour.inks[0]}`} : {})}));
        }
        for(const p of placed.ports || []) {
          if (!shows(sockets.get(p.id))) continue;
          const socket=sockets.get(p.id), active=socket.nets.some(n=>ctx.highlight.nets.has(n));
          const [x,y]=[p.x+3,p.y+3], east=x>placed.width/2;
          const text=socket.label || socket.name;
          // A contact is pointed at by its label, so the card's body between
          // the labels still selects the card.
          const reach=Math.min(placed.width/2,Math.min(text.length,28)*6+20);
          const region=symbol || box.junction ? {x:x-7,y:y-7,width:14,height:14}
            : {x:east?placed.width-reach:0,y:y-12,width:reach,height:24};
          // A contact on the followed potential lights its half of the row on
          // the active ground, with a lime bar on the card's edge, as a table
          // row on it does. Neither takes a click.
          const half=placed.width/2;
          if(!symbol && !box.junction) group.appendChild(svg("rect",{x:east?half:0,y:y-12,width:half,height:24,class:`socket-band ${active?"highlight":""}`}));
          const row=svg("rect",{...region,class:`socket ${symbol||box.junction?"anchor":"row"} ${socket.domain} ${stateOf("ports",socket.ports)||stateOf("nets",socket.nets)} ${active?"highlight":""}`,"data-port-id":socket.ports[0]||"","aria-label":socket.ports[0]||`${box.id} ${socket.name}`});
          // A pin is a way in: it selects its part, or the core it is the
          // end of, and highlights its potential, so its row is marked.
          const owner=endOf(socket) || path;
          if(owner) activate(row,()=>socket.nets.length===1 ? ctx.select("instances",owner,socket.nets[0]) : ctx.pick("instances",owner));
          row.appendChild(svg("title",{},`${text}\n${socket.nets.map(ctx.netLabel).join("\n")}`)); group.appendChild(row);
          if(!symbol && !box.junction) group.appendChild(svg("rect",{x:east?placed.width-4:0,y:y-12,width:4,height:24,class:`socket-bar ${active?"highlight":""}`}));
          if(symbol) {
            const side=box.symbol.sides?.get(socket.id) || anchorSide(symbol,x,y);
            const label={WEST:{x:x+8,y:y-5,"text-anchor":"start"},EAST:{x:x-8,y:y-5,"text-anchor":"end"},
              NORTH:{x:x+7,y:y+13,"text-anchor":"start"},SOUTH:{x:x+7,y:y-7,"text-anchor":"start"}}[side];
            const contactLabel = box.instance.kind === "component" ? socket.physicalName || socket.name : text;
            group.appendChild(svg("text",{...label,class:"socket-label anchor-label"},short(contactLabel,28)));
          } else if(!box.junction)
            group.appendChild(svg("text",{x:east?placed.width-12:12,y:p.y+7,"text-anchor":east?"end":"start",class:`socket-label ${active?"highlight":""}`},labelOf(socket)));
        }
        canvas.appendChild(group);
      }
      ctx.finish(ticket, {view: "schematic"});
    } catch(error) { if(!ctx.stale(ticket)) console.error(error); }
  }
  return {render, paintWire, crossings};
})();
if (typeof module !== "undefined") module.exports = PFSchematic;
