/* Graph operations shared by the offline viewer and its tests.
 *
 * The viewer reads a build as `pf build` writes it: the kernel's four
 * records, the types table, and the derived section. Nothing is reshaped on
 * the way in. What a drawing needs that no record states directly, such as
 * where a module is reached, is derived here from those records.
 */
const PF = (() => {
  const kinds = ["instances", "ports", "nets", "connections", "nodes"];
  const key = (kind, record) => kind === "instances" ? record.path : record.id;
  // The records of one kind in a build. Nodes are derived, so they are in
  // the derived section rather than beside the four records.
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
  // What each domain calls a port, a net and what builds a connection: the
  // standard library's one table, which the build puts beside the design. A
  // domain it does not name says port and net.
  const TABLE = typeof document !== "undefined"
    ? JSON.parse(document.getElementById("domains")?.textContent || "{}") : require("../std/domains.json");
  function words(domain) {
    const row = Object.hasOwn(TABLE, domain) ? TABLE[domain] : {};
    const name = String(domain || "");
    return {name: row.name || name.charAt(0).toUpperCase() + name.slice(1), port: row.port || "port",
      net: row.net || "net", built: row.built || null};
  }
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
        ({board:"PCB",cabinet:"Cabinet",harness:"Harness",rack:"Rack",strip:"Terminal strip",skid:"Skid",system:"System"}[assembly?.kind]) ||
        (instance?.kind === "module" ? "Module" : "Component"),
      purpose: textValue(shown(instance).purpose),
    };
  }
  // What a part is, in the words a circuit diagram writes beside its
  // symbol: the values its type names, `14.7 kΩ 1%`, else its part number.
  // A quantity is its number and unit, a percentage without the space.
  function valueOf(idx, instance) {
    const said = value => value && typeof value === "object" && "value" in value
      ? `${value.value}${value.unit === "%" ? "" : " "}${value.unit || ""}`.trim()
      : typeof value === "string" || typeof value === "number" ? String(value) : "";
    const names = idx.design.types?.[instance?.type]?.shown || [];
    const words = names.map(name => said(instance?.attributes?.[name])).filter(Boolean);
    return words.length ? words.join(" ") : textValue(aspects(instance).part?.mpn);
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
  // A symbol is a presentation of an instance that already exists. The
  // domain shown chooses which drawing applies, then the "default" drawing.
  function symbolFor(idx, instance, domain) {
    const views = shown(instance).symbol;
    if (!views) return null;
    const view = [domain, "default"].find(key => key && views[key]);
    if (!view) return null;
    const reference = views[view];
    return {view, name: reference.name, bindings: reference.anchors || {}, def: symbolDef(idx.design, instance, reference)};
  }
  // Every port reaches an anchor or the symbol is not used: a drawing that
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
  // Each box takes the drawing of the one domain its sheet shows: a part in
  // both domains is drawn with that domain's art and never the other's.
  function attachSymbols(idx, boxes, domain) {
    for (const box of boxes) box.symbol = box.boundary || box.junction || box.cable || box.interruption ? null
      : placeSymbol(symbolFor(idx, box.instance, domain), box.sockets);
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
      // A cable is read from end a to end b: its conductors enter on the left.
      if (box.cable) {
        for (const socket of box.sockets) sides.set(socket.id, socket.end === "b" ? "EAST" : "WEST");
        continue;
      }
      if (box.symbol?.drawn) {
        for (const socket of box.sockets) {
          const [x,y] = box.symbol.def.anchors[box.symbol.anchors.get(socket.id)];
          sides.set(socket.id,anchorSide(box.symbol.def,x,y));
        }
      } else if (box.instance && !box.boundary && aspects(box.instance).assembly?.kind !== "harness") {
        // A harness's sides follow its connectors, which the drawing
        // arranges; no side of it is fixed here.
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
  const IR_VERSION = 3;
  // Path data is drawing geometry, never markup: only path commands and
  // numbers are accepted, so a symbol cannot carry anything else onto the
  // page. The kernel stores geometry unread, so this is where it is checked.
  const pathData = d => typeof d === "string" && d.length > 0 && d.length <= 2000 &&
    /^[Mm][MmLlHhVvCcSsQqTtAaZz0-9.,+\-eE ]*$/.test(d);
  // A fill is a name, or a colour of its own (an LED's light) and nothing
  // else; a symbol's words are plain text at a point, which the drawing
  // writes as text and never as markup.
  const fillOk = fill => fill === undefined || ["none", "surface", "ink"].includes(fill) || /^#[0-9a-f]{6}$/.test(fill);
  const wordOk = word => !!word && typeof word.text === "string" && word.text.length > 0 && word.text.length <= 64 &&
    Array.isArray(word.at) && word.at.length === 2 && word.at.every(Number.isFinite) && Number.isFinite(word.size);
  const drawable = def => !!def && Array.isArray(def.draw) && def.draw.length > 0 &&
    def.draw.every(stroke => pathData(stroke?.d) && fillOk(stroke.fill)) &&
    (def.text === undefined || (Array.isArray(def.text) && def.text.every(wordOk)));
  // An io is recorded flat: `x10.loop_p` and `rtd[0].p` each name one net,
  // and the io they belong to is the name before the first `.` or `[`. A
  // drawing shows one lead per net and groups leads under their io.
  const ioField = name => name.split(/[.[]/)[0];
  const ioNets = (instance, field) => Object.entries(instance?.io || {})
    .filter(([name]) => field === undefined || ioField(name) === field).map(([, net]) => net);
  // A connection's ends as written, where a build carries no derived record
  // of them: a port end lands on that port, any other end on nothing known.
  const written = one => ({id: one.id, owner: one.owner, designator: one.designator || null, by: one.by,
    cable: one.cable || null, attributes: one.attributes || {},
    ...Object.fromEntries(["a", "b"].map(end => [end, {name: end, at: one[end], net: one.net,
      lands: one[end]?.port ? [one[end].port] : []}]))});
  // What a connection is called: its designator, or else the name the sheet
  // gave it, which is the end of its id.
  const connectionName = (idx, id) => idx.conductors.get(id)?.designator || idx.connections.get(id)?.designator ||
    String(id).slice(String(id).lastIndexOf("connection:") + "connection:".length);
  // What is built by a connection, in the words its line and its row use: a
  // conductor by its designator and colour, a pipe by its designator and
  // size, and two ports that touch as mated.
  function connectionLabel(idx, id) {
    const one = idx.conductors.get(id) || idx.connections.get(id);
    if (!one) return String(id);
    if (one.by === "mate") return "mated";
    const attributes = one.attributes || {};
    const colour = wireColour(attributes.colour);
    const size = one.by === "pipe" ? sizeOf(attributes) : colour.colours.length ? colour.label : "";
    return [connectionName(idx, id), size].filter(Boolean).join(" · ");
  }
  // What a line on a drawing says: the connection's designator, since the
  // line is already drawn in its conductor's colour; a pipe adds its size,
  // which no line shows; two ports that touch are mated.
  function lineLabel(idx, id) {
    const one = idx.conductors.get(id) || idx.connections.get(id);
    if (!one || one.by !== "conductor") return connectionLabel(idx, id);
    return connectionName(idx, id);
  }
  // A pipe's size as its sheet states it: a nominal diameter, else an
  // outside diameter.
  function sizeOf(attributes) {
    const value = attributes.dn ?? attributes.size ?? attributes.od;
    if (value?.unit === "DN") return `DN ${value.value}`;
    if (value && typeof value === "object" && "value" in value) return `${value.value} ${value.unit || ""}`.trim();
    return typeof value === "string" || typeof value === "number" ? String(value) : "";
  }
  // The word for what a connection is: two ports that touch are a mate, and
  // anything else is what its domain calls what builds a connection.
  function connectionKind(one, idx = null) {
    if (one?.by === "mate") return "Mate";
    const domain = idx?.nets.get(idx.connections.get(one?.id)?.net || one?.net)?.domain || DOMAIN_OF[one?.by];
    const word = words(domain).built || "connection";
    return word.charAt(0).toUpperCase() + word.slice(1);
  }
  // Where a build says nothing else, what builds a connection says its domain.
  const DOMAIN_OF = {conductor: "electrical", pipe: "fluidic"};
  // Where a module's io is reached, as the drawings read it: one access per
  // io, with a port per field. The kernel derives the ports on each side
  // of a boundary; what kind of place that is follows from what the ports
  // belong to. Ports of a mating housing are a connector, fields a
  // connection of the module ends on are leads, anything else is an entry.
  // An io nothing outside lands on is still a way in, with nothing on it yet.
  function accessOf(design, derived, byPath) {
    const portOf = new Map(design.ports.map(port => [port.id, port]));
    const components = design.instances.filter(i => i.kind === "component");
    // The io fields a connection's end names: a flying lead leaves its
    // module there.
    const leads = new Set((design.connections || []).flatMap(one => ["a", "b"]
      .filter(end => one[end]?.io).map(end => `${one.owner}#${one[end].io}`)));
    const groups = new Map();
    for (const boundary of derived.boundaries || []) {
      const split = boundary.field.search(/[.[]/);
      const io = split < 0 ? boundary.field : boundary.field.slice(0, split);
      const field = split < 0 ? boundary.field : boundary.field.slice(split).replace(/^\./, "");
      const id = `${boundary.module}#${io}`;
      if (!groups.has(id)) groups.set(id, {scope: boundary.module, io, fields: []});
      groups.get(id).fields.push({...boundary, field, full: boundary.field});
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
    const all = new Map(), access = [];
    // Deepest first: a scope reached through one of its children is reached
    // the way that child is.
    const depth = group => group.scope.split("/").length;
    for (const group of [...groups.values()].sort((a, b) => depth(b) - depth(a))) {
      const chosen = group.fields.map(one => {
        const ports = one.inside.map(id => portOf.get(id)).filter(Boolean);
        return {one, port: ports[0] || null};
      });
      const reached = chosen.filter(({port}) => port);
      const every = test => reached.length > 0 && reached.every(({port}) => test(port));
      const first = reached[0]?.port;
      // The child of this scope that holds every reached port, and how that
      // child is itself reached there.
      const child = first && [...all.values()].find(one => byPath.get(one.scope)?.parent === group.scope &&
        reached.every(({port}) => one.ports.some(entry => entry.port === port.id)));
      const own = group.fields.every(one => leads.has(`${group.scope}#${one.full}`)) ? "leads"
        : every(port => !!byPath.get(port.instance)?.aspects?.mating) ? "connector"
        : said(group.scope) || (reached.length ? "entry" : "interface");
      const kind = child ? (child.kind === "connector" ? "connector" : child.kind === "leads" ? "leads" : "entry") : own;
      // A connector is reached at its housing: the component, or the module
      // that is nothing but that housing. An assembly is never only a housing.
      const housing = () => {
        const others = components.filter(i => within(i.path, group.scope) && i.path !== first.instance);
        return others.length || byPath.get(group.scope)?.aspects?.assembly ? first.instance : group.scope;
      };
      const endpoint = child ? (child.kind === "connector" ? child.endpoint : {instance: child.scope, name: child.io})
        : own === "connector" ? {instance: housing(), name: side(first.name)}
        : {instance: group.scope, name: group.io};
      const label = port => port.name.slice(port.name.lastIndexOf(".") + 1);
      const record = {
        id: `boundary:${group.scope}#${group.io}@${endpoint.instance}:${endpoint.name}~${kind}`,
        scope: group.scope, io: group.io, kind, endpoint, termination: child ? child.termination : own,
        owners: [...new Set(reached.map(({port}) => port.instance))].sort(),
        ports: chosen.map(({one, port}) => ({
          ...(port ? {label: label(port)} : {}), field: one.field, net: one.net,
          ...(port ? {port: port.id, instance: port.instance} : {}), wired: one.outside.length > 0})),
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
    // A component's own nets join its ports: a terminal's two clamping
    // points, a splice's every lead, a connector's back and face. Each joins
    // the nets those ports are on, in the order the net lists them.
    const portNet = new Map(design.ports.map(port => [port.id, port.net]));
    result.joins = new Map(design.nets.filter(net => result.instances.get(net.owner)?.kind === "component")
      .map(net => [net.id, (net.ports || []).map(port => portNet.get(port))]));
    result.joined = new Set(design.nets.flatMap(net => result.joins.has(net.id) ? net.ports || [] : []));
    // Every connection with both ends resolved, as the build derived it:
    // the ports each end lands on, which a flying lead's end finds outside
    // its owner. A build without the derived record reads the ends as
    // written.
    result.conductors = new Map(records(design, "connections").map(one => [one.id, written(one)]));
    for (const one of derived.conductors || []) result.conductors.set(one.id, one);
    // The connections at each port, on each net and in each cable, read from
    // the connections themselves: no far end is ever found by walking nets.
    // Whether a port is joined by mounting rather than by a connection: its
    // type names it a construction port.
    result.mounted = port => (design.types?.[result.instances.get(port.instance)?.type]?.construction || []).includes(port.name);
    result.atPort = new Map(), result.netConnections = new Map(), result.cables = new Map();
    const add = (map, key, value) => { if (!map.has(key)) map.set(key, []); map.get(key).push(value); };
    for (const one of result.conductors.values()) {
      for (const [end, other] of [["a", "b"], ["b", "a"]])
        for (const port of one[end]?.lands || []) add(result.atPort, port, {id: one.id, end, other});
      add(result.netConnections, result.connections.get(one.id)?.net || one.a?.net, one.id);
      if (one.cable) add(result.cables, one.cable, one.id);
    }
    // A harness's formboard and an assembly's arrangement, by the assembly.
    result.harnesses = new Map((derived.harnesses || []).map(one => [one.assembly, one]));
    // Each system's top level as pf-system derived it: its bodies, its parts,
    // and where every run between them lands. The viewer draws it and
    // decides none of it.
    result.systems = new Map((derived.systems || []).map(one => [one.assembly, one]));
    result.arrangements = new Map((derived.arrangements || []).map(one => [one.assembly, one]));
    // A rack is drawn as a cabinet's plate is, its elevations and plates
    // side by side on one sheet.
    for (const rack of derived.racks || []) result.arrangements.set(rack.assembly, rackSheet(rack));
    // A board's layout as pf-board read it back, and the scene of anything
    // that has one, by the assembly. The viewer draws them and derives no
    // copper of its own: every pad, track and solid already names its node
    // and every footprint and part its instance.
    result.boards = new Map((derived.boards || []).map(one => [one.assembly, one]));
    result.scenes = new Map((derived.scenes || []).map(one => [one.assembly, one]));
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
    // Each module's io nets by the name that field has there. A net given
    // at several fields has no one name there, and keeps its owner's.
    result.ioFields = new Map(design.instances.map(instance => {
      const names = new Map(), several = new Set();
      for (const [name, net] of Object.entries(instance.io || {})) {
        if (names.has(net)) several.add(net); else names.set(net, name);
      }
      for (const net of several) names.delete(net);
      return [instance.path, names];
    }));
    result.mates = derived.mates || [];
    // The two ports each mate puts face to face, both ways.
    result.matedTo = new Map();
    for (const mate of result.mates) for (const [a, b] of mate.pairs || []) {
      result.matedTo.set(a, b); result.matedTo.set(b, a);
    }
    result.findings = derived.findings || [];
    result.diagnostics = derived.diagnostics || [];
    // Signals and channels as the build derived them, and what each pin and
    // connection carries: a port's or a connection's id to the signal and
    // the field of it. What carries nothing is absent.
    result.signals = new Map((derived.signals || []).map(one => [one.id, one]));
    result.channels = new Map((derived.channels || []).map(one => [one.id, one]));
    result.carried = new Map(Object.entries(derived.carried || {}));
    // The signals with a field on each node, in the build's order.
    result.nodeSignals = new Map();
    for (const signal of result.signals.values()) for (const {node} of signal.fields || []) {
      const on = result.nodeSignals.get(node) || [];
      if (!on.includes(signal.id)) on.push(signal.id);
      result.nodeSignals.set(node, on);
    }
    return result;
  }
  // What a port or a connection carries, `{signal, field}`, with the
  // signal's record; null where it carries nothing.
  function carriedBy(idx, id) {
    const one = idx.carried?.get(id), signal = one && idx.signals.get(one.signal);
    return signal ? {signal, field: one.field} : null;
  }
  // The signals with a field on the node a net is on, each with the field
  // (or fields) it has there.
  function signalsOnNode(idx, net) {
    const node = idx.netNode.get(net)?.id;
    return (idx.nodeSignals?.get(node) || []).map(id => idx.signals.get(id)).map(signal => ({signal,
      field: signal.fields.filter(one => one.node === node).map(one => one.field).join(" · ")}));
  }
  // Everything that carries a signal, any field of it: its ports and its
  // connections, and the nets whose every port carries it. A net with one
  // port that does not, a rail with every return on it, is not the
  // signal's.
  function signalMembers(idx, id) {
    const ports = new Set(), connections = new Set(), nets = new Set();
    for (const [what, one] of idx.carried || []) {
      if (one.signal !== id) continue;
      if (idx.ports.has(what)) ports.add(what);
      else if (idx.connections.has(what)) connections.add(what);
    }
    const touched = new Set([...[...ports].map(port => idx.ports.get(port).net),
      ...[...connections].map(one => idx.connections.get(one).net)].filter(Boolean));
    for (const net of touched) {
      const on = idx.design.ports.filter(port => port.net === net);
      if (on.length && on.every(port => ports.has(port.id))) nets.add(net);
    }
    return {ports, connections, nets};
  }
  // The channels a part states, or those of everything in a module, its
  // own among them, in the build's order.
  const channelsIn = (idx, path) => [...(idx.channels?.values() || [])].filter(one => within(one.instance, path));
  // The nodes being followed, by id: the node of every net the shell
  // highlights. A board's copper and a scene's solids name nodes, so this is
  // how they are lit with the trace the schematic draws.
  function followedNodes(idx, highlight) {
    const nodes = new Set();
    for (const net of highlight.nets) { const node = idx.netNode.get(net); if (node) nodes.add(node.id); }
    return nodes;
  }
  // The net a node is followed by: the one its id names, else its first.
  function netOfNode(idx, node) {
    const record = idx.nodes.get(node);
    if (!record) return null;
    const own = node.replace(/^node:/, "");
    return record.nets.includes(own) ? own : record.nets[0] || null;
  }
  // A rack as one sheet, in mm, as a cabinet's arrangement is drawn: its
  // front elevation, its rear elevation as seen from the rear, then its
  // sides and its door, side by side. The build placed everything in the
  // rack's frame (x across the opening, y up from U1, z back); this only
  // lays those views out next to each other. Each plate keeps its own
  // coordinates, moved to where its view puts its top left corner, so its
  // rails, ducts, parts and the wires routed on it are the build's.
  // The EIA-310 sizes are pf-cabinet's: a unit, the opening between the
  // posts, a panel across its ears, and how far outside the opening each
  // post's holes are.
  const RACK_U = 44.45, OPENING = 450, PANEL_WIDTH = 482.6, POST = 7.55, POST_WIDTH = 16, SHEET_GAP = 260;
  function rackSheet(rack) {
    const H = rack.units * RACK_U;
    const sheets = [], rails = {}, ducts = {}, items = [], placed = {}, estimates = [], units = [];
    let x = 0;
    const view = (id, title, width, top = 0, height = H, posts = false) => {
      const sheet = {id, title, x, y: top, width, height, ...(posts ? {units: rack.units, unit: RACK_U, post: POST, postWidth: POST_WIDTH} : {})};
      sheets.push(sheet);
      x += width + SHEET_GAP;
      return sheet;
    };
    const front = view("front", "Front", OPENING, 0, H, true);
    const rear = (rack.elevation || []).some(unit => unit.side === "rear") ||
      Object.keys(rack.plates || {}).some(id => id.startsWith("rear-")) ? view("rear", "Rear, seen from the rear", OPENING, 0, H, true) : null;
    // A side or the door is its plate, centred on the units as the build
    // centred it.
    const plateViews = {};
    for (const [id, title] of [["left", "Left side, seen from outside"], ["right", "Right side, seen from outside"], ["door", "Door, its inside"]]) {
      const plate = rack.plates?.[id];
      if (!plate?.arrangement?.panel) continue;
      plateViews[id] = view(id, title, plate.arrangement.panel.width, H - plate.frame.origin[1], plate.arrangement.panel.height);
    }
    // Where a point of the rack is drawn in a view of its posts.
    const onSide = side => side === "rear" ? rear : front;
    const toView = (sheet, p) => sheet.id === "rear" ? [sheet.x + OPENING - p[0], H - p[1]] : [sheet.x + p[0], H - p[1]];
    // Each plate: its own coordinates, moved to where its top left corner
    // is drawn.
    for (const [id, plate] of Object.entries(rack.plates || {})) {
      const arranged = plate.arrangement, frame = plate.frame;
      const sheet = plateViews[id] || onSide(id.startsWith("rear-") ? "rear" : "front");
      if (!sheet) continue;
      const [ox, oy] = plateViews[id] ? [sheet.x, sheet.y] : toView(sheet, frame.origin);
      const at = ([px, py]) => [ox + px, oy + py];
      if (arranged.panel && !plateViews[id])
        units.push({id: `${id}:plate`, plate: id, at: at([arranged.panel.width / 2, arranged.panel.height / 2]),
          width: arranged.panel.width, height: arranged.panel.height, kind: "plate"});
      for (const [rid, rail] of Object.entries(arranged.rails || {})) rails[rid] = {...rail, at: at(rail.at)};
      for (const [did, duct] of Object.entries(arranged.ducts || {})) ducts[did] = {...duct, from: at(duct.from), to: at(duct.to)};
      for (const item of arranged.items || []) items.push({...item, at: at(item.at)});
      for (const [path, one] of Object.entries(arranged.placed || {})) placed[path] = {...one, at: at(one.at)};
      for (const one of arranged.estimates || []) estimates.push({...one, route: (one.route || []).map(at)});
    }
    // Each unit on the posts, from its lowest unit up: its outline across
    // its ears, and the component it is, where it is one.
    for (const unit of rack.elevation || []) {
      const sheet = onSide(unit.side);
      const bottom = (unit.at - 1) * RACK_U, tall = unit.units * RACK_U;
      const [cx, cy] = toView(sheet, [OPENING / 2, bottom + tall / 2]);
      units.push({id: unit.id, at: [cx, cy], width: PANEL_WIDTH, height: tall, part: unit.part, instance: unit.instance,
        label: unit.units > 1 ? `U${unit.at}–U${unit.at + unit.units - 1}` : `U${unit.at}`, kind: "unit"});
      if (unit.instance) {
        const width = Math.min(unit.part?.width?.value || PANEL_WIDTH, PANEL_WIDTH);
        const height = unit.part?.height?.value || tall - 0.79;
        placed[unit.instance] = {at: [cx, cy], width, height};
      }
    }
    // What stands on each shelf, seen from the side its shelf is on.
    for (const [id, shelf] of Object.entries(rack.shelves || {})) {
      const sheet = onSide(id.startsWith("rear-") ? "rear" : "front");
      for (const part of (shelf.stacks || []).flatMap(stack => stack.parts || []))
        placed[part.path] = {at: toView(sheet, part.at), width: part.size?.[0] ?? null, height: part.size?.[1] ?? null, shelf: id};
    }
    return {assembly: rack.assembly, rack: true, panel: null, sheets, units, rails, ducts, items, placed, estimates,
      unplaced: rack.unplaced || [], absent: rack.absent || [], source: "Elevation stated on the sheet"};
  }

  // The front view the build projected for a solid, a part type's or a
  // library part's: the one of its file seen in the same frame.
  function solidView(design, solid) {
    if (!solid?.file) return null;
    const mm = v => typeof v === "object" && v ? v.value : v;
    const same = (a, b) => Array.isArray(a) && Array.isArray(b) && a.length === 3 && b.length === 3 &&
      a.every((v, k) => Math.abs(mm(v) - mm(b[k])) < 1e-9);
    return (design.layouts?.views?.[solid.file] || [])
      .find(one => same(one.right, solid.right) && same(one.up, solid.up) && same(one.origin, solid.origin) &&
        (one.detail || "calm") === (solid.detail || "calm"))?.view || null;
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
  // The ports an access actually exposes, in the group's own order. The
  // others stay in `ports`: a connector does not lose a pin by not using it.
  const exposedPorts = access => access.ports.filter(entry => entry.field !== undefined && entry.field !== null);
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
  // Resolve references by their indexes. Encoded IDs are opaque, including
  // local layout IDs.
  function subject(idx, ref) {
    if (typeof ref === "string") {
      // An end of a connection, `<connection>#a`, is about that connection.
      const end = ref.match(/^(.*)#[ab]$/);
      if (end && idx.connections.has(end[1])) ref = end[1];
      const kind = kinds.find(kind => idx[kind].has(ref));
      ref = {kind, id:ref};
    }
    const {kind, id, scope} = ref;
    let record = idx[kind]?.get(id), owners = [], nets = [];
    if (kind === "instances" && record) {
      owners = [id];
      nets = idx.design.ports.filter(p => within(p.instance,id)).map(p => p.net);
    } else if (kind === "ports" && record) { owners=[record.instance]; nets=[record.net]; }
    else if (kind === "connections" && record) {
      const one = idx.conductors.get(id);
      owners = [record.owner, ...["a", "b"].flatMap(end => (one?.[end]?.lands || []).map(port => idx.ports.get(port)?.instance))]
        .filter(Boolean);
      nets = [record.net];
    }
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
    // A connection a finding covers is in the module that owns it.
    const covered = (finding.coverage?.length ? finding.coverage : subjects.flatMap(one=>one.owners))
      .map(path=>idx.connections.get(path)?.owner || path);
    const coverage = [...new Set(covered)].filter(path=>idx.instances.has(path)).sort();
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
        conductors: merge(was.conductors, now.conductors, one => one.id),
        harnesses: merge(was.harnesses, now.harnesses, one => one.assembly),
        systems: merge(was.systems, now.systems, one => one.assembly),
        arrangements: merge(was.arrangements, now.arrangements, one => one.assembly),
        racks: merge(was.racks, now.racks, one => one.assembly),
        mates: merge(was.mates, now.mates, one => one.id)}};
    for (const kind of ["instances", "ports", "nets", "connections"])
      result[kind] = merge(before?.[kind], after[kind], one => key(kind, one));
    // Boundary access is resolved within one build and never across two, so
    // the union keeps whole resolved answers rather than merging their parts.
    // A removed connector keeps its own old ports instead of borrowing the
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
  // Instances by name, tag, part number or what they are; the nets a sheet
  // stated or a connection implies, by name; and connections by designator.
  // A part's own nets are found through the part.
  function search(idx, query) {
    const q = query.trim().toLowerCase();
    if (!q) return [];
    const has = (...values) => values.some(v => String(v || "").toLowerCase().includes(q));
    return [
      ...idx.design.instances.filter(i => has(i.path, i.attributes?.tag, aspects(i).part?.mpn, identity(i).type, identity(i).purpose))
        .map(i => ({kind: "instances", id: i.path})),
      ...idx.design.nets.filter(n => !idx.joins.has(n.id) && has(n.name, n.id)).map(n => ({kind: "nets", id: n.id})),
      ...records(idx.design, "connections").filter(c => c.by !== "mate" && has(connectionName(idx, c.id), c.id))
        .map(c => ({kind: "connections", id: c.id})),
    ];
  }
  // Leads are the finest physical granularity a drawing can show: one port
  // carrying one net, named as the io records it. A net the module was given
  // at several fields is one lead still, one place to land: it is drawn under
  // the first field and called what its owner calls it, since the module has
  // no one name for it.
  const ioLeads = (idx, instance) => {
    const fields = new Map();
    for (const [name, net] of Object.entries(instance?.io || {})) {
      if (!fields.has(net)) fields.set(net, []);
      fields.get(net).push(name);
    }
    return [...fields].map(([net, names]) => ({name: names[0], names, net, field: ioField(names[0]),
      ...(names.length > 1 ? {shown: idx.nets.get(net)?.name || names[0]} : {})}));
  };
  const localName = path => String(path).split("/").at(-1);
  // The circuit a conductor belongs to: the field both of its ends agree on,
  // so `back.rtd1_p` meeting `a.rtd1_p` reads as `rtd1_p`. Ends that disagree
  // fall back to the net's own name rather than inventing a shared circuit.
  // Ends naming the same field in full keep it whole, so the cabinet's
  // `analog.c1` and `actuators.c1` stay two circuits on the overview.
  function circuitName(idx, ends, nets, scope) {
    if (ends[0] && String(ends[0]) === String(ends[1])) return String(ends[0]);
    const [a, b] = ends.map(name => String(name).split(".").at(-1));
    if (a && a === b) return a;
    return netName(idx, nets[0], scope).replace(/^io\./, "");
  }
  // What a net is called where it is being read. A net a module was handed,
  // or had made for its io, is inside that module the io field it is:
  // `x10.loop_p` in the cabinet, whatever its owner calls it one level up.
  function netName(idx, net, scope) {
    return (scope && idx.ioFields?.get(scope)?.get(net)) || idx.nets.get(net)?.name || net;
  }
  // A cable is a part with no ports of its own: its conductors are
  // connections that name it. It is bought, cut and pulled as one piece, and
  // runs between places without being one, so no drawing draws it as a box
  // and it has no layout of its own to open.
  const carries = (idx, path) => idx.cables.has(path);
  // The net a connection builds.
  const netOf = (idx, one) => idx.connections.get(one.id)?.net || one.a?.net || one.b?.net;
  // Ports joined without a connection, as the open check joins them: through
  // a part's own net, or through a net whose every port is joined by mounting
  // (a bridge pushed into a terminal, a rail foot), which its type names as
  // a construction port. Each port maps to the first port of its group.
  const grouped = new WeakMap(), byNets = new WeakMap();
  function portsByNet(idx) {
    if (!byNets.has(idx)) {
      const map = new Map();
      for (const port of idx.design.ports) { if (!map.has(port.net)) map.set(port.net, []); map.get(port.net).push(port); }
      byNets.set(idx, map);
    }
    return byNets.get(idx);
  }
  function groups(idx) {
    if (grouped.has(idx)) return grouped.get(idx);
    const root = new Map(idx.design.ports.map(port => [port.id, port.id]));
    const find = id => { while (root.get(id) !== id) id = root.get(id); return id; };
    const join = (a, b) => { const x = find(a), y = find(b); if (x !== y) root.set(x < y ? y : x, x < y ? x : y); };
    for (const [id] of idx.joins) {
      const [first, ...others] = (idx.nets.get(id).ports || []).filter(port => root.has(port));
      for (const port of others) join(first, port);
    }
    for (const ports of portsByNet(idx).values())
      if (ports.length > 1 && ports.every(port => idx.mounted(port))) for (const port of ports.slice(1)) join(ports[0].id, port.id);
    const result = new Map([...root.keys()].map(id => [id, find(id)]));
    grouped.set(idx, result);
    return result;
  }
  // What one place made of several ports is called: one name, the range of
  // its markings where they are numbered in a run (1–4), else the first and
  // last (A1…A3), since a list of names reads as several places.
  function placeName(names) {
    const numbers = names.map(Number);
    const run = numbers.every(Number.isInteger) && numbers.every((n, i) => !i || n === numbers[i - 1] + 1);
    return run ? `${names[0]}–${names.at(-1)}` : `${names[0]}…${names.at(-1)}`;
  }
  // The places a line can end on a part: one per port, except that ports
  // joined inside the part and on the same net are one place, whichever
  // parameter put them on it. `p = fused` and `p1 = fused, p2 = fused` are
  // the same design and draw the same.
  //
  // A place that exists only to be mounted, a jumper slot or a rail foot, is
  // drawn only where mounting joins it to another part: an empty jumper
  // slot is not a place anything is connected.
  function componentLeads(idx, path) {
    const inside = new Map();
    for (const [id] of idx.joins) if (idx.nets.get(id).owner === path)
      for (const port of idx.nets.get(id).ports || []) if (!inside.has(port)) inside.set(port, id);
    const leads = new Map();
    const alone = port => !(portsByNet(idx).get(port.net) || []).some(other => other.instance !== port.instance) &&
      !idx.atPort.has(port.id);
    for (const port of idx.instancePorts.get(path) || []) {
      if (idx.mounted(port) && alone(port)) continue;
      const key = inside.has(port.id) ? `${inside.get(port.id)}|${port.net}` : port.id;
      if (!leads.has(key)) leads.set(key, {box: path, name: port.name, field: port.name, net: port.net, ports: []});
      leads.get(key).ports.push(port.id);
    }
    return [...leads.values()];
  }
  // One sheet of a scope: its children as boxes, and one line per
  // connection between them, labelled with what is built. Where no
  // connection joins the ports of a net here, the net itself is drawn: a
  // line from one piece of it to each other piece. A cable is no box; its
  // conductors are the lines.
  // Whether a module is drawn open on its parent's sheet: a frame with its
  // children inside, rather than a closed box to enter. Its sheet states the
  // default, `Presentation(draw = FRAME)`; the reader may open or close
  // one box, which `opened` says, and nothing is written back. An assembly
  // is a body of its own and is drawn closed unless the reader opens it.
  // A module from a library, whose sheet a named library or the standard
  // library defines (`@hardware/...`): the lowest building block. The tree
  // and the drawings keep it closed, and its inside is in the Library view.
  const fromLibrary = instance => instance?.kind === "module" && String(instance.type || "").startsWith("@");
  function drawnOpen(idx, path, opened) {
    const instance = idx.instances.get(path);
    if (instance?.kind !== "module" || fromLibrary(instance)) return false;
    return opened?.has(path) ? opened.get(path) : !aspects(instance).assembly && shown(instance).draw === "frame";
  }
  function project(idx, scope, opened) {
    // What stands on this sheet: the scope's children, and the children of
    // every module drawn open, inside its frame.
    const frames = [], children = [], frameOf = new Map();
    const stand = (parent, frame) => {
      for (const one of idx.design.instances.filter(i => i.parent === parent && !carries(idx, i.path))) {
        if (drawnOpen(idx, one.path, opened)) {
          frames.push({id: one.path, instance: one, frame});
          stand(one.path, one.path);
        } else { children.push(one); frameOf.set(one.path, frame); }
      }
    };
    stand(scope, null);
    const framed = new Set(frames.map(frame => frame.id));
    // A sheet's functions frame its parts wherever the sheet is drawn: on
    // its own sheet, and inside its frame where it is drawn open. A part
    // stands in its function's frame, and a module drawn open in one is
    // framed by it.
    const inFunction = new Map();
    for (const host of [scope, ...framed]) (aspects(idx.instances.get(host)).functions || []).forEach((one, n) => {
      const id = `function:${host}#${n}`;
      frames.push({id, function: {name: one.name, doc: one.doc || null, host, parts: one.parts || []},
        frame: host === scope ? null : host});
      for (const part of one.parts || []) inFunction.set(part, id);
    });
    for (const frame of frames) if (inFunction.has(frame.id)) frame.frame = inFunction.get(frame.id);
    for (const [part, id] of inFunction) if (frameOf.has(part)) frameOf.set(part, id);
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
    // A part its type draws as a connection, a tee, is no box: its ports
    // meet at one point, as lines do, and it carries no name.
    const boxes = children.map(instance => ({id: instance.path, instance, sockets: [], frame: frameOf.get(instance.path),
      ...(instance.kind === "component" && shown(instance).draw === "connection" ? {junction: true} : {})}));
    boxes.unshift(...boundaries);
    const byId = new Map(boxes.map(box => [box.id, box]));
    const leads = [];
    for (const box of boxes) {
      if (box.boundary) leads.push(...boundaryLeads.filter(lead => lead.box === box.id));
      else if (box.instance.kind === "component") leads.push(...componentLeads(idx, box.id));
      else leads.push(...ioLeads(idx, box.instance).map(lead => ({...lead, box: box.id})));
    }
    // A retained module may have lost io fields in a comparison. Preserve those
    // ports using actual cross-boundary net memberships.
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
    const leadOf = new Map(leads.flatMap(lead => (lead.ports || []).map(port => [port, lead])));
    const inBox = (box, net) => (byNet.get(net) || []).find(lead => lead.box === box) || null;
    // Where an end of a connection is drawn on this sheet: on the place of the
    // box its port is in; for an end on its owner's io, on that io; at the
    // sheet's edge where it leaves the sheet; and where it ends free, at a
    // point of its own beside its owner.
    // A flying lead that leaves a box here at its io and lands in another
    // joins the two: the box's io is where it leaves.
    const exits = [];
    function place(one, end, built) {
      const at = one[end] || {}, ports = at.lands?.length ? at.lands : at.at?.port ? [at.at.port] : [];
      // An end at an io field is on the net that field names, which is the
      // conductor's own unless a net of the owner joins fields inside it.
      const net = at.at?.io ? idx.instances.get(one.owner)?.io?.[at.at.io] || built : built;
      for (const port of ports) {
        const box = owner.get(idx.ports.get(port)?.instance);
        if (!box) continue;
        const lead = leadOf.get(port) || inBox(box, net), from = owner.get(one.owner);
        if (at.at?.io && from && from !== box && inBox(from, net)) exits.push([inBox(from, net), lead]);
        return lead;
      }
      const io = at.at?.io;
      if (io && one.owner === scope && !ports.length) return boundaryLeads.find(lead => lead.names.includes(io)) || null;
      if (io && owner.has(one.owner) && !ports.length) return inBox(owner.get(one.owner), net);
      // A conductor that comes from beyond the sheet enters at its edge: on
      // its own net, or on the net its other end's io field names, where a
      // net of its owner joins the two sides.
      const far = one[end === "a" ? "b" : "a"]?.at?.io, farNet = far ? idx.instances.get(one.owner)?.io?.[far] : null;
      if (ports.length || io) return boundaryLeads.find(lead => lead.net === net)
        || (farNet && boundaryLeads.find(lead => lead.net === farNet)) || null;
      if (one.owner === scope || framed.has(one.owner)) {
        const box = {id: `junction:${one.id}#${end}`, junction: true, sockets: [], frame: framed.has(one.owner) ? one.owner : null};
        boxes.push(box); byId.set(box.id, box);
        return {box: box.id, name: "free", field: "free", net};
      }
      return owner.has(one.owner) ? {box: owner.get(one.owner), inside: true} : null;
    }
    const runs = [], through = [];
    // A cable is one box its conductors pass through: in on one side, out on
    // the other, one row each in the cable's order. It groups and never
    // bundles: each conductor is still its own line.
    function cableBox(path) {
      const id = `cable:${path}`;
      if (!byId.has(id)) {
        const box = {id, instance: idx.instances.get(path), cable: path, sockets: [], rows: cableRows(idx, path)};
        boxes.push(box); byId.set(id, box);
      }
      return byId.get(id);
    }
    for (const one of idx.conductors.values()) {
      const net = netOf(idx, one);
      // A cable is a box on the sheet it is on: inside a junction box its
      // leads arrive, and the cable stays outside. One inside a box drawn
      // closed here, a harness's own cable, is that box's: its conductors
      // leave the box as lines, and the cable is drawn where it is, inside.
      if (one.cable && within(one.cable, scope) && one.cable !== scope && !owner.has(one.cable)) {
        // A free end has no line on its side; the box is the other end of
        // each line that is drawn.
        const free = end => one[end]?.at === "free";
        const [a, b] = ["a", "b"].map(end => free(end) ? "free" : place(one, end, net));
        if (!a || !b || a.inside || b.inside || (a === "free" && b === "free")) continue;
        if (a !== "free" && b !== "free" && a.box === b.box && byId.get(a.box)?.instance?.kind !== "component") continue;
        const box = cableBox(one.cable), row = box.rows.find(r => r.id === one.id) ||
          {id: one.id, name: rowName(idx, one)};
        const [inA, outB] = ["a", "b"].map(end => ({box: box.id, name: `${row.name}#${end}`, field: row.name,
          net, ports: [], row: row.name, end, conductor: one.id}));
        through.push([inA, outB]);
        if (a !== "free") runs.push({a, b: inA, nets: [net], connection: one.id, cable: one.cable});
        if (b !== "free") runs.push({a: outB, b, nets: [net], connection: one.id, cable: one.cable});
        continue;
      }
      const [a, b] = ["a", "b"].map(end => place(one, end, net));
      if (!a || !b || a.inside || b.inside) continue;
      // A connection inside one box is that box's, and one outside the sheet
      // at both ends is not on it.
      if (a.box === b.box && (a === b || byId.get(a.box)?.instance?.kind !== "component")) continue;
      runs.push({a, b, nets: [net], connection: one.id});
    }
    // A net is drawn as a net where no connection joins it: each piece of it
    // the connections here leave apart is joined to the first by a line. A
    // piece is entered where a port of it has nothing built on it.
    const root = new Map();
    const find = key => { while (root.get(key) !== key) key = root.get(key); return key; };
    const keyOf = lead => `${lead.box}\u0000${lead.name}`;
    for (const lead of leads) root.set(keyOf(lead), keyOf(lead));
    for (const run of runs) for (const lead of [run.a, run.b]) if (!root.has(keyOf(lead))) root.set(keyOf(lead), keyOf(lead));
    const unite = (a, b) => { const x = find(a), y = find(b); if (x !== y) root.set(x, y); };
    for (const [a, b] of through) for (const lead of [a, b]) if (!root.has(keyOf(lead))) root.set(keyOf(lead), keyOf(lead));
    for (const run of runs) unite(keyOf(run.a), keyOf(run.b));
    for (const [a, b] of through) unite(keyOf(a), keyOf(b));
    for (const [a, b] of exits) if (a && b) unite(keyOf(a), keyOf(b));
    // Ports a part or its mounting joins are one piece already. A net that
    // only mounting joins is still drawn, as the net it is: nothing is built
    // on it.
    const group = groups(idx), first = new Map(), mounted = new Set();
    for (const [net, ports] of portsByNet(idx)) if (ports.length > 1 && ports.every(port => idx.mounted(port))) mounted.add(net);
    for (const lead of leads) for (const port of lead.ports || []) {
      if (mounted.has(lead.net)) continue;
      const at = group.get(port);
      if (first.has(at)) unite(first.get(at), keyOf(lead)); else first.set(at, keyOf(lead));
    }
    const open = lead => !(lead.ports || []).length || (lead.ports || []).some(port => !idx.atPort.has(port));
    for (const [net, group] of byNet) {
      const pieces = new Map();
      for (const lead of group) {
        const key = find(keyOf(lead));
        if (!pieces.has(key)) pieces.set(key, []);
        pieces.get(key).push(lead);
      }
      if (pieces.size < 2) continue;
      const entry = piece => piece.find(open) || piece[0];
      const [first, ...others] = [...pieces.values()].map(entry);
      for (const other of others) runs.push({a: first, b: other, nets: [net]});
    }
    // Every sheet draws alike, whatever is inside the boxes: a drawn place is
    // one lead, on one net, and a line is one connection, or one net where
    // nothing is built.
    const sockets = new Map();
    function socketOf(lead) {
      const box = byId.get(lead.box), id = `socket:${lead.box}:${lead.name}`;
      if (!sockets.has(id)) {
        const socket = {id, box: lead.box, name: lead.shown || lead.name, nets: [], ports: [],
          domain: idx.nets.get(lead.net)?.domain || "electrical"};
        sockets.set(id, socket); box.sockets.push(socket);
      }
      const socket = sockets.get(id);
      if (lead.row !== undefined) Object.assign(socket, {row: lead.row, end: lead.end, conductor: lead.conductor, label: lead.row});
      if (!socket.nets.includes(lead.net)) socket.nets.push(lead.net);
      for (const port of lead.ports || []) if (!socket.ports.includes(port)) socket.ports.push(port);
      return socket;
    }
    const edges = [];
    // Both sides of every row of a cable, drawn or not, so its rows line up.
    for (const [a, b] of through) { socketOf(a); socketOf(b); }
    runs.forEach((run, n) => {
      const a = socketOf(run.a), b = socketOf(run.b), domain = idx.nets.get(run.nets[0])?.domain;
      const one = run.connection ? idx.conductors.get(run.connection) : null;
      const side = run.cable ? (run.b.box === `cable:${run.cable}` ? "#a" : "#b") : "";
      edges.push({id: one ? `edge:${one.id}${side}` : `edge:net:${run.nets[0]}#${n}`, a: a.id, b: b.id, nets: run.nets,
        connections: one ? [one.id] : [], owner: one?.owner || null, domain,
        // A line carries no words for what is built on it: its look says
        // conductor, pipe or mate, a cable's box names its cores, and the
        // name and a pipe's size are one hover or click away. Only a bare
        // net keeps its name.
        ...(run.cable ? {cable: run.cable} : {}),
        ...(run.cable || one ? {quiet: true} : {}),
        label: one ? lineLabel(idx, one.id) : netName(idx, run.nets[0], scope)});
    });
    // A component keeps every port it has. A spare terminal on a strip is
    // somewhere a conductor can land, and a block drawn with one of its two
    // clamping points missing says the part is something it is not. A
    // module is left alone: an io lead nothing is attached to is an empty
    // off-page box rather than a place you could use.
    for (const lead of leads) {
      const box = byId.get(lead.box);
      if (box && !box.boundary && box.instance?.kind === "component") socketOf(lead);
    }
    // Keep logical socket names for interface grouping and symbol bindings.
    // Physical labels are the ports a place is: a part's own, or the one port
    // inside a module on this net, never a symbol row or the node.
    for (const socket of sockets.values()) {
      const box = byId.get(socket.box);
      if (!box.instance || socket.domain !== "electrical" || box.boundary) continue;
      const path = box.instance.path;
      if (box.instance.kind === "component") {
        if (socket.ports.length > 1) socket.label = socket.physicalName =
          placeName(socket.ports.map(port => idx.ports.get(port)?.name));
        socket.physicalPorts = [...socket.ports];
        continue;
      }
      const ports = idx.design.ports.filter(p => within(p.instance, path) && socket.nets.includes(p.net));
      socket.physicalPorts = ports.map(p => p.id);
      if (ports.length !== 1) continue; // A fan-out has no single physical endpoint.
      const port = ports[0];
      const endpoint = port.instance === path ? port.name : `${port.instance.slice(path.length + 1)}:${port.name}`;
      socket.physicalName = endpoint;
      socket.label = endpoint;
    }
    // An io group with nothing attached in this drawing, such as an unused
    // screen, would render as an empty off-page box.
    return {boxes: boxes.filter(box => !(box.boundary || box.junction) || box.sockets.length), sockets, edges, frames};
  }
  // A cable's conductors in its own order: by designator, the screen last.
  function cableRows(idx, path) {
    const ids = [...(idx.cables.get(path) || [])];
    const screen = id => Array.isArray(idx.conductors.get(id)?.attributes?.encloses);
    return ids.map(id => ({id, name: rowName(idx, idx.conductors.get(id)), screen: screen(id),
        pair: idx.conductors.get(id)?.attributes?.pair || null}))
      .sort((x, y) => (x.screen - y.screen) || x.name.localeCompare(y.name, undefined, {numeric: true}));
  }
  // What a conductor is called inside its cable: `1` of `W1/1`, `S` of the screen.
  function rowName(idx, one) {
    const name = connectionName(idx, one.id);
    return name.includes("/") ? name.slice(name.lastIndexOf("/") + 1) : name;
  }

  // The runs of harness an assembly's formboard describes, or where its
  // arrangement places its hardware: where each piece sits, where the bundle
  // divides, and which run carries what. Every identity here comes from the
  // records the schematic already uses — a loom is another drawing of the same
  // instances, ports, and connections, never a second set.
  //
  // A formboard routes conductors, and a cable is bought, cut and pulled as one
  // piece: a conductor of a cable is that cable on a run, the way it is on the
  // bench. A loose conductor is itself.
  const cableOf = (idx, id) => idx.conductors.get(id)?.cable || id;
  const DRAWN = {per: 12, least: 80};
  function drawnShort(points, sections) {
    const next = new Map();
    for (const section of sections) {
      if (!section.from || !section.to) continue;
      const real = section.length?.value ?? Math.hypot(section.to.at[0] - section.from.at[0], section.to.at[1] - section.from.at[1]);
      for (const [a, b] of [[section.from, section.to], [section.to, section.from]]) {
        if (!next.has(a)) next.set(a, []);
        next.get(a).push({to: b, real});
      }
    }
    const placed = new Map();
    // Each part of the board from its first node, as the board has it.
    for (const start of points.values()) {
      if (placed.has(start)) continue;
      placed.set(start, [...start.at]);
      const queue = [start];
      while (queue.length) {
        const from = queue.shift();
        for (const {to, real} of next.get(from) || []) {
          if (placed.has(to)) continue;
          const [dx, dy] = [to.at[0] - from.at[0], to.at[1] - from.at[1]], along = Math.hypot(dx, dy) || 1;
          const drawn = Math.max(DRAWN.least, DRAWN.per * Math.sqrt(real));
          const [x, y] = placed.get(from);
          placed.set(to, [x + dx / along * drawn, y + dy / along * drawn]);
          queue.push(to);
        }
      }
    }
    for (const [point, at] of placed) { point.mm = point.at; point.at = at; }
  }
  function loom(idx, scope) {
    const harness = idx.harnesses.get(scope);
    if (!harness) return null;
    const points = new Map();
    // A formboard node is a placed instance or a point the bundle divides at.
    // A section names its ends by the instance where one is placed there.
    const end = id => harness.nodes?.[id]?.instance || id;
    // The labels the harness puts at each node, by their text.
    const labelled = new Map();
    for (const label of harness.labels || []) if (label.at) {
      if (!labelled.has(label.at)) labelled.set(label.at, []);
      labelled.get(label.at).push(label.text);
    }
    for (const [id, node] of Object.entries(harness.nodes || {}))
      points.set(end(id), node.instance
        ? {id: node.instance, kind: "placement", at: node.at, rotation: 0, label: node.label || null, instance: node.instance,
          labels: labelled.get(id) || []}
        : {id, kind: "branch", at: node.at, label: node.label || null, labels: labelled.get(id) || []});
    // Which conductors run along each segment: the routes the build derived,
    // each one conductor's way from one end to the other.
    const along = new Map();
    for (const route of harness.routes || []) for (const id of route.segments || []) {
      if (!along.has(id)) along.set(id, new Set());
      for (const path of route.conductors || []) along.get(id).add(path);
    }
    const carried = new Map();
    // A run lists what it carries by cable, and either a cable or one of its
    // cores finds the runs it takes.
    const sections = Object.entries(harness.segments || {}).map(([id, segment]) => {
      const cables = [];
      for (const path of segment.carries || []) {
        const cable = cableOf(idx, path);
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
    // carries is named rather than left out: a conductor nobody routed is a
    // fact about the design, not an absence in the drawing.
    const inside = [...idx.conductors.values()]
      .filter(one => one.by !== "mate" && within(one.owner, scope)).map(one => one.id).sort();
    // The board is drawn out of scale, so a trunk of metres does not shrink
    // a breakout of centimetres to nothing: each section keeps its direction
    // and is drawn as long as the square root of its length, and says its
    // length in mm. Where each node is in mm stays on it as `mm`.
    drawnShort(points, sections);
    const at = axis => [...points.values()].map(point => point.at[axis]);
    const bounds = points.size
      ? {minX: Math.min(...at(0)), maxX: Math.max(...at(0)), minY: Math.min(...at(1)), maxY: Math.max(...at(1))}
      : {minX: 0, maxX: 0, minY: 0, maxY: 0};
    return {source: harness.source || null, doc: harness.doc || null, units: "mm",
      points: [...points.values()], sections, carried, bounds,
      routed: inside.filter(path => carried.has(path)),
      unrouted: inside.filter(path => !carried.has(path))};
  }
  // One domain's Schematic of a scope: what the arranger is given, and all
  // of it. Each domain is arranged on its own, so the P&ID has no gap where
  // an electrical part stands and the electrical sheet none where a pipe
  // runs. A part is on a domain's sheet where it has a port or an io in that
  // domain, and a line where it builds a net of it; a part that is in both
  // is the same instance on both sheets, found by its path.
  //
  // This is presentation only. The index stays whole, so what one sheet
  // leaves out is still connected and still counted.
  function projectSchematic(idx, scope, domain, opened) {
    const full = project(idx,scope,opened);
    const sockets = new Map();
    for (const [id,s] of full.sockets) {
      const nets = s.nets.filter(net=>idx.nets.get(net)?.domain === domain);
      if (!nets.length) continue;
      sockets.set(id,{...s, nets, domain, ports:s.ports.filter(port=>idx.ports.get(port)?.domain === domain)});
    }
    const boxes = full.boxes.map(box=>({...box,sockets:box.sockets.map(s=>sockets.get(s.id)).filter(Boolean)}))
      .filter(box=>box.sockets.length ||
        (!box.boundary && !box.junction && !box.cable && instanceDomains(idx,box.instance.path).includes(domain)));
    const edges = interrupt(idx, scope, boxes, sockets,
      full.edges.filter(edge=>edge.domain === domain && sockets.has(edge.a) && sockets.has(edge.b)), full.frames);
    attachSymbols(idx,boxes,domain);
    // A frame is drawn where something inside it is.
    const inside = new Set();
    for (const box of boxes) for (let at = box.frame; at; at = full.frames.find(one => one.id === at)?.frame) inside.add(at);
    const frames = full.frames.filter(frame => inside.has(frame.id));
    return {boxes,sockets,edges,domain,frames,
      hidden:{boxes:full.boxes.length-boxes.length,edges:full.edges.length-edges.length}};
  }
  // A trace as a drawing: the hardware on what is followed and nothing
  // else, across every sheet it passes through. Each part keeps only its
  // pins on the trace, and stands inside a frame for each module it is in
  // under the design's root, so the drawing says which assemblies the node
  // crosses, and where a trace that stays in one of them is. A line is a
  // connection on the trace, or one piece of a net nothing builds joined to
  // the next, as on a sheet. `ports` and `connections` are the followed
  // sets: a node's, or one wire and the two ports it lands on.
  function projectTrace(idx, {ports, connections}) {
    const traced = [...ports].map(id => idx.ports.get(id)).filter(Boolean);
    const domain = traced[0]?.domain || "electrical";
    const onTrace = new Set(traced.filter(port => port.domain === domain).map(port => port.id));
    const owners = [...new Set(traced.filter(port => onTrace.has(port.id)).map(port => port.instance))]
      .filter(path => idx.instances.has(path)).sort((a, b) => a.localeCompare(b, undefined, {numeric: true}));
    const scope = idx.design.root;
    // The modules a part stands in under the root, outermost first.
    const above = path => {
      const chain = [];
      for (let at = idx.instances.get(path)?.parent; at && at !== scope; at = idx.instances.get(at)?.parent) chain.unshift(at);
      return chain;
    };
    const frames = new Map(), boxes = [], sockets = new Map(), socketOfPort = new Map();
    for (const path of owners) {
      const below = above(path);
      below.forEach((module, n) => {
        if (!frames.has(module)) frames.set(module, {id: module, instance: idx.instances.get(module), frame: below[n - 1] || null});
      });
      const instance = idx.instances.get(path);
      const box = {id: path, instance, sockets: [], frame: below.at(-1) || null,
        ...(instance.kind === "component" && shown(instance).draw === "connection" ? {junction: true} : {})};
      boxes.push(box);
      // A place on the part, as its sheet draws it: ports its own net joins
      // on one net are one place. Only the ports on the trace are drawn.
      const leads = componentLeads(idx, path);
      for (const port of (idx.instancePorts.get(path) || []).filter(one => onTrace.has(one.id))) {
        const lead = leads.find(one => one.ports.includes(port.id)) || {name: port.name, net: port.net, ports: [port.id]};
        const id = `socket:${path}:${lead.name}`;
        if (!sockets.has(id)) {
          const socket = {id, box: path, name: lead.name, nets: [lead.net], ports: [], domain};
          sockets.set(id, socket); box.sockets.push(socket);
        }
        sockets.get(id).ports.push(port.id);
        socketOfPort.set(port.id, sockets.get(id));
      }
    }
    for (const socket of sockets.values()) {
      socket.physicalPorts = [...socket.ports];
      if (socket.ports.length > 1) socket.label = socket.physicalName = placeName(socket.ports.map(port => idx.ports.get(port)?.name));
    }
    // One line per connection on the trace, between the places its ends land on.
    const edges = [];
    for (const id of connections) {
      const one = idx.conductors.get(id);
      const [a, b] = ["a", "b"].map(end => (one?.[end]?.lands || []).map(port => socketOfPort.get(port)).find(Boolean));
      if (!a || !b || a === b) continue;
      edges.push({id: `edge:${id}`, a: a.id, b: b.id, nets: [netOf(idx, one)], connections: [id], owner: one.owner || null,
        domain, label: lineLabel(idx, id),
        // A wire says which it is beside its line: a trace is read for
        // where each conductor runs. A mate's dashed line already says mated.
        ...(one.by === "mate" ? {quiet: true} : {})});
    }
    // A net nothing builds between the places on it is drawn as the net:
    // each piece the lines leave apart joined to the first, as on a sheet.
    // Ports a part or its mounting joins are one piece already.
    const root = new Map([...sockets.keys()].map(id => [id, id]));
    const find = id => { while (root.get(id) !== id) id = root.get(id); return id; };
    const unite = (a, b) => { const x = find(a), y = find(b); if (x !== y) root.set(x, y); };
    for (const edge of edges) unite(edge.a, edge.b);
    const group = groups(idx), first = new Map();
    for (const socket of sockets.values()) for (const port of socket.ports) {
      const at = group.get(port);
      if (first.has(at)) unite(first.get(at), socket.id); else first.set(at, socket.id);
    }
    const open = socket => socket.ports.some(port => !idx.atPort.has(port));
    const nets = [...new Set([...sockets.values()].flatMap(socket => socket.nets))];
    for (const net of nets) {
      const pieces = new Map();
      for (const socket of [...sockets.values()].filter(one => one.nets.includes(net))) {
        if (!pieces.has(find(socket.id))) pieces.set(find(socket.id), []);
        pieces.get(find(socket.id)).push(socket);
      }
      const [head, ...others] = [...pieces.values()].map(piece => piece.find(open) || piece[0]);
      others.forEach((other, n) => edges.push({id: `edge:net:${net}#${n}`, a: head.id, b: other.id, nets: [net],
        connections: [], owner: null, domain, label: netName(idx, net, scope)}));
    }
    attachSymbols(idx, boxes, domain);
    return {boxes, sockets, edges, domain, scope, frames: [...frames.values()]};
  }
  // No line crosses a function's frame. Where one would, each end inside a
  // function, or on the sheet outside every function, runs to an
  // interruption point instead: one per net in each place, which names the
  // net and where it goes on, as a circuit diagram breaks a wire between
  // two pages. The line keeps its connection and its net, so selecting
  // either half selects the wire. An io's tag on the sheet's edge says the
  // same thing as the point inside the function, so an io whose every line
  // ran into functions is not drawn again at the edge.
  function interrupt(idx, scope, boxes, sockets, edges, frames) {
    if (!frames.some(frame => frame.function)) return edges;
    const frameById = new Map(frames.map(frame => [frame.id, frame]));
    const functionOf = box => {
      for (let at = box?.frame; at; at = frameById.get(at)?.frame) if (frameById.get(at)?.function) return at;
      return null;
    };
    const byId = new Map(boxes.map(box => [box.id, box]));
    const points = new Map(), kept = [], drawn = new Set(), cut = new Set();
    const whereIs = (box, socket) => {
      const at = functionOf(box);
      if (at) return {kind: "function", name: frameById.get(at).function.name};
      if (box.boundary) return {kind: "io", name: socket.name};
      return {kind: "part", name: localName(box.instance?.path || box.id)};
    };
    for (const edge of edges) {
      const ends = [edge.a, edge.b].map(id => ({socket: sockets.get(id), box: byId.get(sockets.get(id)?.box)}));
      const [fa, fb] = ends.map(end => functionOf(end.box));
      if (fa === fb) { kept.push(edge); continue; }
      ends.forEach((end, i) => {
        const other = ends[1 - i];
        if (end.box.boundary) { cut.add(end.socket.id); return; }
        const at = i ? fb : fa, net = edge.nets[0], key = `${at || ""}|${net}`;
        if (!points.has(key)) {
          const id = `point:${key}`;
          const socket = {id: `socket:${id}`, box: id, name: netName(idx, net, scope), nets: [net], ports: [], domain: edge.domain};
          const point = {id, interruption: true, frame: at, net, to: new Map(), sockets: [socket]};
          points.set(key, point); boxes.push(point); sockets.set(socket.id, socket);
        }
        const point = points.get(key), there = whereIs(other.box, other.socket);
        point.to.set(`${there.kind}:${there.name}`, there);
        // Two pieces of one net that nothing is built on reach the point once.
        const once = `${end.socket.id}|${point.id}|${edge.connections.join(" ")}`;
        if (!edge.connections.length && drawn.has(once)) return;
        drawn.add(once);
        kept.push({...edge, id: `${edge.id}@${i ? "b" : "a"}`, a: end.socket.id, b: point.sockets[0].id,
          quiet: true, interrupted: true});
      });
    }
    // An io's place on the sheet's edge goes where none of its lines is left.
    const still = new Set(kept.flatMap(edge => [edge.a, edge.b]));
    for (const box of boxes) if (box.boundary)
      box.sockets = box.sockets.filter(socket => !cut.has(socket.id) || still.has(socket.id));
    for (let n = boxes.length - 1; n >= 0; n--) if (boxes[n].boundary && !boxes[n].sockets.length) boxes.splice(n, 1);
    for (const point of points.values()) point.to = [...point.to.values()];
    return kept;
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
      return {colours:[],label:`Unrecognized colour: ${value}`};
    return {colours:parts.map(p=>wireSwatches[p]),inks:parts.map(p=>`var(--wire-${p},${wireSwatches[p]})`),label:parts.join('/')};
  }
  // The board a sheet is drawn inside: the board assembly it shows, or the
  // one a module it shows sits on.
  function boardOf(idx, path) {
    for (let at = path; at; at = idx.instances.get(at)?.parent)
      if (aspects(idx.instances.get(at)).assembly?.kind === "board") return at;
    return null;
  }
  // The colour a line is drawn in: the insulation colour of the conductor
  // it is. Two ports that touch are mated, and a net nothing builds has no
  // colour. On the sheet of a board, or of a module on one, every net is
  // built by the board's copper, routed yet or not, and is drawn as a
  // circuit diagram draws a wire; that holds for the board's io nets too,
  // which belong to the assembly around it.
  function edgeColour(idx, edge, scope) {
    const one = idx.conductors.get(edge.connections?.[0]);
    if (one?.by === "mate") return {colours:[],label:'Mated',mated:true};
    if (one) return wireColour(one.attributes?.colour);
    if (scope && boardOf(idx, scope))
      return {colours:[],label:'Copper on the board',copper:true};
    return {colours:[],label:'Net — nothing built on it',logical:true};
  }
  return {kinds, key, records, within, stable, carries, IR_VERSION, index, netName, compare, union, search, project, rackSheet, solidView,
    DOMAINS, domainSet, drawnOpen, fromLibrary, boundariesOf, boundaryName, accessKind, mated, laidOut, exposedPorts,
    initialDomains, projectSchematic, projectTrace, identity, doc, sourceOf, presented, instanceDomains,
    paragraphs, changedKeys, circuitName, valueOf, symbolFor, placeSymbol, anchorSide, views,
    portsOn, ioNets, subject, findingInfo, findings, verdict, presentationSides, wireColour, edgeColour, loom, cableOf,
    connectionName, connectionLabel, lineLabel, connectionKind, componentLeads, netOf, words, followedNodes, netOfNode,
    carriedBy, signalsOnNode, signalMembers, channelsIn};
})();
if (typeof module !== "undefined") module.exports = PF;
