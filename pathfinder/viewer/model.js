/* Graph operations shared by the offline viewer and its tests.
 *
 * The viewer reads a build as `pf build` writes it: the kernel's three
 * records, the types table, and the derived section. Nothing is reshaped on
 * the way in. What a drawing needs that no record states directly, such as
 * where a module is reached, is derived here from those records.
 */
const PF = (() => {
  const kinds = ["instances", "ports", "nets", "nodes"];
  const key = (kind, record) => kind === "instances" ? record.path : record.id;
  // The records of one kind in a build. Nodes are derived, so they are in
  // the derived section rather than beside the three records.
  const records = (design, kind) => (kind === "nodes" ? design?.derived?.nodes : design?.[kind]) || [];
  const within = (path, parent) => path === parent || path.startsWith(parent + "/");
  // The two connection domains a design can be read in. They are independent:
  // a drawing shows both, one, or neither, and neither is a mode the other
  // falls back to.
  const DOMAINS = ["electrical", "fluidic"];
  // Authored graphs still carry a lens, which was one choice where there are
  // now two toggles. It is read as a domain set and never written back.
  const lenses = {
    overview: {label:"System overview", domain:null},
    electrical: {label:"Electrical", domain:"electrical"},
    fluidic: {label:"Fluidic system", domain:"fluidic"},
  };
  const domainSet = value => {
    const active = value instanceof Set ? value : new Set(Array.isArray(value) ? value : []);
    return new Set(DOMAINS.filter(domain => active.has(domain)));
  };
  const domainsForLens = lens => new Set(lenses[lens]?.domain ? [lenses[lens].domain] : DOMAINS);
  // Symbol overrides are authored per lens, so a domain set has to name the
  // drawing it asks for. One domain asks for that domain's art; every other
  // set asks for the shared frame the overview named.
  const symbolViewForDomains = domains => {
    const active = domainSet(domains);
    return active.size === 1 ? [...active][0] : "overview";
  };
  const textValue = value => typeof value === "string" ? value.trim() : "";
  function humanize(value) {
    const words = textValue(value).replace(/[-_]+/g," ");
    return words ? words[0].toUpperCase()+words.slice(1) : "";
  }
  const aspects = instance => instance?.aspects || {};
  const shown = instance => aspects(instance).presentation || {};
  function identity(instance) {
    const {part, assembly} = aspects(instance);
    return {
      type: humanize(shown(instance).kind) || humanize(part?.kind) ||
        ({board:"PCB",cabinet:"Cabinet",harness:"Harness",skid:"Skid"}[assembly?.kind]) ||
        (instance?.kind === "module" ? "Module" : "Component"),
      purpose: textValue(shown(instance).purpose),
    };
  }
  // An instance's documentation: its type's, or its part's.
  const doc = (idx, instance) => idx.design.types?.[instance?.type]?.doc || aspects(instance).part?.doc || "";
  // The sheet an instance was written in: the type of the nearest module at
  // or above it.
  function sourceOf(idx, path) {
    for (let at = idx.instances.get(path); at; at = idx.instances.get(at.parent))
      if (at.kind === "module") return at.type;
    return undefined;
  }
  // The drawings an instance names, resolved in one build: a symbol from its
  // own definition or its type's table, a physical view from its type's.
  // Drawing data that is not drawing data resolves to nothing, and the
  // instance falls back to a labelled box.
  function symbolDef(design, instance, use) {
    const def = use?.definition || design?.types?.[instance?.type]?.symbols?.[use?.name];
    return drawable(def) ? {...def, id: use.name} : null;
  }
  function viewDef(design, instance, id) {
    const view = design?.types?.[instance?.type]?.representations?.[id];
    return drawable(view) ? {...view, id} : null;
  }
  // What an instance is shown with that its record only names: its drawings
  // and its type's documentation. Either can change between two builds when
  // the record does not.
  const presented = (design, instance) => ({
    symbols: Object.values(shown(instance).symbol || {}).map(use => symbolDef(design, instance, use)),
    views: (shown(instance).representations || []).map(id => viewDef(design, instance, id)),
    doc: design?.types?.[instance?.type]?.doc || null,
  });
  // A symbol is a presentation of an instance that already exists. The active
  // lens chooses which drawing applies, then that lens's connection domain,
  // then the "default" drawing.
  function symbolFor(idx, instance, lens) {
    const views = shown(instance).symbol;
    if (!views) return null;
    const view = [lens, lenses[lens]?.domain, "default"].find(key => key && views[key]);
    if (!view) return null;
    const reference = views[view];
    return {view, name: reference.name, bindings: reference.anchors || {}, def: symbolDef(idx.design, instance, reference)};
  }
  // Every contact reaches an anchor or the symbol is not used: a drawing that
  // quietly hid a connection would be worse than a labelled box. A symbol the
  // graph does not define is reported the same way.
  function placeSymbol(symbol, sockets) {
    if (!symbol) return null;
    if (!symbol.def) return {...symbol, drawn: false, missing: true, unplaced: sockets.map(s => s.name)};
    const taken = new Set(), anchors = new Map(), unplaced = [];
    for (const socket of sockets) {
      const anchor = Object.keys(symbol.def.anchors)
        .find(name => !taken.has(name) && (symbol.bindings[name] || name) === socket.name);
      if (anchor === undefined) { unplaced.push(socket.name); continue; }
      taken.add(anchor); anchors.set(socket.id, anchor);
    }
    return {...symbol, drawn: !unplaced.length, missing: false, unplaced, anchors};
  }
  function attachSymbols(idx, boxes, lens) {
    for (const box of boxes) {
      if (box.boundary || box.junction) { box.symbol = null; continue; }
      const domains = instanceDomains(idx, box.instance.path);
      // Domain drawings remain independent. The overview only supplies their
      // shared physical frame; a single-domain lens never sees the other art.
      if (!lenses[lens]?.domain && domains.length > 1 &&
          (box.instance.kind === "component" || domains.some(domain => shown(box.instance).symbol?.[domain]))) {
        const parts = domains.map(domain => ({domain,
          sockets: box.sockets.filter(socket => socket.domain === domain),
          symbol: placeSymbol(symbolFor(idx, box.instance, domain), box.sockets.filter(socket => socket.domain === domain))}));
        box.symbol = groupSymbols(parts);
      } else box.symbol = placeSymbol(symbolFor(idx, box.instance, lens), box.sockets);
    }
    return boxes;
  }
  const anchorSide = (def,x,y) =>
    [[x,"WEST"],[def.width-x,"EAST"],[y,"NORTH"],[def.height-y,"SOUTH"]].sort((a,b)=>a[0]-b[0])[0][1];
  // Fixed symbol anchors and a part's own nets give the layout a consistent
  // reading direction: the first pin a part's net joins faces west and the
  // others east. This is presentation only, never an assertion of flow.
  function presentationSides(idx, boxes, edges, sockets) {
    const sides = new Map();
    for (const box of boxes) {
      if (box.symbol?.drawn) {
        for (const socket of box.sockets) {
          const [x,y] = box.symbol.def.anchors[box.symbol.anchors.get(socket.id)];
          sides.set(socket.id,box.symbol.sides?.get(socket.id) || anchorSide(box.symbol.def,x,y));
        }
      } else if (box.instance && !box.boundary) {
        const ends = new Map();
        for (const [id, outer] of idx.joins) if (within(idx.nets.get(id).owner, box.instance.path))
          for (const [net,side] of outer.map((net,i)=>[net,i ? "EAST" : "WEST"])) {
            if (!ends.has(net)) ends.set(net,new Set());
            ends.get(net).add(side);
          }
        for (const socket of box.sockets) {
          const seen = new Set(socket.nets.flatMap(net=>[...(ends.get(net) || [])]));
          if (seen.size === 1) sides.set(socket.id,[...seen][0]);
        }
      }
    }
    const partners = new Map();
    for (const edge of edges) for (const [a,b] of [[edge.a,edge.b],[edge.b,edge.a]]) {
      if (!partners.has(a)) partners.set(a,[]);
      partners.get(a).push(b);
    }
    for (const [id,others] of partners) if (!sides.has(id)) {
      const seen = new Set(others.map(other=>sides.get(other)).filter(side=>side === "WEST" || side === "EAST"));
      if (seen.size === 1) sides.set(id,[...seen][0] === "WEST" ? "EAST" : "WEST");
    }
    return sides;
  }
  function groupSymbols(parts) {
    for (const part of parts) {
      if (part.symbol?.drawn) { part.def = part.symbol.def; part.anchors = part.symbol.anchors; }
      else {
        // A missing or incomplete representation falls back in its own domain,
        // without hiding contacts or taking away the other domain's drawing.
        const width = 104, height = Math.max(48, 24 + part.sockets.length * 24);
        part.def = {width,height,anchors:Object.fromEntries(part.sockets.map((s,i)=>[s.id,[0,32+i*24]])),
          draw:[{d:`M 0 0 H ${width} V ${height} H 0 Z`,fill:"surface"}]};
        part.anchors = new Map(part.sockets.map(s=>[s.id,s.id]));
      }
    }
    const vertical = parts.every(part => [...part.anchors.values()].every(name => {
      const [x,y] = part.def.anchors[name];
      return ["WEST","EAST"].includes(anchorSide(part.def,x,y));
    }));
    // Separate lanes keep extensions from crossing another representation. For
    // drawings with top/bottom anchors, separate both axes to reserve those lanes.
    const marginX = Math.max(24,...parts.flatMap(p=>p.sockets.map(s=>Math.min((s.physicalName || s.name).length,28)*6+16)));
    const widest = Math.max(...parts.map(p=>p.def.width));
    let offsetX = marginX, offsetY = 32;
    for (const part of parts) {
      part.x = offsetX + (vertical ? (widest-part.def.width)/2 : 0); part.y = offsetY;
      offsetY += part.def.height + 40;
      if (!vertical) offsetX += part.def.width + 40;
    }
    const width = Math.max(...parts.map(p=>p.x+p.def.width)) + marginX, height = offsetY - 16;
    const anchors = {}, bindings = new Map(), sides = new Map();
    for (const part of parts) {
      part.extensions = [];
      for (const socket of part.sockets) {
        const [x,y] = part.def.anchors[part.anchors.get(socket.id)];
        const side = anchorSide(part.def,x,y), start = [part.x+x,part.y+y];
        const end = {WEST:[0,start[1]],EAST:[width,start[1]],NORTH:[start[0],0],SOUTH:[start[0],height]}[side];
        anchors[socket.id] = end; bindings.set(socket.id,socket.id); sides.set(socket.id,side);
        part.extensions.push({d:`M ${start.join(" ")} L ${end.join(" ")}`});
      }
    }
    return {drawn:true,grouped:true,parts,anchors:bindings,sides,
      name:parts.map(p=>p.symbol?.name || `${p.domain} connections`).join(" + "),
      def:{width,height,anchors}};
  }
  function instanceDomains(idx, path) {
    const nets = Object.values(idx.instances.get(path)?.io || {});
    const domains = new Set([...idx.design.ports.filter(p=>within(p.instance,path)).map(p=>p.domain), ...nets.map(n=>idx.nets.get(n)?.domain)]);
    return ["electrical","fluidic"].filter(domain=>domains.has(domain));
  }
  const stable = value => JSON.stringify(value, function (_, item) {
    return item && !Array.isArray(item) && typeof item === "object"
      ? Object.fromEntries(Object.keys(item).sort().map(k => [k, item[k]])) : item;
  });
  // The IR version this viewer reads. A build writes the kernel's three
  // records, the types table, and a `derived` section; the viewer reads
  // those as they are.
  const IR_VERSION = 2;
  // Path data is drawing geometry, never markup: only path commands and
  // numbers are accepted, so a symbol cannot carry anything else onto the
  // page. The kernel stores geometry unread, so this is where it is checked.
  const pathData = d => typeof d === "string" && d.length > 0 && d.length <= 2000 &&
    /^[Mm][MmLlHhVvCcSsQqTtAaZz0-9.,+\-eE ]*$/.test(d);
  const drawable = def => !!def && Array.isArray(def.draw) && def.draw.length > 0 &&
    def.draw.every(stroke => pathData(stroke?.d));
  // An io is recorded flat: `x10.loop_p` and `rtd[0].p` each name one net,
  // and the io they belong to is the name before the first `.` or `[`. A
  // drawing shows one lead per net and groups leads under their io.
  const ioField = name => name.split(/[.[]/)[0];
  const ioNets = (instance, field) => Object.entries(instance?.io || {})
    .filter(([name]) => field === undefined || ioField(name) === field).map(([, net]) => net);
  // Where a module's io is reached, as the drawings read it: one access per
  // io, with a contact per field. The kernel derives the ports on each side
  // of a boundary; what kind of place that is follows from what the ports
  // belong to. Contacts of a mating housing are a connector, ends of
  // conductors are leads, anything else is an entry. An io nothing outside
  // lands on is still a way in, with nothing on it yet. A cable's own ends
  // are the cable's and not a boundary.
  function accessOf(design, derived, byPath) {
    const portOf = new Map(design.ports.map(port => [port.id, port]));
    const conducts = path => !!byPath.get(path)?.aspects?.conductor;
    const components = design.instances.filter(i => i.kind === "component");
    const carrier = path => {
      const leaves = components.filter(i => within(i.path, path));
      return conducts(path) || (leaves.length > 0 && leaves.every(i => conducts(i.path)));
    };
    const groups = new Map();
    for (const boundary of derived.boundaries || []) {
      const split = boundary.field.search(/[.[]/);
      const io = split < 0 ? boundary.field : boundary.field.slice(0, split);
      const field = split < 0 ? boundary.field : boundary.field.slice(split).replace(/^\./, "");
      const id = `${boundary.module}#${io}`;
      if (!groups.has(id)) groups.set(id, {scope: boundary.module, io, fields: []});
      groups.get(id).fields.push({...boundary, field});
    }
    // What a module that is one kind of place calls itself is the word for
    // how it is reached: a terminal strip is reached at terminals, a set of
    // lead ends at leads.
    const WORDS = [[/terminal/i, "terminals"], [/lead/i, "leads"]];
    const said = path => {
      const word = byPath.get(path)?.aspects?.presentation?.kind;
      return typeof word === "string" ? WORDS.find(([like]) => like.test(word))?.[1] : undefined;
    };
    const side = name => name.includes(".") ? name.slice(0, name.lastIndexOf(".")) : name;
    const local = path => path.slice(path.lastIndexOf("/") + 1);
    const all = new Map(), access = [];
    // Deepest first: a scope reached through one of its children is reached
    // the way that child is.
    const depth = group => group.scope.split("/").length;
    for (const group of [...groups.values()].sort((a, b) => depth(b) - depth(a))) {
      if (carrier(group.scope)) continue;
      const chosen = group.fields.map(one => {
        const ports = one.inside.map(id => portOf.get(id)).filter(Boolean);
        return {one, port: ports.find(port => !conducts(port.instance)) || ports[0] || null};
      });
      const reached = chosen.filter(({port}) => port);
      const every = test => reached.length > 0 && reached.every(({port}) => test(port));
      const first = reached[0]?.port;
      // The child of this scope that holds every reached port, and how that
      // child is itself reached there.
      const child = first && [...all.values()].find(one => byPath.get(one.scope)?.parent === group.scope &&
        reached.every(({port}) => one.contacts.some(contact => contact.port === port.id)));
      const own = every(port => !!byPath.get(port.instance)?.aspects?.mating) ? "connector"
        : every(port => conducts(port.instance)) ? "leads" : said(group.scope) || (reached.length ? "entry" : "interface");
      const kind = child ? (child.kind === "connector" ? "connector" : child.kind === "leads" ? "leads" : "entry") : own;
      // A connector is reached at its housing: the component, or the module
      // that is nothing but that housing and its own contacts. An assembly
      // is never only a housing, and a cable's cores are not its contacts.
      const housing = () => {
        const contact = i => conducts(i.path) && i.parent === group.scope;
        const others = components.filter(i => within(i.path, group.scope) && !contact(i) && i.path !== first.instance);
        return others.length || byPath.get(group.scope)?.aspects?.assembly ? first.instance : group.scope;
      };
      const endpoint = child ? (child.kind === "connector" ? child.endpoint : {instance: child.scope, name: child.io})
        : own === "connector" ? {instance: housing(), name: side(first.name)}
        : {instance: group.scope, name: group.io};
      // A core is named with its cable, the way it is marked on the bench.
      const owner = port => {
        const parent = byPath.get(port.instance)?.parent;
        return conducts(port.instance) && parent !== group.scope && carrier(parent) ? parent : port.instance;
      };
      const label = port => owner(port) !== port.instance
        ? `${local(owner(port))}.${local(port.instance)}` : port.name.slice(port.name.lastIndexOf(".") + 1);
      const record = {
        id: `boundary:${group.scope}#${group.io}@${endpoint.instance}:${endpoint.name}~${kind}`,
        scope: group.scope, io: group.io, kind, endpoint, termination: child ? child.termination : own,
        owners: [...new Set(reached.map(({port}) => owner(port)))].sort(),
        contacts: chosen.map(({one, port}) => ({
          ...(port ? {label: label(port)} : {}), field: one.field, net: one.net,
          ...(port ? {port: port.id, instance: owner(port)} : {}), wired: one.outside.length > 0})),
      };
      all.set(`${group.scope}#${group.io}`, record);
      access.push(record);
    }
    return access.sort((a, b) => a.id.localeCompare(b.id));
  }
  // Access resolved for a design that is the union of two builds. Each
  // build's answer is resolved on its own and kept whole, so the union is
  // indexed with these rather than resolving its mixed records again.
  const unionAccess = new WeakMap();
  function index(design) {
    const result = {design};
    for (const kind of kinds) result[kind] = new Map(records(design, kind).map(record => [key(kind, record), record]));
    const derived = design.derived || {};
    result.netNode = new Map();
    result.instancePorts = new Map();
    for (const node of records(design, "nodes")) for (const net of node.nets) result.netNode.set(net, node);
    for (const port of design.ports) {
      if (!result.instancePorts.has(port.instance)) result.instancePorts.set(port.instance, []);
      result.instancePorts.get(port.instance).push(port);
    }
    // A component's own nets join its pins: a terminal's two clamping
    // points, a splice's every lead, a wire's two ends. Each joins the nets
    // those pins are on, in the order the net lists them.
    const portNet = new Map(design.ports.map(port => [port.id, port.net]));
    result.joins = new Map(design.nets.filter(net => result.instances.get(net.owner)?.kind === "component")
      .map(net => [net.id, (net.ports || []).map(port => portNet.get(port))]));
    // A part's own net with a condition, a relay contact or a valve seat,
    // joins its pins only in a state. It is drawn and inspected like any
    // other, and is in no node: nothing that follows a potential crosses it.
    result.conditions = new Map(design.nets.filter(net => result.joins.has(net.id) && net.when).map(net => [net.id, net.when]));
    result.joined = new Set(design.nets.flatMap(net => result.joins.has(net.id) && !result.conditions.has(net.id) ? net.ports || [] : []));
    // What energising each part's coil joins and breaks, as the build derived it.
    result.actuations = new Map((derived.actuations || []).map(one => [one.instance, one]));
    // What runs somewhere, each with both ends resolved, as the build derived it.
    result.conductors = new Map((derived.conductors || []).map(one => [one.instance, one]));
    // A node cut at the parts that separate it, a fuse: what a net class
    // belongs to, and where a traced node changes potential.
    result.potentials = new Map(), result.netPotential = new Map(), result.nodePotentials = new Map();
    for (const potential of derived.potentials || []) {
      result.potentials.set(potential.id, potential);
      for (const net of potential.nets) result.netPotential.set(net, potential);
      if (!result.nodePotentials.has(potential.node)) result.nodePotentials.set(potential.node, []);
      result.nodePotentials.get(potential.node).push(potential);
    }
    // A harness's formboard and an assembly's arrangement, by the assembly.
    result.harnesses = new Map((derived.harnesses || []).map(one => [one.assembly, one]));
    result.arrangements = new Map((derived.arrangements || []).map(one => [one.assembly, one]));
    // Boundary access, resolved here because the build records where each io
    // is reached and not what kind of place that is. It is indexed by its own
    // identity and by the module whose boundary it is, which is the module a
    // parent drawing shows it on.
    result.boundaries = new Map();
    result.boundaryScopes = new Map();
    for (const access of unionAccess.get(design) || accessOf(design, derived, result.instances)) {
      result.boundaries.set(access.id, access);
      if (!result.boundaryScopes.has(access.scope)) result.boundaryScopes.set(access.scope, []);
      result.boundaryScopes.get(access.scope).push(access);
    }
    // Each module's io nets by the name that field has there.
    result.ioFields = new Map(design.instances.map(instance =>
      [instance.path, new Map(Object.entries(instance.io || {}).map(([name, net]) => [net, name]))]));
    result.mates = derived.mates || [];
    result.findings = derived.findings || [];
    result.diagnostics = derived.diagnostics || [];
    return result;
  }
  // Whether an assembly has a formboard or an arrangement to draw.
  const laidOut = (idx, path) => idx.harnesses.has(path) || idx.arrangements.has(path);
  // Whether two accesses are the two halves of a mated pair: the build derived
  // a mate between the components behind them.
  function mated(idx, a, b) {
    if (!a || !b) return false;
    const owns = (access, path) => (access.owners || []).includes(path);
    return idx.mates.some(mate => mate.connectors.some(path => owns(a, path)) &&
      mate.connectors.some(path => owns(b, path)));
  }
  // What a boundary access is called on a drawing: the physical group where one
  // is declared, and the interface itself where none is.
  const boundaryName = access => access.endpoint
    ? `${localName(access.endpoint.instance)}.${access.endpoint.name}` : access.io;
  const ACCESS_KINDS = {interface: "Interface", connector: "Connector", terminals: "Terminals",
    leads: "Leads", entry: "Entry", pads: "Pads", port: "Port"};
  // Access kinds are library vocabulary: known ones read as written here, any
  // other as the library spelled it.
  const accessKind = kind => ACCESS_KINDS[kind] || humanize(kind) || "Interface";
  const boundariesOf = (idx, scope) => idx.boundaryScopes.get(scope) || [];
  // The contacts an access actually exposes, in the group's own order. The
  // others stay in `contacts`: a connector does not lose a pin by not using it.
  const exposedContacts = access => access.contacts.filter(contact => contact.field !== undefined && contact.field !== null);
  // The physical views an instance's type defines, in authored order. A view
  // named by an instance but absent from the graph is reported rather than
  // dropped: a missing drawing is a fact about the design, not a blank panel.
  function views(idx, path) {
    const instance = idx.instances.get(path);
    return (shown(instance).representations || []).map(id => viewDef(idx.design, instance, id) || {id, missing: true});
  }
  // The ports on a net: those the net is the net of, and, for a part's own
  // net, the pins it joins.
  const portsOn = (idx, net) => [...new Set([...idx.design.ports.filter(p => p.net === net).map(p => p.id),
    ...(idx.joins.has(net) ? idx.nets.get(net).ports || [] : [])])];
  // A condition in plain words, without the "when": `energised`, `not open`,
  // `energised and open`. `who` names the part, for text read away from it;
  // `coil` says which pins the coil is, for a part with more than one.
  function conditionText(when, {who = "", coil = false} = {}) {
    const named = who ? `${who} ` : "";
    const leaf = (c, not) => {
      if (Array.isArray(c?.energised)) return `${named}${not ? "not " : ""}energised${coil ? ` (coil ${c.energised.join("–")})` : ""}`;
      if (typeof c?.state === "string") return `${named}${not ? "not " : ""}${humanize(c.state).toLowerCase()}`;
      return null;
    };
    const words = (c, nested) => {
      if (c?.not !== undefined) return leaf(c.not, true) || `not (${words(c.not, true)})`;
      const many = Array.isArray(c?.all) ? [c.all, " and "] : Array.isArray(c?.any) ? [c.any, " or "] : null;
      if (many) {
        const text = many[0].map(one => words(one, true)).join(many[1]);
        return nested && many[0].length > 1 ? `(${text})` : text;
      }
      return leaf(c, false) || JSON.stringify(c);
    };
    return words(when, false);
  }
  // The states a part's type declares, each with the value this instance was
  // fitted with: a hand valve fitted closed says `open = False`.
  const statesOf = (idx, path) => {
    const instance = idx.instances.get(path);
    return (idx.design.types?.[instance?.type]?.states || []).map(name => ({name, value: instance?.attributes?.[name]}));
  };
  // Whether a condition holds as built: every coil de-energised, every state
  // as the instance was fitted. Unknown where a state has no value.
  function asBuilt(idx, path, when) {
    const fitted = new Map(statesOf(idx, path).map(one => [one.name, one.value]));
    const holds = c => {
      if (c?.not !== undefined) { const v = holds(c.not); return v === null ? null : !v; }
      if (Array.isArray(c?.all) || Array.isArray(c?.any)) {
        const values = (c.all || c.any).map(holds), all = !!c.all;
        if (values.includes(!all)) return !all;
        return values.includes(null) ? null : all;
      }
      if (Array.isArray(c?.energised)) return false;
      if (typeof c?.state === "string") return typeof fitted.get(c.state) === "boolean" ? fitted.get(c.state) : null;
      return null;
    };
    return holds(when);
  }
  // A part's own nets that join only in a state, each with its pins, its
  // condition in words and whether it joins as built.
  function conditionalNets(idx, path) {
    const pin = id => idx.ports.get(id)?.name ?? String(id).split(":").at(-1);
    return idx.design.nets.filter(net => net.owner === path && idx.conditions.has(net.id)).map(net => ({
      id: net.id, name: net.name || localName(net.id), domain: net.domain, when: net.when,
      pins: (net.ports || []).map(pin), text: conditionText(net.when), built: asBuilt(idx, path, net.when)}));
  }
  // Resolve references by their indexes. Encoded IDs are opaque, including
  // local layout IDs.
  function subject(idx, ref) {
    if (typeof ref === "string") {
      const kind = kinds.find(kind => idx[kind].has(ref));
      ref = {kind, id:ref};
    }
    const {kind, id, scope} = ref;
    let record = idx[kind]?.get(id), owners = [], nets = [];
    if (kind === "instances" && record) {
      owners = [id];
      nets = idx.design.ports.filter(p => within(p.instance,id)).map(p => p.net);
    } else if (kind === "ports" && record) { owners=[record.instance]; nets=[record.net]; }
    else if (["nets","nodes"].includes(kind) && record) {
      nets = kind === "nodes" ? record.nets : [id];
      owners = nets.flatMap(net => [idx.nets.get(net)?.owner,
        ...portsOn(idx, net).map(port => idx.ports.get(port)?.instance)]).filter(Boolean);
    } else if (["sections","branches"].includes(kind) && scope) {
      const drawn = loom(idx, scope);
      record = kind === "sections" ? drawn?.sections.find(one=>one.id===id)
        : drawn?.points.find(one=>one.kind==="branch" && one.id===id);
      if (record) {
        owners = kind === "sections" ? record.carries || [] : [];
        nets = owners.flatMap(owner=>idx.design.ports.filter(p=>within(p.instance,owner)).map(p=>p.net));
      }
    }
    return {...ref, resolved:!!record, owners:[...new Set(owners)].sort(),
      domains:[...new Set(nets.map(net=>idx.nets.get(net)?.domain).filter(Boolean))].sort()};
  }
  function findingInfo(idx, finding) {
    const subjects = (finding.subjects || []).map(ref=>subject(idx,ref));
    const coverage = [...new Set(finding.coverage?.length ? finding.coverage
      : subjects.flatMap(one=>one.owners))].filter(path=>idx.instances.has(path)).sort();
    const domains = Array.isArray(finding.domains) ? finding.domains
      : [...new Set(subjects.flatMap(one=>one.domains))].sort();
    return {subjects, coverage, domains};
  }
  function findings(idx, path) {
    if (!idx) return [];
    return idx.findings.filter(finding => {
      const info = findingInfo(idx,finding);
      // Unresolved references remain visible at root; no guessed owner
      // silently distributes a check to unrelated child hardware.
      return path === idx.design.root || info.coverage.some(owner=>within(owner,path));
    });
  }
  function verdict(list) {
    const count = outcome => list.filter(finding => finding.outcome === outcome).length;
    const counts = {pass:count("pass"), fail:count("fail"),
      insufficient:count("insufficient"), "not-applicable":count("not-applicable")};
    return {...counts, state: counts.fail ? "fail" : counts.insufficient ? "insufficient"
      : counts.pass ? "pass" : counts["not-applicable"] ? "not-applicable" : "none"};
  }
  // What changed between two builds, record by record. An instance whose
  // record is the same is still changed when a drawing it names was redrawn.
  function compare(before, after) {
    const changes = {};
    for (const kind of kinds) {
      const old = new Map(records(before, kind).map(r => [key(kind, r), r]));
      const now = new Map(records(after, kind).map(r => [key(kind, r), r]));
      changes[kind] = new Map();
      if (!before) continue;
      for (const [id, record] of now) {
        if (!old.has(id)) changes[kind].set(id, "added");
        else if (stable(record) !== stable(old.get(id)) || (kind === "instances" &&
          stable(presented(before, old.get(id))) !== stable(presented(after, record)))) changes[kind].set(id, "changed");
      }
      for (const id of old.keys()) if (!now.has(id)) changes[kind].set(id, "removed");
    }
    return changes;
  }
  // Both builds as one design, so a comparison can draw what was removed
  // beside what is current. Every record is kept by its identity, the
  // current one winning where both have it.
  function union(before, after) {
    const merge = (a = [], b = [], id) => {
      const kept = new Map(a.map(one => [id(one), one]));
      for (const one of b) kept.set(id(one), one);
      return [...kept.values()].sort((x, y) => id(x).localeCompare(id(y)));
    };
    const was = before?.derived || {}, now = after.derived || {};
    const result = {...after, types: {...before?.types, ...after.types},
      derived: {...now,
        nodes: merge(was.nodes, now.nodes, one => one.id),
        conductors: merge(was.conductors, now.conductors, one => one.instance),
        harnesses: merge(was.harnesses, now.harnesses, one => one.assembly),
        arrangements: merge(was.arrangements, now.arrangements, one => one.assembly),
        mates: merge(was.mates, now.mates, one => one.id)}};
    for (const kind of ["instances", "ports", "nets"])
      result[kind] = merge(before?.[kind], after[kind], one => key(kind, one));
    // Boundary access is resolved within one build and never across two, so
    // the union keeps whole resolved answers rather than merging their parts.
    // A removed connector keeps its own old contacts instead of borrowing the
    // ports of whatever now stands in its place.
    const access = (design, byPath) => accessOf(design, design.derived || {}, byPath);
    const pathsOf = design => new Map(design.instances.map(one => [one.path, one]));
    unionAccess.set(result, merge(before ? access(before, pathsOf(before)) : [], access(after, pathsOf(after)), one => one.id));
    // Removed hardware keeps the drawing it had. Where its type has since been
    // redrawn, the old symbol is written into the instance itself.
    const current = new Set(after.instances.map(one => one.path));
    result.instances = result.instances.map(instance => {
      const uses = shown(instance).symbol;
      if (current.has(instance.path) || !uses) return instance;
      const symbol = Object.fromEntries(Object.entries(uses).map(([view, use]) => {
        const def = symbolDef(before, instance, use);
        return [view, def && stable(def) !== stable(symbolDef(result, instance, use))
          ? {...use, definition: def} : use];
      }));
      return {...instance, aspects: {...instance.aspects, presentation: {...shown(instance), symbol}}};
    });
    return result;
  }
  // Authored prose is plain text. Blank lines separate paragraphs; other line
  // breaks are the author's and are preserved by the viewer.
  function paragraphs(doc) {
    return String(doc || "").split(/\n\s*\n/).map(part => part.replace(/^\n+|\n+$/g, "")).filter(Boolean);
  }
  function changedKeys(before, after) {
    const names = new Set([...Object.keys(before || {}), ...Object.keys(after || {})]);
    return [...names].filter(name => stable(before?.[name]) !== stable(after?.[name])).sort();
  }
  // What kind of conductor an instance is, in the words its sheet used.
  const conductorKind = (idx, path) => {
    const instance = idx.instances.get(path);
    return shown(instance).kind || aspects(instance).part?.kind || null;
  };
  // The individual conductors a connection carries, with the physical facts the
  // build already holds. A connection never invents continuity: rows come from
  // its own conductors, or from its nets when nothing physical carries them.
  function conductors(idx, edge, scope) {
    const label = net => netName(idx, net, scope).replace(/^io\./, "");
    if (edge.conductors.length) return edge.conductors.map(path => {
      const conductor = idx.conductors.get(path), nets = [conductor.a.net, conductor.b.net];
      return {name: circuitName(idx, nets.map(label), nets, scope), conductor: path,
        kind: conductorKind(idx, path), attrs: conductor.attributes || {}, nets};
    });
    return edge.nets.map(net => ({name: label(net), conductor: null, kind: null, attrs: {}, nets: [net]}));
  }
  // Instances by name, tag, part number or what they are, and the nets
  // between parts by name. A part's own nets are found through the part,
  // except one that joins only in a state: a relay contact or a valve seat
  // is a thing a reader asks about by name.
  function search(idx, query) {
    const q = query.trim().toLowerCase();
    if (!q) return [];
    return [
      ...idx.design.instances.filter(i => [i.path, i.attributes?.tag, aspects(i).part?.mpn, identity(i).type, identity(i).purpose]
        .some(v => String(v || "").toLowerCase().includes(q))).map(i => ({kind: "instances", id: i.path})),
      ...idx.design.nets.filter(n => (!idx.joins.has(n.id) || idx.conditions.has(n.id)) && [n.id, n.name].some(v => String(v || "").toLowerCase().includes(q)))
        .map(n => ({kind: "nets", id: n.id})),
    ];
  }
  // Leads are the finest physical granularity a drawing can show: one contact
  // carrying one net, named as the io records it. Bundles are only re-formed
  // where a connection leaves the product being drawn.
  const ioLeads = (idx, instance) => Object.entries(instance?.io || {})
    .map(([name, net]) => ({name, net, field: ioField(name)}));
  // The interface an io was declared with, where the sheet declared one.
  const fieldInterface = (idx, instance, field) => aspects(instance)["pf.io"]?.[field]?.type || null;
  const localName = path => String(path).split("/").at(-1);
  // The circuit a conductor belongs to: the field both of its contacts agree on,
  // so `back.rtd1_p` meeting `a.rtd1_p` reads as `rtd1_p`. Contacts that disagree
  // fall back to the net's own name rather than inventing a shared circuit.
  function circuitName(idx, contacts, nets, scope) {
    const [a, b] = contacts.map(name => String(name).split(".").at(-1));
    if (a && a === b) return a;
    return netName(idx, nets[0], scope).replace(/^io\./, "");
  }
  // What a net is called where it is being read. A net a module was handed,
  // or had made for its io, is inside that module the io field it is:
  // `x10.loop_p` in the cabinet, whatever its owner calls it one level up.
  function netName(idx, net, scope) {
    return (scope && idx.ioFields?.get(scope)?.get(net)) || idx.nets.get(net)?.name || net;
  }
  // Project one module onto immediate children. Wires, cables and tubes can
  // fold into connections. Internal continuity alone does not make hardware a
  // wire: terminal blocks, contacts and splices keep their bodies and pins.
  // Whether material runs somewhere is whether the instance says it is a
  // conductor, never what it is called.
  const conducts = (idx, path) => !!aspects(idx.instances.get(path)).conductor;
  // Whether a part's own net is the inside of a conductor rather than a
  // junction inside a part.
  const routed = (idx, net) => conducts(idx, idx.nets.get(net)?.owner);
  // Whether an instance is material that runs somewhere and nothing else: a
  // conductor, or a module made only of them, a cable. It has no assembly of
  // its own to open; what it is made of is its connectivity.
  function carries(idx, path) {
    if (conducts(idx, path)) return true;
    const leaves = idx.design.instances.filter(i => i.kind === "component" && within(i.path, path));
    return leaves.length > 0 && leaves.every(i => conducts(idx, i.path));
  }
  // A part made only of conducting material: every pin is joined to another
  // by one of its own nets, and it is not a housing that mates.
  function continuous(idx, instance) {
    const pins = idx.instancePorts.get(instance.path) || [];
    return instance.kind === "component" && !aspects(instance).mating && pins.length > 0 &&
      pins.every(port => idx.joined.has(port.id));
  }
  // A part's own nets at or under a path that always join: one that joins
  // only in a state makes nothing continuous and no run.
  const joinsWithin = (idx, path) => [...idx.joins].filter(([id]) => !idx.conditions.has(id) && within(idx.nets.get(id).owner, path));
  // A conductor is a connection: one circuit between two ends, a component
  // with two pins; how its ends are finished is a termination, not a part
  // of it. A bundle of conductors, a
  // cable, is a connection where it links exactly two things and a place
  // otherwise. An author's `draw` overrides either. An assembly is never
  // folded away by this rule: a harness is a body in the drawing that answers
  // connectivity.
  function foldsIntoConnection(idx, child, touching) {
    const descendants = idx.design.instances.filter(i => within(i.path, child.path));
    const leaves = descendants.filter(i => i.kind === "component");
    if (descendants.some(i => aspects(i).assembly) || !leaves.length || !leaves.every(i => continuous(idx, i))) return false;
    const declared = shown(child).draw || (aspects(child).conductor ? "connection" : undefined);
    if (declared === "box") return false;
    const owned = joinsWithin(idx, child.path);
    if (declared !== "connection" && (!owned.length || !owned.every(([id]) => routed(idx, id)))) return false;
    const linked = new Set();
    for (const boxes of touching.values()) if (boxes.has(child.path)) for (const box of boxes) if (box !== child.path) linked.add(box);
    return declared === "connection" || linked.size === 2;
  }
  // Which of this scope's children each net reaches, and the scope's own io
  // leaving the sheet. Exact net identity only: a potential that runs on
  // through a terminal strip says nothing about what a carrier contains.
  function touchingChildren(idx, scope, children) {
    const owner = new Map();
    for (const child of children) for (const i of idx.design.instances)
      if (within(i.path, child.path)) owner.set(i.path, child.path);
    const touching = new Map();
    const touch = (net, box) => {
      if (!touching.has(net)) touching.set(net, new Set());
      touching.get(net).add(box);
    };
    for (const port of idx.design.ports) if (owner.has(port.instance)) touch(port.net, owner.get(port.instance));
    for (const lead of ioLeads(idx, idx.instances.get(scope))) touch(lead.net, `@boundary:${lead.field}`);
    return touching;
  }
  // The physical projection of a scope: what is here, and what runs between.
  //
  // A harness is a body in Connectivity and a bundle here, and that difference
  // is the whole difference between the two questions. What a carrier reaches
  // comes from its own declared access and its own subtree — never from
  // following a potential across the rest of the system, where a shared return
  // or a terminal strip would pull unrelated branches into it.
  function interconnect(idx, scope) {
    const children = idx.design.instances.filter(i => i.parent === scope);
    const touching = touchingChildren(idx, scope, children);
    const carriers = [], bodies = [];
    for (const child of children) {
      // A harness carries things wherever it goes, however many ends it has.
      // Anything else has to earn the same treatment the schematic gives it.
      const kind = aspects(child).assembly?.kind === "harness" ? "harness"
        : foldsIntoConnection(idx, child, touching) ? "cable" : null;
      if (kind) carriers.push({id: child.path, instance: child, kind, ends: carrierEnds(idx, child)});
      else bodies.push({id: child.path, instance: child, access: boundariesOf(idx, child.path)});
    }
    const carrying = new Set(carriers.map(carrier => carrier.id));
    const byPath = new Map(bodies.map(body => [body.id, body]));
    const landing = (path, nets) => byPath.get(path)?.access
      .find(one => one.contacts.some(contact => contact.net && nets.has(contact.net)))?.id || null;
    for (const carrier of carriers) {
      carrier.members = members(idx, carrier.instance.path);
      // Which equipment this carrier's own conductors actually reach. Only the
      // nets its own ports sit on: a potential continuing beyond a terminal
      // strip is not evidence that this carrier goes there.
      const reach = new Map();
      for (const net of carrier.members.nets) for (const box of touching.get(net) || []) {
        if (box === carrier.id || carrying.has(box)) continue;
        if (!reach.has(box)) reach.set(box, new Set());
        reach.get(box).add(net);
      }
      const reached = new Set();
      for (const end of carrier.ends) {
        // Two declarations naming the same nets is the strongest evidence the
        // graph offers about where a carrier lands. Sharing a potential is not
        // being declared to mate, and nothing drawn here says that it is.
        const candidates = [...reach].filter(([, nets]) => [...nets].some(net => end.nets.has(net)));
        end.candidates = candidates.map(([path]) => path);
        if (candidates.length !== 1) continue;
        end.at = candidates[0][0];
        end.atAccess = landing(end.at, end.nets);
        reached.add(end.at);
      }
      // An end on a potential several pieces of equipment share, such as a
      // drain bonded to the supply's earth, is no place of its own when the
      // carrier already goes to one of them: the bond is made where the
      // harness is, inside it, and not run out to the supply.
      const bonded = new Set(carrier.ends.filter(end => !end.at && end.candidates.length > 1 &&
        end.candidates.some(path => reached.has(path))));
      // Several plugs of one harness can land on the same enclosure. Resolve
      // every end before dropping equipment from the undeclared fallback, and
      // with it equipment reached only on nets an end already accounts for:
      // that is the potential going on, not the carrier.
      const landed = new Set(carrier.ends.filter(end => end.at || bonded.has(end)).flatMap(end => [...end.nets]));
      carrier.ends = carrier.ends.filter(end => !bonded.has(end));
      for (const path of reached) reach.delete(path);
      for (const [path, nets] of reach) if ([...nets].every(net => landed.has(net))) reach.delete(path);
      // Equipment a carrier reaches without a declaration saying how. Drawing
      // it is honest; calling it a connector would not be.
      for (const [path, nets] of reach) carrier.ends.push({
        id: `end:${carrier.id}@${path}`, access: null, io: null, undeclared: true,
        at: path, atAccess: landing(path, nets), nets, ports: new Set(), candidates: [path]});
      // An interface group nobody declared, reaching nothing this sheet shows,
      // is not drawn as an end: a shield returning inside its own cable is not
      // a place the cable goes.
      carrier.ends = carrier.ends.filter(end => end.access || end.at);
      carrier.runs = runsWithin(idx, carrier.instance.path, carrier.ends);
      // Ends the carrier's own conductors leave common are drawn meeting at a
      // point, because choosing which pair to run between them would assert a
      // route the design does not state. Everything else is a plain run.
      carrier.common = carrier.runs.some(run => run.ends.length > 2);
    }
    // A carrier is on this sheet where it runs between two of its ends or has a
    // declared end landed on nothing. A wire whose far end is a flying lead
    // runs nowhere here: it is connectivity, and drawing it would be a box with
    // nothing leaving it.
    const drawn = carriers.filter(carrier => carrier.runs.some(run => run.ends.length > 1) ||
      carrier.ends.some(end => end.access && !end.at));
    carriers.splice(0, carriers.length, ...drawn);
    // Which carrier lands on each declared access, and through which of its own
    // ends. Two declarations naming the same nets is what this records; whether
    // the two housings mate is a separate statement, and not one made here.
    const facing = new Map();
    for (const carrier of carriers) for (const end of carrier.ends) {
      if (!end.atAccess) continue;
      if (!facing.has(end.atAccess)) facing.set(end.atAccess, []);
      facing.get(end.atAccess).push({carrier: carrier.instance.path, end});
      if (end.access) {
        if (!facing.has(end.access.id)) facing.set(end.access.id, []);
        facing.get(end.access.id).push({carrier: carrier.instance.path, end, own: true, at: end.atAccess});
      }
    }
    // Two bodies here whose own connectors the build derived to mate are
    // plugged into each other, with nothing running between them. Only the
    // derived mate says so: a potential the two share, or two declarations
    // naming the same nets, is not a pair of housings pushed together. A
    // connector inside a carrier is never on a body, so carriers stay routes.
    const holder = new Map();
    for (const body of bodies) for (const access of body.access)
      for (const owner of access.owners || []) holder.set(owner, {body: body.id, access});
    const mates = [];
    for (const mate of idx.mates || []) {
      const ends = mate.connectors.map(path => holder.get(path));
      if (ends.length !== 2 || !ends.every(Boolean) || ends[0].body === ends[1].body) continue;
      // Which half is the plug is the housing's own statement, never a guess
      // from its name; a pair where neither or both say so is drawn genderless.
      mates.push({id: mate.id, nets: mate.nets || [], ends: ends.map((end, n) => ({...end,
        connector: mate.connectors[n], role: aspects(idx.instances.get(mate.connectors[n])).mating?.role || null}))});
    }
    return {scope, bodies, carriers, facing, mates};
  }
  // Where a carrier can be reached. A declared access is the answer when there
  // is one; otherwise its io are all that is known.
  function carrierEnds(idx, child) {
    const access = boundariesOf(idx, child.path);
    if (access.length) return access.map(one => ({
      id: one.id, access: one, io: one.io, at: null, atAccess: null,
      nets: new Set(one.contacts.map(c => c.net).filter(Boolean)),
      ports: new Set(one.contacts.map(c => c.port).filter(Boolean)),
    }));
    return [...new Set(Object.keys(child.io || {}).map(ioField))].map(field => ({
      id: `end:${child.path}#${field}`, access: null, io: field, at: null, atAccess: null,
      nets: new Set(ioNets(child, field)), ports: new Set(),
    }));
  }
  // Which of a carrier's ends its own conductors actually join, and what runs
  // between them. Continuity is followed only through the nets of parts the
  // carrier contains: a potential that carries on past a terminal strip
  // outside says nothing about what this carrier contains, and two ends common
  // outside it are not joined inside it.
  function runsWithin(idx, path, ends) {
    const parent = new Map();
    const add = net => { if (!parent.has(net)) parent.set(net, net); };
    const find = net => {
      while (parent.get(net) !== net) { parent.set(net, parent.get(parent.get(net))); net = parent.get(net); }
      return net;
    };
    const join = (a, b) => { add(a); add(b); const ra = find(a), rb = find(b); if (ra !== rb) parent.set(ra, rb); };
    for (const port of idx.design.ports) if (within(port.instance, path)) add(port.net);
    const owned = joinsWithin(idx, path).filter(([, outer]) => outer.length);
    for (const [, outer] of owned) for (const net of outer) join(outer[0], net);
    const groups = new Map();
    const group = net => {
      const root = find(net);
      if (!groups.has(root)) groups.set(root, {ends: new Set(), nets: new Set(), ports: new Set(), conductors: 0});
      return groups.get(root);
    };
    for (const [id, outer] of owned) {
      const found = group(outer[0]);
      for (const net of outer) found.nets.add(net);
      if (routed(idx, id)) found.conductors += 1;
    }
    for (const port of idx.design.ports) if (parent.has(port.net) && within(port.instance, path)) {
      const found = group(port.net);
      found.nets.add(port.net); found.ports.add(port.id);
    }
    for (const end of ends) for (const net of end.nets) if (parent.has(net)) group(net).ends.add(end.id);
    // Runs joining the same pair of ends are one: a two-core cable between two
    // connectors is one route on the drawing, not two.
    const runs = new Map();
    for (const found of groups.values()) {
      if (found.ends.size < 2) continue;
      const key = [...found.ends].sort().join("|");
      const run = runs.get(key) ||
        {ends: [...found.ends].sort(), nets: new Set(), ports: new Set(), conductors: 0};
      for (const net of found.nets) run.nets.add(net);
      for (const port of found.ports) run.ports.add(port);
      run.conductors += found.conductors;
      runs.set(key, run);
    }
    return [...runs.values()];
  }
  // Exactly what a carrier contains, from its own subtree. These are the build's
  // own IDs, so following one of them is following the conductor itself.
  function members(idx, path) {
    const ports = new Set(), nets = new Set();
    for (const port of idx.design.ports) if (within(port.instance, path)) { ports.add(port.id); nets.add(port.net); }
    return {ports, nets, conductors: [...idx.conductors.keys()].filter(one => within(one, path))};
  }
  function project(idx, scope) {
    const children = idx.design.instances.filter(i => i.parent === scope);
    const scopeInstance = idx.instances.get(scope);
    // Opening a component shows that component, including its own ports and
    // continuity. An empty child list does not mean the hardware is absent.
    if (!children.length && scopeInstance?.kind === "component") children.push(scopeInstance);
    // One boundary box per io group, so a harness can leave the sheet at both
    // ends instead of folding every lead back into a single off-page box.
    const boundaryLeads = (scopeInstance?.kind === "component" ? [] : ioLeads(idx, scopeInstance))
      .map(lead => ({...lead, box: `@boundary:${lead.field}`}));
    const boundaries = [...new Set(boundaryLeads.map(lead => lead.box))]
      .map(id => ({id, instance: scopeInstance, boundary: true, field: id.slice("@boundary:".length), sockets: []}));
    const owner = new Map();
    for (const child of children) for (const i of idx.design.instances) if (within(i.path, child.path)) owner.set(i.path, child.path);
    const touching = new Map();
    const touch = (net, box) => { if (!touching.has(net)) touching.set(net, new Set()); touching.get(net).add(box); };
    for (const port of idx.design.ports) if (owner.has(port.instance)) touch(port.net, owner.get(port.instance));
    for (const lead of boundaryLeads) touch(lead.net, lead.box);
    const folded = new Set();
    for (const child of children) if (foldsIntoConnection(idx, child, touching)) folded.add(child.path);
    // A drawing that folded everything would show only its own edges, so the
    // contents of a cable stay boxes when nothing else would remain.
    if (children.length && children.every(child => folded.has(child.path))) folded.clear();
    const boxes = children.filter(i => !folded.has(i.path)).map(instance => ({id: instance.path, instance, sockets: []}));
    boxes.unshift(...boundaries);
    const byId = new Map(boxes.map(box => [box.id, box]));
    const leads = [];
    for (const box of boxes) {
      if (box.boundary) leads.push(...boundaryLeads.filter(lead => lead.box === box.id));
      else if (box.instance.kind === "component")
        leads.push(...(idx.instancePorts.get(box.id) || []).map(p => ({box: box.id, name: p.name, field: p.name, net: p.net, port: p.id})));
      else leads.push(...ioLeads(idx, box.instance).map(lead => ({...lead, box: box.id})));
    }
    // A retained module may have lost io fields in a comparison. Preserve those
    // contacts using actual cross-boundary net memberships.
    for (const box of boxes.filter(b => !b.boundary && b.instance?.kind === "module")) {
      const exposed = new Set(leads.filter(lead => lead.box === box.id).map(lead => lead.net));
      for (const port of idx.design.ports.filter(p => within(p.instance, box.id))) {
        if (exposed.has(port.net)) continue;
        if (!idx.design.ports.some(p => p.net === port.net && !within(p.instance, box.id))) continue;
        const name = port.instance.slice(box.id.length + 1) + ":" + port.name;
        leads.push({box: box.id, name, field: name, net: port.net});
        exposed.add(port.net);
      }
    }
    const byNet = new Map();
    for (const lead of leads) { if (!byNet.has(lead.net)) byNet.set(lead.net, []); byNet.get(lead.net).push(lead); }
    // What runs on this sheet outside the boxes. A conductor is drawn whole,
    // between the two nets its ends sit on: a wire with ferrules crimped on
    // is one run, the ferrules being terminations. Inside anything folded that
    // is not a conductor, a part's own net is drawn from its first pin to each
    // of the others, one junction however many pins it has.
    const loose = path => path !== scope && within(path, scope) &&
      !boxes.some(box => !box.boundary && box.instance && within(path, box.id));
    const whole = [...idx.conductors.values()].filter(one => loose(one.instance));
    const material = [
      ...whole.map(one => ({nets: [one.a.net, one.b.net], owner: one.instance, conductor: one.instance})),
      ...[...idx.joins].filter(([id]) => {
        const owner = idx.nets.get(id).owner;
        return loose(owner) && !idx.conditions.has(id) && !whole.some(one => within(owner, one.instance));
      }).flatMap(([id, outer]) => outer.slice(1).map(net => ({nets: [outer[0], net], owner: idx.nets.get(id).owner}))),
    ];
    const runs = [];
    for (const [net, group] of byNet) for (const other of group.slice(1)) runs.push({a: group[0], b: other, nets: [net]});
    // An end that lands on nothing drawn here is a junction of its own, rather
    // than a connection invented to another pin of the same part.
    for (const {nets, owner, conductor} of material) {
      const ends = nets.map(net => {
        if (byNet.get(net)?.length) return byNet.get(net)[0];
        const box = {id: `junction:${net}`, junction: true, sockets: []};
        boxes.push(box); byId.set(box.id, box);
        const lead = {box: box.id, name: idx.nets.get(net)?.name || "net", field: "net", net};
        byNet.set(net, [lead]);
        return lead;
      });
      runs.push({a: ends[0], b: ends[1], nets, owner, conductor});
    }
    // Products keep their connections bundled: their internals are not on this
    // sheet, so an eight-core link to one of them is one connection, not eight.
    // The sheet's own boundary is not a product: a harness drawing should show
    // every core arriving at its leads, not one thick line leaving the page.
    const product = box => !box?.boundary && !!aspects(box?.instance).assembly;
    const bundled = new Set();
    for (const [net, group] of byNet) if (group.some(lead => product(byId.get(lead.box)))) bundled.add(net);
    for (const run of runs) if (run.nets.some(net => bundled.has(net))) for (const net of run.nets) bundled.add(net);
    const sockets = new Map();
    function contact(lead) {
      const box = byId.get(lead.box), aggregate = bundled.has(lead.net);
      const id = `socket:${lead.box}:${aggregate ? lead.field : lead.name}`;
      if (!sockets.has(id)) {
        const socket = {id, box: lead.box, name: aggregate ? lead.field : lead.name, nets: [], ports: [], bundle: null,
          domain: idx.nets.get(lead.net)?.domain || "electrical"};
        sockets.set(id, socket); box.sockets.push(socket);
      }
      const socket = sockets.get(id);
      if (!socket.nets.includes(lead.net)) socket.nets.push(lead.net);
      if (lead.port && !socket.ports.includes(lead.port)) socket.ports.push(lead.port);
      if (aggregate && socket.nets.length > 1)
        socket.bundle = (box.instance && fieldInterface(idx, box.instance, lead.field)) || lead.field;
      return socket;
    }
    const edges = new Map();
    for (const run of runs) {
      const a = contact(run.a), b = contact(run.b);
      if (a.id === b.id && !run.owner) continue;
      const domain = idx.nets.get(run.nets[0])?.domain;
      const key = JSON.stringify([[a.id, b.id].sort(), run.owner || "net", domain]);
      if (!edges.has(key)) edges.set(key, {id: `edge:${edges.size}`, a: a.id, b: b.id, nets: [], conductors: [],
        material: 0, owner: run.owner || null, contacts: [run.a.name, run.b.name], domain});
      const edge = edges.get(key);
      edge.nets.push(...run.nets);
      if (run.owner) edge.material += 1;
      if (run.conductor) edge.conductors.push(run.conductor);
    }
    // A component that stays a place keeps every pin it has. A spare terminal
    // on a strip is somewhere a wire can land, and a block drawn with one of
    // its two clamping points missing says the part is something it is not.
    // A module is left alone: an io lead nothing is attached to is an empty
    // off-page box rather than a contact you could use.
    for (const lead of leads) {
      const box = byId.get(lead.box);
      if (box && !box.boundary && box.instance?.kind === "component") contact(lead);
    }
    for (const item of edges.values()) {
      item.nets = [...new Set(item.nets)];
      item.bundle = sockets.get(item.a).bundle || sockets.get(item.b).bundle;
      // How many circuits the connection is: one per run of material, or
      // one per net where nothing physical carries it.
      item.count = item.material || item.nets.length;
      if (item.owner) {
        const instance = idx.instances.get(item.owner);
        item.carrier = instance?.parent && folded.has(instance.parent) ? instance.parent : item.owner;
      }
    }
    // An interface is one drawing pin only while it stays bundled. If its
    // conductors are drawn separately, give each net its own endpoint; sharing
    // a pin would let the router draw different potentials as a joined trunk.
    for (const socket of [...sockets.values()]) {
      if (!socket.bundle) continue;
      const incident = [...edges.values()].filter(edge=>edge.a===socket.id || edge.b===socket.id);
      if (!incident.length || incident.some(edge=>edge.count!==1)) continue;
      const endpoints = incident.map(edge=>({edge,nets:socket.nets.filter(net=>edge.nets.includes(net))}));
      if (endpoints.some(end=>end.nets.length!==1)) continue;
      const nets = [...new Set(endpoints.flatMap(end=>end.nets))];
      if (nets.length < 2) continue;
      const box = byId.get(socket.box), replacements = new Map();
      for (const net of nets) {
        const lead = leads.find(lead=>lead.box===socket.box && lead.net===net);
        const name = lead?.name || idx.nets.get(net)?.name || net;
        const pin = {...socket,id:`${socket.id}:net:${net}`,name,label:name,nets:[net],bundle:null,
          ports:socket.ports.filter(id=>idx.ports.get(id)?.net===net)};
        replacements.set(net,pin); sockets.set(pin.id,pin);
      }
      box.sockets.splice(box.sockets.indexOf(socket),1,...replacements.values());
      sockets.delete(socket.id);
      for (const {edge,nets:[net]} of endpoints) {
        if (edge.a===socket.id) edge.a=replacements.get(net).id;
        if (edge.b===socket.id) edge.b=replacements.get(net).id;
      }
    }
    for (const edge of edges.values()) if (edge.count===1) edge.bundle=null;
    const carried = new Map();
    for (const item of edges.values()) if (item.carrier) carried.set(item.carrier, (carried.get(item.carrier) || 0) + 1);
    for (const item of edges.values()) {
      const circuit = circuitName(idx, item.contacts, item.nets, scope), name = item.carrier ? localName(item.carrier) : null;
      const a = sockets.get(item.a), b = sockets.get(item.b);
      const interfaceName = a.name === b.name ? a.name : null;
      if (item.count > 1) item.label = [name || interfaceName, `${item.count} connections`].filter(Boolean).join(" · ");
      else if (name) item.label = carried.get(item.carrier) > 1 ? `${name} · ${circuit}` : name;
      else item.label = circuit || item.nets[0];
    }
    // Keep logical socket names for interface grouping and symbol bindings.
    // Physical labels are resolved from actual descendant ports on this net,
    // never from a symbol row or from the transitive electrical potential.
    for (const socket of sockets.values()) {
      const box = byId.get(socket.box);
      if (!box.instance || socket.bundle || socket.domain !== 'electrical' || box.boundary) continue;
      const owner = box.instance.path;
      const ports = idx.design.ports.filter(p => within(p.instance, owner) && socket.nets.includes(p.net));
      socket.physicalPorts = ports.map(p => p.id);
      if (ports.length !== 1) continue; // A fan-out has no single physical endpoint.
      const port = ports[0];
      const endpoint = port.instance === owner ? port.name : `${port.instance.slice(owner.length + 1)}:${port.name}`;
      socket.physicalName = endpoint;
      socket.label = endpoint;
    }
    // An io group with nothing attached in this drawing, such as an unused
    // shield, would render as an empty off-page box.
    return {boxes: boxes.filter(box => !box.boundary || box.sockets.length), sockets, edges: [...edges.values()]};
  }

  // The runs of harness an assembly's formboard describes, or where its
  // arrangement places its hardware: where each piece sits, where the bundle
  // divides, and which run carries what. Every identity here comes from the
  // records the schematic already uses — a loom is another drawing of the same
  // instances, ports, and conductors, never a second set.
  //
  // A formboard routes conductors, and a cable is bought, cut and pulled as one
  // piece: a core of a cable is that cable on a run, the way it is on the bench.
  // The outermost carrier inside the scope is the cable; a loose wire is itself.
  function cableOf(idx, path, scope) {
    let found = path;
    for (let up = idx.instances.get(path)?.parent; up && up !== scope && within(up, scope); up = idx.instances.get(up)?.parent)
      if (carries(idx, up)) found = up;
    return found;
  }
  function loom(idx, scope) {
    const harness = idx.harnesses.get(scope), arranged = idx.arrangements.get(scope);
    if (!harness && !arranged) return null;
    const points = new Map();
    // A formboard node is a placed instance or a point the bundle divides at.
    // A section names its ends by the instance where one is placed there.
    const end = id => harness?.nodes?.[id]?.instance || id;
    for (const [id, node] of Object.entries(harness?.nodes || {}))
      points.set(end(id), node.instance
        ? {id: node.instance, kind: "placement", at: node.at, rotation: 0, label: node.label || null, instance: node.instance}
        : {id, kind: "branch", at: node.at, label: node.label || null});
    for (const [path, placed] of Object.entries(arranged?.placed || {}))
      points.set(path, {id: path, kind: "placement", at: placed.at, rotation: placed.rotation || 0, label: null, instance: path});
    // Which conductors run along each segment: the routes the build derived,
    // each one conductor's way from one end to the other.
    const along = new Map();
    for (const route of harness?.routes || []) for (const id of route.segments || []) {
      if (!along.has(id)) along.set(id, new Set());
      for (const path of route.conductors || []) along.get(id).add(path);
    }
    const carried = new Map();
    // A run lists what it carries by cable, and either a cable or one of its
    // cores finds the runs it takes.
    const sections = Object.entries(harness?.segments || {}).map(([id, segment]) => {
      const cables = [];
      for (const path of segment.carries || []) {
        const cable = cableOf(idx, path, scope);
        if (!cables.includes(cable)) cables.push(cable);
        for (const one of new Set([path, cable])) {
          if (!carried.has(one)) carried.set(one, []);
          if (!carried.get(one).includes(id)) carried.get(one).push(id);
        }
      }
      return {id, a: end(segment.from), b: end(segment.to),
        from: points.get(end(segment.from)) || null, to: points.get(end(segment.to)) || null,
        ...(typeof segment.length === "number" ? {length: {value: segment.length, unit: "mm"}} : {}),
        label: segment.label || null, carries: cables,
        conductors: [...(along.get(id) || [])].map(path => idx.conductors.get(path)).filter(Boolean)};
    });
    // The conductors inside the assembly, each drawn whole. What no section
    // carries is named rather than left out: a wire nobody routed is a fact
    // about the design, not an absence in the drawing.
    const loose = path => path !== scope && within(path, scope);
    const inside = [...idx.conductors.values()]
      .filter(one => loose(one.instance)).map(one => one.instance).sort();
    const at = axis => [...points.values()].map(point => point.at[axis]);
    const bounds = points.size
      ? {minX: Math.min(...at(0)), maxX: Math.max(...at(0)), minY: Math.min(...at(1)), maxY: Math.max(...at(1))}
      : {minX: 0, maxX: 0, minY: 0, maxY: 0};
    const record = harness || arranged;
    return {source: record.source || null, doc: record.doc || null,
      units: harness || arranged.measured ? "mm" : undefined,
      points: [...points.values()], sections, carried, bounds,
      routed: inside.filter(path => carried.has(path)),
      unrouted: inside.filter(path => !carried.has(path))};
  }
  // Domain filtering changes presentation only. The original graph and trace
  // index stay intact, so what is hidden is still connected and still counted.
  //
  // With no domain enabled the drawing keeps the objects the graph classifies
  // in neither domain: a design with its connections turned off is a design
  // whose hardware is still there, not an empty sheet.
  function projectConnectivity(idx, scope, domains) {
    const active = domainSet(domains), lens = symbolViewForDomains(active);
    const full = project(idx,scope);
    if (active.size === DOMAINS.length)
      return {...full, domains:active, boxes:attachSymbols(idx,full.boxes,lens), hidden:{boxes:0,edges:0}};
    const sockets = new Map();
    for (const [id,s] of full.sockets) {
      const nets = s.nets.filter(net=>active.has(idx.nets.get(net)?.domain));
      if (!nets.length) continue;
      sockets.set(id,{...s, nets, domain:idx.nets.get(nets[0])?.domain || s.domain,
        ports:s.ports.filter(port=>active.has(idx.ports.get(port)?.domain))});
    }
    const boxes = full.boxes.map(box=>({...box,sockets:box.sockets.map(s=>sockets.get(s.id)).filter(Boolean)})).filter(box=>{
      if (box.sockets.length) return true;
      if (box.boundary) return false;
      if (!box.instance) return false;
      const domains = instanceDomains(idx,box.instance.path);
      return !domains.length || domains.some(domain=>active.has(domain));
    });
    const edges = full.edges.filter(edge=>active.has(edge.domain) && sockets.has(edge.a) && sockets.has(edge.b));
    attachSymbols(idx,boxes,lens);
    return {boxes,sockets,edges,domains:active,
      hidden:{boxes:full.boxes.length-boxes.length,edges:full.edges.length-edges.length}};
  }
  // What a design opens on. Only an authored lens seeds the domains, and only
  // once: after that the toggles are the reader's, and entering a cabinet is
  // not an occasion to change what they asked to see.
  function initialDomains(idx, path) {
    const declared = shown(idx.instances.get(path)).lens;
    return Object.hasOwn(lenses, declared) ? domainsForLens(declared) : new Set(DOMAINS);
  }
  // Display swatches, not a core-assignment standard or inferred wire material.
  const wireSwatches = {BK:'#171717',WH:'#ffffff',BN:'#87502d',RD:'#d52b28',
    OG:'#ef831d',YE:'#f5d52b',GN:'#27823e',BU:'#2469d8',VT:'#8845ae',
    GY:'#969696',PK:'#ef91b4',TQ:'#35b8b0',SR:'#bfc3c7',SN:'#bfc3c7'};
  function wireColour(value) {
    if (typeof value !== 'string' || !value.trim()) return {colours:[],label:'Colour unspecified'};
    const code=value.trim().toUpperCase().replace(/[\s/+-]/g,'');
    const parts=code.match(/.{2}/g) || [];
    if (code.length % 2 || !parts.length || parts.length > 3 || parts.some(p=>!wireSwatches[p]))
      return {colours:[],label:`Unrecognized wire colour: ${value}`};
    return {colours:parts.map(p=>wireSwatches[p]),inks:parts.map(p=>`var(--wire-${p},${wireSwatches[p]})`),label:parts.join('/')};
  }
  // The colour a connection is drawn in: the insulation colour its one
  // conductor records. Several conductors are not one colour, and a net that
  // no conductor carries has none.
  function edgeColour(idx, edge) {
    if (edge.count > 1 || edge.conductors.length > 1)
      return {colours:[],label:'Multiple conductors — expand to inspect colours'};
    const colourOf = conductor => wireColour(conductor?.attributes?.colour);
    if (edge.conductors.length) return colourOf(idx.conductors.get(edge.conductors[0]));
    // A termination stub may inherit the colour of the one adjacent conductor
    // that records one, never an entire potential's colour or a colour across
    // a splice/terminal. A screen beside a drain records none.
    const adjacent=[...idx.conductors.values()].filter(one=>one.attributes?.colour !== undefined &&
      (edge.nets.includes(one.a.net) || edge.nets.includes(one.b.net)));
    return adjacent.length===1 ? colourOf(adjacent[0])
      : {colours:[],label:adjacent.length ? 'Multiple adjacent conductors' : 'Net connection — no conductor authored',logical:!adjacent.length};
  }
  return {kinds, key, records, within, stable, carries, IR_VERSION, index, netName, compare, union, search, project,
    DOMAINS, domainSet, boundariesOf, boundaryName, accessKind, mated, laidOut, exposedContacts, interconnect,
    symbolViewForDomains, initialDomains, projectConnectivity, identity, doc, sourceOf, presented, instanceDomains,
    paragraphs, changedKeys, conductors, conductorKind, circuitName, symbolFor, placeSymbol, anchorSide, views,
    portsOn, ioNets, subject, conditionText, statesOf, asBuilt, conditionalNets, findingInfo, findings, verdict, presentationSides, wireColour, edgeColour, loom, cableOf};
})();
if (typeof module !== "undefined") module.exports = PF;
