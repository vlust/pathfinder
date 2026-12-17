/* Graph operations shared by the offline viewer and its tests.
 *
 * The viewer reads a build as `pf build` writes it: the kernel's four
 * records, the types table, and the derived section. Nothing is reshaped on
 * the way in. What a drawing needs that no record states directly, such as
 * where a module is reached, is derived here from those records.
 */
import type {
  Arrangement,
  Assembly,
  FrontView,
  BoardLayout,
  Boundary,
  Built,
  Carried,
  Channel,
  Conductor,
  ConductorEnd,
  Connection,
  ConnectionEnd,
  Derived,
  Diagnostic,
  Finding,
  Harness,
  Instance,
  JsonValue,
  Mate,
  Mating,
  Net,
  Node,
  Outcome,
  Part,
  Port,
  Presentation,
  Rack,
  Scene,
  Function as SheetFunction,
  Signal,
  SymbolUse,
  System,
} from "./design.gen.ts";
import TABLE from "../../std/domains.json" with {type: "json"};

// The kinds of record a build is indexed by, and the record of each.
export type Kind = "instances" | "ports" | "nets" | "connections" | "nodes";
export interface RecordOf {
  instances: Instance;
  ports: Port;
  nets: Net;
  connections: Connection;
  nodes: Node;
}
export type AnyRecord = RecordOf[Kind];
// The connection domains a design can be read in.
export type Domain = "electrical" | "fluidic" | "network";
// A module's io in declaration order, with the fields of each interface.
export type DeclaredIo = {at?: number; fields?: string[]; type?: string};
// What an instance's aspects mean to the viewer. The kernel keeps them as
// JSON under a name; `aspects` reads them as these.
export interface Aspects {
  "pf.io"?: Record<string, DeclaredIo>;
  "pf.sheet"?: string;
  "pf.function"?: boolean;
  "pf.location"?: string;
  "pf.product"?: boolean;
  "pf.entries"?: Record<string, string>;
  part?: Part;
  assembly?: Assembly;
  presentation?: Presentation;
  mating?: Mating;
  functions?: SheetFunction[];
  /** The maker's model, a `Solid(...)`: its file, its frame and its detail. */
  solid?: JsonValue;
}
// One entry of a build's types table, as the standard library writes it:
// only what the viewer reads. Drawings in it are stored unread, so they
// are checked as they are resolved.
export interface TypeRecord {
  doc?: string;
  // The attributes a circuit diagram writes beside the symbol, by name.
  shown?: string[];
  symbols?: Record<string, JsonValue>;
  units?: Record<string, Record<string, SymbolUse>>;
  representations?: Record<string, JsonValue>;
  construction?: string[];
  // The ports a conductor lands on, each with what it takes; the viewer
  // reads only which ports are named.
  landing?: Record<string, JsonValue>;
}
// A stroke of a drawing, and a word it writes. Drawings are JSON a
// comparison writes back into a build, so they are types and not
// interfaces: a type is a JSON object where an interface is not.
export type Stroke = {
  d: string;
  fill?: string;
};
export type DrawnWord = {
  text: string;
  at: [number, number];
  size: number;
  align?: "start" | "middle" | "end";
  valign?: "top" | "middle" | "bottom";
  angle?: 0 | 90;
  kind?: "name" | "number" | "text";
  bars?: [number, number][];
};
// What `drawable` checks a drawing for.
type Drawable = {
  draw: Stroke[];
  text?: DrawnWord[];
};
// A symbol's art, in its own units: strokes, words, and the point of each
// anchor a port lands on.
export type SymbolArt = Drawable & {
  width: number;
  height: number;
  anchors: Record<string, [number, number]>;
  labels?: boolean;
};
export type SymbolDef = SymbolArt & {id: string};
// A physical view of a part, in mm: its art, its landmarks, and a region
// per port.
export type Region = {id: string; port: string; label?: string} & (
  | {shape: "circle"; cx: number; cy: number; r: number}
  | {shape: "rect"; x: number; y: number; width: number; height: number}
);
export type ViewDef = Drawable & {
  id: string;
  missing?: undefined;
  kind?: string;
  label?: string;
  units?: string;
  width: number;
  height: number;
  landmarks?: {id?: string; label?: string; at: [number, number]}[];
  regions?: Region[];
  source?: string;
  doc?: string;
};
export interface MissingView {
  id: string;
  missing: true;
}
// What each domain calls a port, a net and what builds a connection.
export interface Words {
  name: string;
  port: string;
  net: string;
  built: string | null;
}
// A conductor as the index holds it: derived by the build, or read from
// the connection as written where the build derived none.
export type IndexedConductor = Omit<Conductor, "designator" | "cable"> & {
  designator: string | null;
  cable?: string | null;
};
// A connection at a port: which of its ends lands there, and the other.
export interface AtPort {
  id: string;
  end: End;
  other: End;
}
export type End = "a" | "b";
// What kind of place a module's io is reached at.
export type AccessKind = "connector" | "leads" | "terminals" | "entry" | "interface";
export interface AccessPort {
  label?: string;
  field: string;
  net: string;
  port?: string;
  instance?: string;
  wired: boolean;
}
// Where a module's io is reached, as the drawings read it.
export interface Access {
  id: string;
  scope: string;
  io: string;
  kind: AccessKind;
  endpoint: {instance: string; name: string};
  termination: AccessKind;
  owners: string[];
  ports: AccessPort[];
}
// A build read for drawing: its records by identity, and what the
// drawings look up about them.
export interface Index {
  design: Built;
  instances: Map<string, Instance>;
  ports: Map<string, Port>;
  nets: Map<string, Net>;
  connections: Map<string, Connection>;
  nodes: Map<string, Node>;
  netNode: Map<string, Node>;
  instancePorts: Map<string, Port[]>;
  // A component's own net, by id, to the nets its ports are on.
  joins: Map<string, (string | undefined)[]>;
  joined: Set<string>;
  conductors: Map<string, IndexedConductor>;
  mounted: (port: Port) => boolean;
  atPort: Map<string, AtPort[]>;
  netConnections: Map<string | undefined, string[]>;
  cables: Map<string, string[]>;
  harnesses: Map<string, Harness>;
  systems: Map<string, System>;
  arrangements: Map<string, Arranged>;
  boards: Map<string, BoardLayout>;
  scenes: Map<string, Scene>;
  boundaries: Map<string, Access>;
  boundaryScopes: Map<string, Access[]>;
  ioFields: Map<string, Map<string, string>>;
  mates: Mate[];
  matedTo: Map<string, string>;
  findings: Finding[];
  diagnostics: Diagnostic[];
  signals: Map<string, Signal>;
  channels: Map<string, Channel>;
  carried: Map<string, Carried>;
  nodeSignals: Map<string, string[]>;
}
// A symbol chosen for an instance, and where it is placed on a box.
export interface SymbolChoice {
  view: string;
  name: string;
  bindings: Record<string, string | undefined>;
  def: SymbolDef | null;
}
export type PlacedSymbol = SymbolChoice & {
  drawn: boolean;
  missing: boolean;
  unplaced: string[];
  anchors?: Map<string, string>;
};
export type Side = "WEST" | "EAST" | "NORTH" | "SOUTH";
// A place a line ends on a box: one lead, on one or more nets.
export interface Socket {
  id: string;
  box: string;
  name: string;
  nets: string[];
  ports: string[];
  domain: string;
  label?: string;
  disclosure?: {id: string; name: string; open: boolean};
  physicalName?: string;
  physicalPorts?: string[];
  /** Landing points connected inside a closed module share this key. */
  internalGroup?: string;
  // A cable's row: which conductor passes, and at which end.
  row?: string;
  end?: End;
  conductor?: string;
}
// Where an interruption point says a net goes on.
export interface Where {
  kind: "function" | "io" | "part";
  name: string;
}
// A row of a cable's box: one conductor.
export interface CableRow {
  id: string;
  name: string;
  screen?: boolean;
  pair?: JsonValue | null;
}
// A box on a drawing: a part or a closed module, the sheet's io at its
// edge, a point a line ends free or a tee, a cable, or an interruption
// point where a line leaves a function.
export interface Box {
  id: string;
  instance?: Instance;
  sockets: Socket[];
  frame?: string | null;
  boundary?: boolean;
  field?: string;
  junction?: boolean;
  cable?: string;
  rows?: CableRow[];
  interruption?: boolean;
  continuation?: {conductor: string; destination: string};
  net?: string;
  to?: Where[];
  symbol?: PlacedSymbol | null;
  shared?: boolean;
  unit?: string;
  product?: boolean;
}
// A frame on a drawing: a module drawn open, or a function of a sheet.
export interface Frame {
  id: string;
  instance?: Instance;
  location?: string;
  function?: {name: string; doc: string | null; host: string; parts: string[]};
  frame: string | null;
}
// A line between two sockets: a connection, or a piece of a net.
export interface Edge {
  id: string;
  a: string;
  b: string;
  nets: string[];
  connections: string[];
  owner: string | null;
  domain: string | undefined;
  label: string;
  cable?: string;
  fold?: string;
  quiet?: boolean;
  interrupted?: boolean;
}
// A sheet as `project` lays it out.
export interface Projection {
  boxes: Box[];
  sockets: Map<string, Socket>;
  edges: Edge[];
  frames: Frame[];
}
// One domain's sheet, and how much the other domain's left out.
export interface Schematic extends Projection {
  domain: Domain;
  hidden: {boxes: number; edges: number};
}
// A trace drawn across the sheets it passes through.
export interface Trace extends Projection {
  domain: string;
  scope: string;
}
// A reference to a record, as a finding names it or a search finds it: a
// harness's section or branch is in the loom of `scope`.
export type SubjectKind = Kind | "sections" | "branches";
export interface Reference {
  kind: SubjectKind | undefined;
  id: string;
  scope?: string;
}
// A reference resolved: whether it names a record, the hardware it is in,
// and the domains it is in.
export interface Subject extends Reference {
  resolved: boolean;
  owners: string[];
  domains: string[];
}
// How many findings came out each way, and the outcome that stands for all.
export type Verdict = Record<Outcome, number> & {state: Outcome | "none"};
// A place a line can end on a box, before it is drawn: one lead, on one
// net. An io's lead is named for its field; a cable's for its row.
export interface IoLead {
  name: string;
  /** Every io field the net was given at; one lead still, named by the first. */
  names?: string[];
  /** What the lead is called where its fields disagree: the owner's name. */
  shown?: string;
  net: string;
  field: string;
}
export interface Lead extends IoLead {
  box: string;
  ports?: string[];
  row?: string;
  end?: End;
  conductor?: string;
  inside?: undefined;
}
export interface ComponentLead extends Lead {
  ports: string[];
}
// A harness's formboard as the loom draws it: its nodes, placed out of
// scale, and its sections with what each carries.
export interface LoomPoint {
  id: string;
  // A pigtail is where open leads that leave together end, drawn as one.
  kind: "placement" | "branch" | "pigtail";
  at: [number, number];
  rotation?: number;
  label: string | null;
  instance?: string;
  labels: string[];
  // A pigtail's leads: the conductors whose open ends it stands for.
  leads?: string[];
}
export interface LoomSection {
  id: string;
  a: string;
  b: string;
  from: LoomPoint | null;
  to: LoomPoint | null;
  length?: {value: number; unit: "mm"};
  label: string | null;
  carries: string[];
  conductors: IndexedConductor[];
}
export interface Loom {
  source: string | null;
  doc: string | null;
  units: "mm";
  points: LoomPoint[];
  sections: LoomSection[];
  carried: Map<string, string[]>;
  bounds: {minX: number; maxX: number; minY: number; maxY: number};
  routed: string[];
  unrouted: string[];
}
// The colour a line is drawn in, and what it says: the insulation's
// colours, or why there are none.
export interface WireColour {
  colours: string[];
  inks?: string[];
  label: string;
  mated?: boolean;
  copper?: boolean;
  logical?: boolean;
}
// Which modules the reader opened or closed, by path.
export type Opened = ReadonlyMap<string, boolean>;
// What a comparison found about a record.
export type Change = "added" | "removed" | "changed";
export type Changes = Record<Kind, Map<string, Change>>;

const kinds: Kind[] = ["instances", "ports", "nets", "connections", "nodes"];
// A record's identity: an instance's path, any other record's id.
const key = (kind: Kind, record: AnyRecord): string =>
  kind === "instances" ? (record as Instance).path : (record as Exclude<AnyRecord, Instance>).id;
// The records of one kind in a build. Nodes are derived, so they are in
// the derived section rather than beside the four records.
const records = <K extends Kind>(design: Built | null | undefined, kind: K): RecordOf[K][] =>
  ((kind === "nodes" ? design?.derived?.nodes : design?.[kind as Exclude<Kind, "nodes">]) || []) as RecordOf[K][];
const within = (path: string, parent: string | null | undefined) => path === parent || path.startsWith(`${parent}/`);
// The connection domains a design can be read in. They are independent: a
// drawing shows any of them, or none, and none is a mode another falls
// back to.
const DOMAINS = ["electrical", "fluidic", "network"] as const satisfies readonly Domain[];
// Authored graphs still carry a lens, which was one choice where there are
// now two toggles. It is read as a domain set and never written back.
const lenses: Record<string, {label: string; domain: Domain | null}> = {
  overview: {label: "System overview", domain: null},
  electrical: {label: "Electrical", domain: "electrical"},
  fluidic: {label: "Fluidic system", domain: "fluidic"},
  network: {label: "Network", domain: "network"},
};
const domainSet = (value: unknown): Set<Domain> => {
  const active: ReadonlySet<unknown> = value instanceof Set ? value : new Set(Array.isArray(value) ? value : []);
  return new Set(DOMAINS.filter(domain => active.has(domain)));
};
const domainsForLens = (lens: string): Set<Domain> => {
  const domain = lenses[lens]?.domain;
  return new Set(domain ? [domain] : DOMAINS);
};
// What each domain calls a port, a net and what builds a connection: the
// standard library's one table, which the build puts beside the design. A
// domain it does not name says port and net.
const ROWS: Readonly<Record<string, Partial<Words>>> = TABLE;
function words(domain: string | null | undefined): Words {
  const row = Object.hasOwn(ROWS, domain ?? "") ? ROWS[domain ?? ""] : {};
  const name = String(domain || "");
  return {
    name: row.name || name.charAt(0).toUpperCase() + name.slice(1),
    port: row.port || "port",
    net: row.net || "net",
    built: row.built || null,
  };
}
const textValue = (value: unknown) => (typeof value === "string" ? value.trim() : "");
function humanize(value: unknown) {
  const words = textValue(value).replace(/[-_]+/g, " ");
  return words ? words[0].toUpperCase() + words.slice(1) : "";
}
// A record by a reference that may be absent, as a root's parent is.
const lookup = <V>(map: ReadonlyMap<string, V>, id: string | null | undefined): V | undefined =>
  id === null || id === undefined ? undefined : map.get(id);
// An instance's io, field to net. A build writes a net for every field.
const ioOf = (instance: Instance | null | undefined) => (instance?.io || {}) as Record<string, string>;
// A value written as a quantity: an object with a value, and perhaps a unit.
const quantityLike = (value: unknown): value is {value: unknown; unit?: unknown} =>
  !!value && typeof value === "object" && "value" in value;
// The entries of a map a build writes, whose every value is present.
const entries = <V>(map: {[key: string]: V | undefined} | undefined) => Object.entries(map || {}) as [string, V][];
// What a value of a build is when it is a JSON object.
const isRecord = (value: unknown): value is {[key: string]: unknown} => typeof value === "object" && value !== null;
// An instance's aspects, and an entry of the types table, read as what
// they mean. The kernel stores both as JSON it does not read.
const aspects = (instance: Instance | null | undefined): Aspects => (instance?.aspects || {}) as Aspects;
const typeRecord = (design: Built | null | undefined, type: string | undefined): TypeRecord | undefined =>
  design?.types?.[String(type)] as TypeRecord | undefined;
const shown = (instance: Instance | null | undefined): Presentation => aspects(instance).presentation || {};
const ASSEMBLY_TYPES: Record<string, string> = {
  board: "PCB",
  cabinet: "Cabinet",
  harness: "Harness",
  rack: "Rack",
  strip: "Terminal strip",
  skid: "Skid",
  system: "System",
};
function identity(instance: Instance | null | undefined) {
  const {part, assembly} = aspects(instance);
  return {
    type:
      humanize(shown(instance).kind) ||
      humanize(part?.kind) ||
      ASSEMBLY_TYPES[String(assembly?.kind)] ||
      (instance?.kind === "module" ? "Module" : "Component"),
    purpose: textValue(shown(instance).purpose),
  };
}
// What a part is, in the words a circuit diagram writes beside its
// symbol: the values its type names, `14.7 kΩ 1%`, else its part number.
// A quantity is its number and unit, a percentage without the space.
function partValue(idx: Index, instance: Instance | null | undefined) {
  const said = (value: JsonValue | undefined) =>
    quantityLike(value)
      ? `${value.value}${value.unit === "%" ? "" : " "}${value.unit || ""}`.trim()
      : typeof value === "string" || typeof value === "number"
        ? String(value)
        : "";
  const names = typeRecord(idx.design, instance?.type)?.shown || [];
  const words = names.map(name => said(instance?.attributes?.[name])).filter(Boolean);
  return words.length ? words.join(" ") : textValue(aspects(instance).part?.mpn);
}
// An instance's documentation: its type's, or its part's.
const doc = (idx: Index, instance: Instance | null | undefined) =>
  typeRecord(idx.design, instance?.type)?.doc || aspects(instance).part?.doc || "";
// The sheet an instance was written in: the type of the nearest module at
// or above it.
function sourceOf(idx: Index, path: string) {
  for (let at = idx.instances.get(path); at; at = lookup(idx.instances, at.parent))
    if (at.kind === "module") return at.type;
  return undefined;
}
// The drawings an instance names, resolved in one build: a symbol from its
// own definition or its type's table, a physical view from its type's.
// Drawing data that is not drawing data resolves to nothing, and the
// instance falls back to a labelled box.
function symbolDef(
  design: Built | null | undefined,
  instance: Instance | null | undefined,
  use: SymbolUse | undefined,
): SymbolDef | null {
  const def: unknown = use?.definition || typeRecord(design, instance?.type)?.symbols?.[String(use?.name)];
  // The drawing data is checked; the rest of a symbol is the library's.
  return drawable(def) ? {...(def as SymbolArt), id: use!.name} : null;
}
function viewDef(design: Built | null | undefined, instance: Instance | null | undefined, id: string): ViewDef | null {
  const view: unknown = typeRecord(design, instance?.type)?.representations?.[id];
  return drawable(view) ? {...(view as ViewDef), id} : null;
}
// What an instance is shown with that its record only names: its drawings
// and its type's documentation. Either can change between two builds when
// the record does not.
const presented = (design: Built | null | undefined, instance: Instance) => ({
  symbols: Object.values(shown(instance).symbol || {}).map(use => symbolDef(design, instance, use)),
  views: (shown(instance).representations || []).map(id => viewDef(design, instance, id)),
  doc: typeRecord(design, instance?.type)?.doc || null,
});
// A symbol is a presentation of an instance that already exists. The
// domain shown chooses which drawing applies, then the "default" drawing.
function symbolFor(idx: Index, instance: Instance | null | undefined, domain: string): SymbolChoice | null {
  const views = shown(instance).symbol;
  if (!views) return null;
  const view = [domain, "default"].find(key => key && views[key]);
  if (!view) return null;
  const reference = views[view]!;
  return {
    view,
    name: reference.name,
    bindings: reference.anchors || {},
    def: symbolDef(idx.design, instance, reference),
  };
}
// Every port reaches an anchor or the symbol is not used: a drawing that
// quietly hid a connection would be worse than a labelled box. A symbol the
// graph does not define is reported the same way.
function placeSymbol(symbol: SymbolChoice | null, sockets: Socket[]): PlacedSymbol | null {
  if (!symbol) return null;
  if (!symbol.def) return {...symbol, drawn: false, missing: true, unplaced: sockets.map(s => s.name)};
  const taken = new Set<string>(),
    anchors = new Map<string, string>(),
    unplaced: string[] = [];
  for (const socket of sockets) {
    const anchor = Object.keys(symbol.def.anchors).find(
      name => !taken.has(name) && (symbol.bindings[name] || name) === socket.name,
    );
    if (anchor === undefined) {
      unplaced.push(socket.name);
      continue;
    }
    taken.add(anchor);
    anchors.set(socket.id, anchor);
  }
  return {...symbol, drawn: !unplaced.length, missing: false, unplaced, anchors};
}
// Each box takes the drawing of the one domain its sheet shows: a part in
// both domains is drawn with that domain's art and never the other's.
function attachSymbols(idx: Index, boxes: Box[], domain: string) {
  for (const box of boxes) {
    // Match all the visible pins. A partial overlap must never hide an
    // extra pin, and a whole-device view keeps the whole-device symbol.
    if (box.shared) {
      const units = typeRecord(idx.design, box.instance?.type)?.units;
      for (const [unit, views] of Object.entries(units || {})) {
        const view = views[domain] ? domain : "default";
        const use = views[view];
        if (!use) continue;
        const def = symbolDef(idx.design, box.instance, use);
        if (!def || Object.keys(def.anchors).length !== box.sockets.length) continue;
        const symbol = placeSymbol({view, def, name: use.name, bindings: use.anchors || {}}, box.sockets);
        if (!symbol?.drawn) continue;
        box.symbol = symbol;
        box.unit = unit;
        break;
      }
      if (box.unit) continue;
      const full = symbolFor(idx, box.instance, domain);
      if (full?.def && Object.keys(full.def.anchors).length !== box.sockets.length) continue;
    }
    box.symbol =
      box.boundary || box.junction || box.cable || box.interruption
        ? null
        : placeSymbol(symbolFor(idx, box.instance, domain), box.sockets);
  }
  return boxes;
}
function anchorSide(def: {width: number; height: number}, x: number, y: number): Side {
  const sides: [number, Side][] = [
    [x, "WEST"],
    [def.width - x, "EAST"],
    [y, "NORTH"],
    [def.height - y, "SOUTH"],
  ];
  return sides.sort((a, b) => a[0] - b[0])[0][1];
}
// Fixed symbol anchors and a part's own nets give the layout a consistent
// reading direction: the first pin a part's net joins faces west and the
// others east. This is presentation only, never an assertion of flow.
function presentationSides(idx: Index, boxes: Box[], edges: Edge[], _sockets?: unknown): Map<string, Side> {
  const sides = new Map<string, Side>();
  for (const box of boxes) {
    // A cable is read from end a to end b: its conductors enter on the left.
    if (box.cable) {
      for (const socket of box.sockets) sides.set(socket.id, socket.end === "b" ? "EAST" : "WEST");
      continue;
    }
    if (box.symbol?.drawn) {
      for (const socket of box.sockets) {
        const def = box.symbol.def!;
        const [x, y] = def.anchors[box.symbol.anchors!.get(socket.id)!];
        sides.set(socket.id, anchorSide(def, x, y));
      }
    } else if (box.instance && !box.boundary && aspects(box.instance).assembly?.kind !== "harness") {
      // A harness's sides follow its connectors, which the drawing
      // arranges; no side of it is fixed here.
      const ends = new Map<string | undefined, Set<Side>>();
      for (const [id, outer] of idx.joins)
        if (within(idx.nets.get(id)!.owner, box.instance.path))
          for (const [net, side] of outer.map((net, i) => [net, i ? "EAST" : "WEST"] as const)) {
            if (!ends.has(net)) ends.set(net, new Set());
            ends.get(net)!.add(side);
          }
      for (const socket of box.sockets) {
        const seen = new Set(socket.nets.flatMap(net => [...(ends.get(net) || [])]));
        if (seen.size === 1) sides.set(socket.id, [...seen][0]);
      }
    }
  }
  const partners = new Map<string, string[]>();
  for (const edge of edges)
    for (const [a, b] of [
      [edge.a, edge.b],
      [edge.b, edge.a],
    ]) {
      if (!partners.has(a)) partners.set(a, []);
      partners.get(a)!.push(b);
    }
  for (const [id, others] of partners)
    if (!sides.has(id)) {
      const seen = new Set(others.map(other => sides.get(other)).filter(side => side === "WEST" || side === "EAST"));
      if (seen.size === 1) sides.set(id, [...seen][0] === "WEST" ? "EAST" : "WEST");
    }
  return sides;
}
// Assembly ancestry is kept on the instance. Its authoring sheet can be
// elsewhere. The same canonical path is used in both drawings.
export function sheetOf(one: Instance | undefined) {
  return aspects(one)["pf.sheet"] ?? one?.parent ?? null;
}
export function onSheet(idx: Index, parent: string, one: Instance) {
  if (aspects(idx.instances.get(parent))["pf.location"]) return false;
  return !aspects(one)["pf.location"] && sheetOf(one) === parent;
}
function belongs(idx: Index, path: string, host: string) {
  if (aspects(idx.instances.get(host))["pf.location"]) return within(path, host);
  for (let at: string | null = path; at; at = sheetOf(idx.instances.get(at))) {
    if (at === host) return true;
  }
  return false;
}
function instanceDomains(idx: Index, path: string): Domain[] {
  const nets = Object.values(ioOf(idx.instances.get(path)));
  const domains = new Set([
    ...idx.design.ports
      .filter(
        p =>
          within(p.instance, path) ||
          (aspects(idx.instances.get(path))["pf.function"] && belongs(idx, p.instance, path)),
      )
      .map(p => p.domain),
    ...nets.map(n => idx.nets.get(n)?.domain),
  ]);
  return DOMAINS.filter(domain => domains.has(domain));
}
const stable = (value: unknown): string =>
  JSON.stringify(value, (_, item: unknown) =>
    isRecord(item) && !Array.isArray(item)
      ? Object.fromEntries(
          Object.keys(item)
            .sort()
            .map(k => [k, item[k]]),
        )
      : item,
  );
// The IR version this viewer reads. A build writes the kernel's three
// records, the types table, and a `derived` section; the viewer reads
// those as they are.
const IR_VERSION = 3;
// Path data is drawing geometry, never markup: only path commands and
// numbers are accepted, so a symbol cannot carry anything else onto the
// page. The kernel stores geometry unread, so this is where it is checked.
const pathData = (d: unknown): d is string =>
  typeof d === "string" && d.length > 0 && d.length <= 2000 && /^[Mm][MmLlHhVvCcSsQqTtAaZz0-9.,+\-eE ]*$/.test(d);
// A fill is a name, or a colour of its own (an LED's light) and nothing
// else; a symbol's words are plain text at a point, which the drawing
// writes as text and never as markup.
// A fill is tested as the text it is, as RegExp.test reads any value.
const fillOk = (fill: unknown) =>
  fill === undefined ||
  (typeof fill === "string" && ["none", "surface", "ink"].includes(fill)) ||
  /^#[0-9a-f]{6}$/.test(String(fill));
const wordOk = (word: unknown): word is DrawnWord =>
  isRecord(word) &&
  typeof word.text === "string" &&
  word.text.length > 0 &&
  word.text.length <= 64 &&
  Array.isArray(word.at) &&
  word.at.length === 2 &&
  word.at.every(Number.isFinite) &&
  Number.isFinite(word.size);
const drawable = (def: unknown): def is Drawable =>
  isRecord(def) &&
  Array.isArray(def.draw) &&
  def.draw.length > 0 &&
  def.draw.every((stroke: unknown) => isRecord(stroke) && pathData(stroke.d) && fillOk(stroke.fill)) &&
  (def.text === undefined || (Array.isArray(def.text) && def.text.every(wordOk)));
// An io is recorded flat: `x10.loop_p` and `rtd[0].p` each name one net,
// and the io they belong to is the name before the first `.` or `[`. A
// drawing shows one lead per net and groups leads under their io.
const ioField = (name: string) => name.split(/[.[]/)[0];
const ioNets = (instance: Instance | null | undefined, field?: string): string[] =>
  Object.entries(ioOf(instance))
    .filter(([name]) => field === undefined || ioField(name) === field)
    .map(([, net]) => net);
// A connection's ends as written, where a build carries no derived record
// of them: a port end lands on that port, any other end on nothing known.
// The port or the io field an end names, if it names one.
const portAt = (end: ConnectionEnd | undefined) => (typeof end === "object" && "port" in end ? end.port : undefined);
const ioAt = (end: ConnectionEnd | undefined) => (typeof end === "object" && "io" in end ? end.io : undefined);
const writtenEnd = (one: Connection, end: End): ConductorEnd => ({
  name: end,
  at: one[end],
  net: one.net,
  lands: portAt(one[end]) ? [portAt(one[end])!] : [],
});
const written = (one: Connection): IndexedConductor => ({
  id: one.id,
  owner: one.owner,
  designator: one.designator || null,
  by: one.by,
  cable: one.cable || null,
  attributes: one.attributes || {},
  a: writtenEnd(one, "a"),
  b: writtenEnd(one, "b"),
});
// What a connection is called: its designator, or else the name the sheet
// gave it, which is the end of its id.
const connectionName = (idx: Index, id: string): string =>
  idx.conductors.get(id)?.designator ||
  idx.connections.get(id)?.designator ||
  String(id).slice(String(id).lastIndexOf("connection:") + "connection:".length);
// What is built by a connection, in the words its line and its row use: a
// conductor by its designator and colour, a pipe by its designator and
// size, a cord by its designator and length, and two ports that touch as
// mated.
function connectionLabel(idx: Index, id: string): string {
  const one = idx.conductors.get(id) || idx.connections.get(id);
  if (!one) return String(id);
  if (one.by === "mate") return "mated";
  const attributes = one.attributes || {};
  const colour = wireColour(attributes.colour);
  const size =
    one.by === "pipe"
      ? sizeOf(attributes)
      : one.by === "cord"
        ? lengthText(attributes.length)
        : colour.colours.length
          ? colour.label
          : "";
  return [connectionName(idx, id), size].filter(Boolean).join(" · ");
}
// What a line on a drawing says: the connection's designator, since the
// line is already drawn in its conductor's colour; a pipe adds its size,
// which no line shows; two ports that touch are mated.
function lineLabel(idx: Index, id: string): string {
  const one = idx.conductors.get(id) || idx.connections.get(id);
  if (one?.by !== "conductor") return connectionLabel(idx, id);
  return connectionName(idx, id);
}
// A cord's length, in metres from one metre up, as it is sold.
function lengthText(value: JsonValue | undefined): string {
  if (!quantityLike(value) || value.unit !== "mm" || typeof value.value !== "number") return "";
  return value.value >= 1000 ? `${value.value / 1000} m` : `${value.value} mm`;
}
// A pipe's size as its sheet states it: a nominal diameter, else an
// outside diameter.
function sizeOf(attributes: Record<string, JsonValue | undefined>): string {
  const value = attributes.dn ?? attributes.size ?? attributes.od;
  if (isRecord(value) && value.unit === "DN") return `DN ${value.value}`;
  if (quantityLike(value)) return `${value.value} ${value.unit || ""}`.trim();
  return typeof value === "string" || typeof value === "number" ? String(value) : "";
}
// The word for what a connection is: two ports that touch are a mate, and
// anything else is what its domain calls what builds a connection.
function connectionKind(
  one: {id?: string; by?: string; net?: string} | null | undefined,
  idx: Index | null = null,
): string {
  if (one?.by === "mate") return "Mate";
  const domain =
    (idx && lookup(idx.nets, lookup(idx.connections, one?.id)?.net || one?.net)?.domain) || DOMAIN_OF[String(one?.by)];
  const word = words(domain).built || "connection";
  return word.charAt(0).toUpperCase() + word.slice(1);
}
// Where a build says nothing else, what builds a connection says its domain.
const DOMAIN_OF: Record<string, Domain> = {conductor: "electrical", pipe: "fluidic", cord: "network"};
// Where a module's io is reached, as the drawings read it: one access per
// io, with a port per field. The kernel derives the ports on each side
// of a boundary; what kind of place that is follows from what the ports
// belong to. Ports of a mating housing are a connector, fields a
// connection of the module ends on are leads, anything else is an entry.
// An io nothing outside lands on is still a way in, with nothing on it yet.
function accessOf(design: Built, derived: Partial<Derived>, byPath: ReadonlyMap<string, Instance>): Access[] {
  const portOf = new Map(design.ports.map(port => [port.id, port]));
  const components = design.instances.filter(i => i.kind === "component");
  // The io fields a connection's end names: a flying lead leaves its
  // module there.
  const leads = new Set(
    (design.connections || []).flatMap(one =>
      (["a", "b"] as const).filter(end => ioAt(one[end])).map(end => `${one.owner}#${ioAt(one[end])}`),
    ),
  );
  type Reached = Boundary & {full: string};
  const groups = new Map<string, {scope: string; io: string; fields: Reached[]}>();
  for (const boundary of derived.boundaries || []) {
    const split = boundary.field.search(/[.[]/);
    const io = split < 0 ? boundary.field : boundary.field.slice(0, split);
    const field = split < 0 ? boundary.field : boundary.field.slice(split).replace(/^\./, "");
    const id = `${boundary.module}#${io}`;
    if (!groups.has(id)) groups.set(id, {scope: boundary.module, io, fields: []});
    groups.get(id)!.fields.push({...boundary, field, full: boundary.field});
  }
  // What a module that is one kind of place calls itself is the word for
  // how it is reached: a terminal strip is reached at terminals, a set of
  // lead ends at leads.
  const WORDS: [RegExp, AccessKind][] = [
    [/terminal/i, "terminals"],
    [/lead/i, "leads"],
  ];
  const said = (path: string) => {
    const word = aspects(byPath.get(path)).presentation?.kind;
    return typeof word === "string" ? WORDS.find(([like]) => like.test(word))?.[1] : undefined;
  };
  const side = (name: string) => (name.includes(".") ? name.slice(0, name.lastIndexOf(".")) : name);
  const all = new Map<string, Access>(),
    access: Access[] = [];
  // Deepest first: a scope reached through one of its children is reached
  // the way that child is.
  const depth = (group: {scope: string}) => group.scope.split("/").length;
  for (const group of [...groups.values()].sort((a, b) => depth(b) - depth(a))) {
    const chosen = group.fields.map(one => {
      const ports = one.inside.map(id => portOf.get(id)).filter(Boolean);
      const entry = aspects(byPath.get(group.scope))["pf.entries"]?.[one.full];
      return {one, port: (entry && portOf.get(entry)) || ports[0] || null};
    });
    const reached = chosen.filter((one): one is {one: Reached; port: Port} => !!one.port);
    const every = (test: (port: Port) => boolean) => reached.length > 0 && reached.every(({port}) => test(port));
    const first = reached[0]?.port;
    // The child of this scope that holds every reached port, and how that
    // child is itself reached there.
    const child =
      first &&
      [...all.values()].find(
        one =>
          byPath.get(one.scope)?.parent === group.scope &&
          reached.every(({port}) => one.ports.some(entry => entry.port === port.id)),
      );
    const own = group.fields.every(one => leads.has(`${group.scope}#${one.full}`))
      ? "leads"
      : every(port => !!aspects(byPath.get(port.instance)).mating)
        ? "connector"
        : said(group.scope) || (reached.length ? "entry" : "interface");
    const kind: AccessKind = child
      ? child.kind === "connector"
        ? "connector"
        : child.kind === "leads"
          ? "leads"
          : "entry"
      : own;
    // A connector is reached at its housing: the component, or the module
    // that is nothing but that housing. An assembly is never only a housing.
    const housing = () => {
      const others = components.filter(i => within(i.path, group.scope) && i.path !== first!.instance);
      return others.length || aspects(byPath.get(group.scope)).assembly ? first!.instance : group.scope;
    };
    const endpoint = child
      ? child.kind === "connector"
        ? child.endpoint
        : {instance: child.scope, name: child.io}
      : own === "connector"
        ? {instance: housing(), name: side(first!.name)}
        : {instance: group.scope, name: group.io};
    const label = (port: Port) => port.name.slice(port.name.lastIndexOf(".") + 1);
    const record: Access = {
      id: `boundary:${group.scope}#${group.io}@${endpoint.instance}:${endpoint.name}~${kind}`,
      scope: group.scope,
      io: group.io,
      kind,
      endpoint,
      termination: child ? child.termination : own,
      owners: [...new Set(reached.map(({port}) => port.instance))].sort(),
      ports: chosen.map(({one, port}) => ({
        ...(port ? {label: label(port)} : {}),
        field: one.field,
        net: one.net,
        ...(port ? {port: port.id, instance: port.instance} : {}),
        wired: one.outside.length > 0,
      })),
    };
    all.set(`${group.scope}#${group.io}`, record);
    access.push(record);
  }
  return access.sort((a, b) => a.id.localeCompare(b.id));
}
// Access resolved for a design that is the union of two builds. Each
// build's answer is resolved on its own and kept whole, so the union is
// indexed with these rather than resolving its mixed records again.
const unionAccess = new WeakMap<Built, Access[]>();
function index(design: Built): Index {
  const byKey = <K extends Kind>(kind: K) =>
    new Map(records(design, kind).map(record => [key(kind, record), record] as const));
  const instances = byKey("instances"),
    ports = byKey("ports"),
    nets = byKey("nets"),
    connections = byKey("connections"),
    nodes = byKey("nodes");
  const derived: Partial<Derived> = design.derived || {};
  const netNode = new Map<string, Node>();
  const instancePorts = new Map<string, Port[]>();
  for (const node of records(design, "nodes")) for (const net of node.nets) netNode.set(net, node);
  for (const port of design.ports) {
    if (!instancePorts.has(port.instance)) instancePorts.set(port.instance, []);
    instancePorts.get(port.instance)!.push(port);
  }
  // A component's own nets join its ports: a terminal's two clamping
  // points, a splice's every lead, a connector's back and face. Each joins
  // the nets those ports are on, in the order the net lists them.
  const portNet = new Map(design.ports.map(port => [port.id, port.net]));
  const joins = new Map(
    design.nets
      .filter(net => instances.get(net.owner)?.kind === "component")
      .map(net => [net.id, (net.ports || []).map(port => portNet.get(port))]),
  );
  const joined = new Set(design.nets.flatMap(net => (joins.has(net.id) ? net.ports || [] : [])));
  // Every connection with both ends resolved, as the build derived it:
  // the ports each end lands on, which a flying lead's end finds outside
  // its owner. A build without the derived record reads the ends as
  // written.
  const conductors = new Map<string, IndexedConductor>(
    records(design, "connections").map(one => [one.id, written(one)]),
  );
  for (const one of derived.conductors || []) conductors.set(one.id, one);
  // The connections at each port, on each net and in each cable, read from
  // the connections themselves: no far end is ever found by walking nets.
  // Whether a port is joined by mounting rather than by a connection: its
  // type names it a construction port.
  const mounted = (port: Port) =>
    (typeRecord(design, instances.get(port.instance)?.type)?.construction || []).includes(port.name);
  const atPort = new Map<string, AtPort[]>();
  const netConnections = new Map<string | undefined, string[]>();
  const cables = new Map<string, string[]>();
  const add = <K, V>(map: Map<K, V[]>, key: K, value: V) => {
    if (!map.has(key)) map.set(key, []);
    map.get(key)!.push(value);
  };
  for (const one of conductors.values()) {
    for (const [end, other] of [
      ["a", "b"],
      ["b", "a"],
    ] as const)
      for (const port of one[end]?.lands || []) add(atPort, port, {id: one.id, end, other});
    add(netConnections, connections.get(one.id)?.net || one.a?.net, one.id);
    if (one.cable) add(cables, one.cable, one.id);
  }
  // A harness's formboard and an assembly's arrangement, by the assembly.
  const harnesses = new Map((derived.harnesses || []).map(one => [one.assembly, one]));
  // Each system's top level as pf-system derived it: its bodies, its parts,
  // and where every run between them lands. The viewer draws it and
  // decides none of it.
  const systems = new Map((derived.systems || []).map(one => [one.assembly, one]));
  const arrangements = new Map<string, Arranged>((derived.arrangements || []).map(one => [one.assembly, one]));
  // A rack is drawn as a cabinet's plate is, its elevations and plates
  // side by side on one sheet.
  for (const rack of derived.racks || []) arrangements.set(rack.assembly, rackSheet(rack));
  // A board's layout as pf-board read it back, and the scene of anything
  // that has one, by the assembly. The viewer draws them and derives no
  // copper of its own: every pad, track and solid already names its node
  // and every footprint and part its instance.
  const boards = new Map((derived.boards || []).map(one => [one.assembly, one]));
  const scenes = new Map((derived.scenes || []).map(one => [one.assembly, one]));
  // Boundary access, resolved here because the build records where each io
  // is reached and not what kind of place that is. It is indexed by its own
  // identity and by the module whose boundary it is, which is the module a
  // parent drawing shows it on.
  const boundaries = new Map<string, Access>();
  const boundaryScopes = new Map<string, Access[]>();
  for (const access of unionAccess.get(design) || accessOf(design, derived, instances)) {
    boundaries.set(access.id, access);
    if (!boundaryScopes.has(access.scope)) boundaryScopes.set(access.scope, []);
    boundaryScopes.get(access.scope)!.push(access);
  }
  // Each module's io nets by the name that field has there. A net given
  // at several fields has no one name there, and keeps its owner's.
  const ioFields = new Map(
    design.instances.map(instance => {
      const names = new Map<string, string>(),
        several = new Set<string>();
      for (const [name, net] of Object.entries(ioOf(instance))) {
        if (names.has(net)) several.add(net);
        else names.set(net, name);
      }
      for (const net of several) names.delete(net);
      return [instance.path, names] as const;
    }),
  );
  const mates = derived.mates || [];
  // The two ports each mate puts face to face, both ways.
  const matedTo = new Map<string, string>();
  for (const mate of mates)
    for (const [a, b] of mate.pairs || []) {
      matedTo.set(a, b);
      matedTo.set(b, a);
    }
  const findings = derived.findings || [];
  const diagnostics = derived.diagnostics || [];
  // Signals and channels as the build derived them, and what each pin and
  // connection carries: a port's or a connection's id to the signal and
  // the field of it. What carries nothing is absent.
  const signals = new Map((derived.signals || []).map(one => [one.id, one]));
  const channels = new Map((derived.channels || []).map(one => [one.id, one]));
  const carried = new Map(entries(derived.carried));
  // The signals with a field on each node, in the build's order.
  const nodeSignals = new Map<string, string[]>();
  for (const signal of signals.values())
    for (const {node} of signal.fields || []) {
      const on = nodeSignals.get(node) || [];
      if (!on.includes(signal.id)) on.push(signal.id);
      nodeSignals.set(node, on);
    }
  return {
    design,
    instances,
    ports,
    nets,
    connections,
    nodes,
    netNode,
    instancePorts,
    joins,
    joined,
    conductors,
    mounted,
    atPort,
    netConnections,
    cables,
    harnesses,
    systems,
    arrangements,
    boards,
    scenes,
    boundaries,
    boundaryScopes,
    ioFields,
    mates,
    matedTo,
    findings,
    diagnostics,
    signals,
    channels,
    carried,
    nodeSignals,
  };
}
// What a port or a connection carries, `{signal, field}`, with the
// signal's record; null where it carries nothing.
function carriedBy(idx: Index, id: string): {signal: Signal; field: string} | null {
  const one = idx.carried?.get(id),
    signal = one && idx.signals.get(one.signal);
  return signal ? {signal, field: one!.field} : null;
}
// The signals with a field on the node a net is on, each with the field
// (or fields) it has there.
function signalsOnNode(idx: Index, net: string): {signal: Signal; field: string}[] {
  const node = idx.netNode.get(net)?.id;
  return (lookup(idx.nodeSignals, node) || [])
    .map(id => idx.signals.get(id)!)
    .map(signal => ({
      signal,
      field: signal.fields
        .filter(one => one.node === node)
        .map(one => one.field)
        .join(" · "),
    }));
}
// Everything that carries a signal, any field of it: its ports and its
// connections, and the nets whose every port carries it. A net with one
// port that does not, a rail with every return on it, is not the
// signal's.
function signalMembers(idx: Index, id: string) {
  const ports = new Set<string>(),
    connections = new Set<string>(),
    nets = new Set<string>();
  for (const [what, one] of idx.carried || []) {
    if (one.signal !== id) continue;
    if (idx.ports.has(what)) ports.add(what);
    else if (idx.connections.has(what)) connections.add(what);
  }
  const touched = new Set(
    [
      ...[...ports].map(port => idx.ports.get(port)!.net),
      ...[...connections].map(one => idx.connections.get(one)!.net),
    ].filter(Boolean),
  );
  for (const net of touched) {
    const on = portsByNet(idx).get(net) || [];
    if (on.length && on.every(port => ports.has(port.id))) nets.add(net);
  }
  return {ports, connections, nets};
}
// The channels a part states, or those of everything in a module, its
// own among them, in the build's order.
const channelsIn = (idx: Index, path: string): Channel[] =>
  [...(idx.channels?.values() || [])].filter(one => within(one.instance, path));
// Collect the parts a trace reaches once, instead of scanning all
// highlighted ports for every box on a drawing.
function tracedParts(idx: Index | null, ports: ReadonlySet<string>, domains: ReadonlySet<string>) {
  const paths = new Set<string>();
  if (idx)
    for (const id of ports) {
      const port = idx.ports.get(id);
      if (!port || !domains.has(port.domain)) continue;
      for (let at: string | null | undefined = port.instance; at && !paths.has(at); at = idx.instances.get(at)?.parent)
        paths.add(at);
    }
  return paths;
}
// The nodes being followed, by id: the node of every net the shell
// highlights. A board's copper and a scene's solids name nodes, so this is
// how they are lit with the trace the schematic draws.
function followedNodes(idx: Pick<Index, "netNode">, highlight: {nets: Iterable<string>}): Set<string> {
  const nodes = new Set<string>();
  for (const net of highlight.nets) {
    const node = idx.netNode.get(net);
    if (node) nodes.add(node.id);
  }
  return nodes;
}
// The net a node is followed by: the one its id names, else its first.
function netOfNode(idx: Pick<Index, "nodes">, node: string): string | null {
  const record = idx.nodes.get(node);
  if (!record) return null;
  const own = node.replace(/^node:/, "");
  return record.nets.includes(own) ? own : record.nets[0] || null;
}
/** A view of a rack's sheet: an elevation with its posts and the units
 * numbered beside them, or a side or the door, in mm of the sheet. */
export interface RackView {
  id: string;
  title: string;
  x: number;
  y: number;
  width: number;
  height: number;
  units?: number;
  unit?: number;
  post?: number;
  postWidth?: number;
}
/** A unit on a rack's posts, or a panel's plate in it, centred at `at`. */
export interface RackBox {
  id: string;
  kind: "unit" | "plate";
  at: [number, number];
  width: number;
  height: number;
  plate?: string;
  label?: string;
  part?: JsonValue;
  instance?: string;
}
/** What a Layout sheet draws to scale: a cabinet's arrangement, or a
 * rack's views laid side by side in the same records. */
export type Arranged = Arrangement & {rack?: boolean; sheets?: RackView[]; units?: RackBox[]};

// A rack as one sheet, in mm, as a cabinet's arrangement is drawn: its
// front elevation, its rear elevation as seen from the rear, then its
// sides and its door, side by side. The build placed everything in the
// rack's frame (x across the opening, y up from U1, z back); this only
// lays those views out next to each other. Each plate keeps its own
// coordinates, moved to where its view puts its top left corner, so its
// rails, ducts, parts and the wires routed on it are the build's. The
// EIA-310 sizes are pf-cabinet's: a unit, the opening between the posts,
// a panel across its ears, and how far outside the opening each post's
// holes are.
const RACK_U = 44.45,
  OPENING = 450,
  PANEL_WIDTH = 482.6,
  POST = 7.55,
  POST_WIDTH = 16,
  SHEET_GAP = 260;
const mmValue = (value: JsonValue | undefined): number | undefined => {
  if (typeof value === "number") return value;
  if (value && typeof value === "object" && !Array.isArray(value) && typeof value.value === "number")
    return value.value;
  return undefined;
};
function rackSheet(rack: Rack): Arranged {
  const H = rack.units * RACK_U;
  const sheets: RackView[] = [],
    units: RackBox[] = [];
  const rails: NonNullable<Arrangement["rails"]> = {},
    ducts: NonNullable<Arrangement["ducts"]> = {},
    placed: Arrangement["placed"] = {};
  const items: NonNullable<Arrangement["items"]> = [],
    estimates: NonNullable<Arrangement["estimates"]> = [];
  let x = 0;
  const view = (id: string, title: string, width: number, top = 0, height = H, posts = false): RackView => {
    const sheet: RackView = {
      id,
      title,
      x,
      y: top,
      width,
      height,
      ...(posts ? {units: rack.units, unit: RACK_U, post: POST, postWidth: POST_WIDTH} : {}),
    };
    sheets.push(sheet);
    x += width + SHEET_GAP;
    return sheet;
  };
  const plates = Object.entries(rack.plates || {}).filter(
    (entry): entry is [string, NonNullable<(typeof entry)[1]>] => entry[1] !== undefined,
  );
  const front = view("front", "Front", OPENING, 0, H, true);
  const rear =
    (rack.elevation || []).some(unit => unit.side === "rear") || plates.some(([id]) => id.startsWith("rear-"))
      ? view("rear", "Rear, seen from the rear", OPENING, 0, H, true)
      : null;
  // A side or the door is its plate, centred on the units as the build
  // centred it.
  const plateViews: Record<string, RackView> = {};
  for (const [id, title] of [
    ["left", "Left side, seen from outside"],
    ["right", "Right side, seen from outside"],
    ["door", "Door, its inside"],
  ]) {
    const plate = rack.plates?.[id];
    if (!plate?.arrangement.panel) continue;
    plateViews[id] = view(
      id,
      title,
      plate.arrangement.panel.width,
      H - plate.frame.origin[1],
      plate.arrangement.panel.height,
    );
  }
  // Where a point of the rack is drawn in a view of its posts.
  const onSide = (side: string) => (side === "rear" && rear ? rear : front);
  const toView = (sheet: RackView, p: number[]): [number, number] =>
    sheet.id === "rear" ? [sheet.x + OPENING - p[0], H - p[1]] : [sheet.x + p[0], H - p[1]];
  // Each plate: its own coordinates, moved to where its top left corner is
  // drawn.
  for (const [id, plate] of plates) {
    const arranged = plate.arrangement,
      frame = plate.frame;
    const sheet = plateViews[id] || onSide(id.startsWith("rear-") ? "rear" : "front");
    const [ox, oy] = plateViews[id] ? [sheet.x, sheet.y] : toView(sheet, frame.origin);
    const at = ([px, py]: [number, number] | number[]): [number, number] => [ox + px, oy + py];
    if (arranged.panel && !plateViews[id])
      units.push({
        id: `${id}:plate`,
        kind: "plate",
        plate: id,
        at: at([arranged.panel.width / 2, arranged.panel.height / 2]),
        width: arranged.panel.width,
        height: arranged.panel.height,
      });
    for (const [rid, rail] of Object.entries(arranged.rails || {})) if (rail) rails[rid] = {...rail, at: at(rail.at)};
    for (const [did, duct] of Object.entries(arranged.ducts || {}))
      if (duct) ducts[did] = {...duct, from: at(duct.from), to: at(duct.to)};
    for (const item of arranged.items || []) items.push({...item, at: at(item.at)});
    for (const [path, one] of Object.entries(arranged.placed || {})) if (one) placed[path] = {...one, at: at(one.at)};
    for (const one of arranged.estimates || []) estimates.push({...one, route: (one.route || []).map(p => at(p))});
  }
  // Each unit on the posts, from its lowest unit up: its outline across
  // its ears, and the component it is, where it is one.
  for (const unit of rack.elevation || []) {
    const sheet = onSide(unit.side);
    const bottom = (unit.at - 1) * RACK_U,
      tall = unit.units * RACK_U;
    const centre = toView(sheet, [OPENING / 2, bottom + tall / 2]);
    units.push({
      id: unit.id,
      kind: "unit",
      at: centre,
      width: PANEL_WIDTH,
      height: tall,
      part: unit.part,
      instance: unit.instance,
      label: unit.units > 1 ? `U${unit.at}–U${unit.at + unit.units - 1}` : `U${unit.at}`,
    });
    if (unit.instance) {
      const part = unit.part && typeof unit.part === "object" && !Array.isArray(unit.part) ? unit.part : {};
      placed[unit.instance] = {
        at: centre,
        width: Math.min(mmValue(part.width) || PANEL_WIDTH, PANEL_WIDTH),
        height: mmValue(part.height) || tall - 0.79,
      };
    }
  }
  // What stands on each shelf, seen from the side its shelf is on.
  for (const [id, shelf] of Object.entries(rack.shelves || {})) {
    if (!shelf) continue;
    const sheet = onSide(id.startsWith("rear-") ? "rear" : "front");
    for (const part of shelf.stacks.flatMap(stack => stack.parts))
      placed[part.path] = {
        at: toView(sheet, part.at),
        width: part.size[0] ?? undefined,
        height: part.size[1] ?? undefined,
      };
  }
  return {
    assembly: rack.assembly,
    rack: true,
    sheets,
    units,
    rails,
    ducts,
    placed,
    items,
    estimates,
    unplaced: rack.unplaced || [],
    absent: rack.absent || [],
    source: "Elevation stated on the sheet",
  };
}

/** The front view the build projected for a solid, a part type's or a
 * library part's: the one of its file seen in the same frame and at the
 * same detail. */
function solidView(design: Built, solid: JsonValue | undefined): FrontView | null {
  if (!solid || typeof solid !== "object" || Array.isArray(solid) || typeof solid.file !== "string") return null;
  const same = (a: JsonValue | number[] | undefined, b: JsonValue | number[] | undefined) =>
    Array.isArray(a) &&
    Array.isArray(b) &&
    a.length === 3 &&
    b.length === 3 &&
    a.every((v, k) => Math.abs((mmValue(v) ?? Number.NaN) - (mmValue(b[k]) ?? Number.NaN)) < 1e-9);
  const detail = typeof solid.detail === "string" ? solid.detail : "calm";
  const found = (design.layouts?.views?.[solid.file] || []).find(
    one =>
      same(one.right, solid.right) &&
      same(one.up, solid.up) &&
      same(one.origin, solid.origin) &&
      (one.detail || "calm") === detail,
  );
  return found?.view || null;
}

// Whether an assembly has a formboard or an arrangement to draw.
const laidOut = (idx: Index, path: string) => idx.harnesses.has(path) || idx.arrangements.has(path);
// Whether two accesses are the two halves of a mated pair: the build derived
// a mate between the components behind them.
function mated(idx: Index, a: Access | null | undefined, b: Access | null | undefined) {
  if (!a || !b) return false;
  const owns = (access: Access, path: string) => (access.owners || []).includes(path);
  return idx.mates.some(
    mate => mate.connectors.some(path => owns(a, path)) && mate.connectors.some(path => owns(b, path)),
  );
}
// What a boundary access is called on a drawing: the physical group where one
// is declared, and the interface itself where none is.
const boundaryName = (access: Access) =>
  access.endpoint ? `${localName(access.endpoint.instance)}.${access.endpoint.name}` : access.io;
const ACCESS_KINDS: Record<string, string> = {
  interface: "Interface",
  connector: "Connector",
  terminals: "Terminals",
  leads: "Leads",
  entry: "Entry",
  pads: "Pads",
  port: "Port",
};
// Access kinds are library vocabulary: known ones read as written here, any
// other as the library spelled it.
const accessKind = (kind: string | null | undefined) => ACCESS_KINDS[String(kind)] || humanize(kind) || "Interface";
const boundariesOf = (idx: Index, scope: string): Access[] => idx.boundaryScopes.get(scope) || [];
// The ports an access actually exposes, in the group's own order. The
// others stay in `ports`: a connector does not lose a pin by not using it.
const exposedPorts = (access: Access) =>
  access.ports.filter(entry => entry.field !== undefined && entry.field !== null);
// The physical views an instance's type defines, in authored order. A view
// named by an instance but absent from the graph is reported rather than
// dropped: a missing drawing is a fact about the design, not a blank panel.
function views(idx: Index, path: string): (ViewDef | MissingView)[] {
  const instance = idx.instances.get(path);
  return (shown(instance).representations || []).map(
    (id): ViewDef | MissingView => viewDef(idx.design, instance, id) || {id, missing: true},
  );
}
// The ports on a net: those the net is the net of, and, for a part's own
// net, the pins it joins.
const portsOn = (idx: Index, net: string): string[] => [
  ...new Set([
    ...(portsByNet(idx).get(net) || []).map(p => p.id),
    ...(idx.joins.has(net) ? idx.nets.get(net)!.ports || [] : []),
  ]),
];
// Resolve references by their indexes. Encoded IDs are opaque, including
// local layout IDs.
function subject(idx: Index, ref: string | Reference): Subject {
  if (typeof ref === "string") {
    // An end of a connection, `<connection>#a`, is about that connection.
    const end = ref.match(/^(.*)#[ab]$/);
    const id = end && idx.connections.has(end[1]) ? end[1] : ref;
    const kind = kinds.find(kind => idx[kind].has(id));
    ref = {kind, id};
  }
  const {kind, id, scope} = ref;
  let record: unknown = kind && kind !== "sections" && kind !== "branches" ? idx[kind].get(id) : undefined,
    owners: string[] = [],
    nets: string[] = [];
  const port = kind === "ports" ? idx.ports.get(id) : undefined,
    connection = kind === "connections" ? idx.connections.get(id) : undefined,
    node = kind === "nodes" ? idx.nodes.get(id) : undefined;
  const known = (path: string | undefined): path is string => !!path;
  if (kind === "instances" && record) {
    owners = [id];
    nets = idx.design.ports.filter(p => within(p.instance, id)).map(p => p.net);
  } else if (port) {
    owners = [port.instance];
    nets = [port.net];
  } else if (connection) {
    const one = idx.conductors.get(id);
    owners = [
      connection.owner,
      ...(["a", "b"] as const).flatMap(end => (one?.[end]?.lands || []).map(port => idx.ports.get(port)?.instance)),
    ].filter(known);
    nets = [connection.net];
  } else if ((kind === "nets" || kind === "nodes") && record) {
    nets = node ? node.nets : [id];
    owners = nets
      .flatMap(net => [idx.nets.get(net)?.owner, ...portsOn(idx, net).map(port => idx.ports.get(port)?.instance)])
      .filter(known);
  } else if ((kind === "sections" || kind === "branches") && scope) {
    const drawn = loom(idx, scope);
    const section = kind === "sections" ? drawn?.sections.find(one => one.id === id) : undefined;
    record = kind === "sections" ? section : drawn?.points.find(one => one.kind === "branch" && one.id === id);
    if (record) {
      owners = section ? section.carries || [] : [];
      nets = owners.flatMap(owner => idx.design.ports.filter(p => within(p.instance, owner)).map(p => p.net));
    }
  }
  return {
    ...ref,
    resolved: !!record,
    owners: [...new Set(owners)].sort(),
    domains: [...new Set(nets.map(net => idx.nets.get(net)?.domain).filter(known))].sort(),
  };
}
function findingInfo(idx: Index, finding: Finding) {
  const subjects = (finding.subjects || []).map(ref => subject(idx, ref));
  // A connection a finding covers is in the module that owns it.
  const covered = (finding.coverage?.length ? finding.coverage : subjects.flatMap(one => one.owners)).map(
    path => idx.connections.get(path)?.owner || path,
  );
  const coverage = [...new Set(covered)].filter(path => idx.instances.has(path)).sort();
  const domains = Array.isArray(finding.domains)
    ? finding.domains
    : [...new Set(subjects.flatMap(one => one.domains))].sort();
  return {subjects, coverage, domains};
}
function findings(idx: Index | null | undefined, path: string): Finding[] {
  if (!idx) return [];
  return idx.findings.filter(finding => {
    const info = findingInfo(idx, finding);
    // Unresolved references remain visible at root; no guessed owner
    // silently distributes a check to unrelated child hardware.
    return path === idx.design.root || info.coverage.some(owner => within(owner, path));
  });
}
function verdict(list: readonly {outcome: Outcome}[]): Verdict {
  const count = (outcome: Outcome) => list.filter(finding => finding.outcome === outcome).length;
  const counts = {
    pass: count("pass"),
    fail: count("fail"),
    advisory: count("advisory"),
    insufficient: count("insufficient"),
    "not-applicable": count("not-applicable"),
  };
  return {
    ...counts,
    state: counts.fail
      ? "fail"
      : counts.advisory
        ? "advisory"
        : counts.insufficient
          ? "insufficient"
          : counts.pass
            ? "pass"
            : counts["not-applicable"]
              ? "not-applicable"
              : "none",
  };
}
// What changed between two builds, record by record. An instance whose
// record is the same is still changed when a drawing it names was redrawn.
function compare(before: Built | null | undefined, after: Built): Changes {
  const of = (kind: Kind) => {
    const changes = new Map<string, Change>();
    const old = new Map(records(before, kind).map(r => [key(kind, r), r]));
    const now = new Map(records(after, kind).map(r => [key(kind, r), r]));
    if (!before) return changes;
    for (const [id, record] of now) {
      if (!old.has(id)) changes.set(id, "added");
      else if (
        stable(record) !== stable(old.get(id)) ||
        // Only an instance names drawings; `kind` says this record is one.
        (kind === "instances" &&
          stable(presented(before, old.get(id) as Instance)) !== stable(presented(after, record as Instance)))
      )
        changes.set(id, "changed");
    }
    for (const id of old.keys()) if (!now.has(id)) changes.set(id, "removed");
    return changes;
  };
  return {
    instances: of("instances"),
    ports: of("ports"),
    nets: of("nets"),
    connections: of("connections"),
    nodes: of("nodes"),
  };
}
// Both builds as one design, so a comparison can draw what was removed
// beside what is current. Every record is kept by its identity, the
// current one winning where both have it.
function union(before: Built | null | undefined, after: Built): Built {
  const merge = <T>(a: readonly T[] = [], b: readonly T[] = [], id: (one: T) => string): T[] => {
    const kept = new Map(a.map(one => [id(one), one]));
    for (const one of b) kept.set(id(one), one);
    return [...kept.values()].sort((x, y) => id(x).localeCompare(id(y)));
  };
  const was: Partial<Derived> = before?.derived || {},
    now: Partial<Derived> = after.derived || {};
  const result: Built = {
    ...after,
    types: {...before?.types, ...after.types},
    // A build written without part of its derived section keeps it absent.
    derived: {
      ...now,
      nodes: merge(was.nodes, now.nodes, one => one.id),
      conductors: merge(was.conductors, now.conductors, one => one.id),
      harnesses: merge(was.harnesses, now.harnesses, one => one.assembly),
      systems: merge(was.systems, now.systems, one => one.assembly),
      arrangements: merge(was.arrangements, now.arrangements, one => one.assembly),
      racks: merge(was.racks, now.racks, one => one.assembly),
      mates: merge(was.mates, now.mates, one => one.id),
    } as Derived,
  };
  result.instances = merge(before?.instances, after.instances, one => key("instances", one));
  result.ports = merge(before?.ports, after.ports, one => key("ports", one));
  result.nets = merge(before?.nets, after.nets, one => key("nets", one));
  result.connections = merge(before?.connections, after.connections, one => key("connections", one));
  // Boundary access is resolved within one build and never across two, so
  // the union keeps whole resolved answers rather than merging their parts.
  // A removed connector keeps its own old ports instead of borrowing the
  // ports of whatever now stands in its place.
  const access = (design: Built, byPath: ReadonlyMap<string, Instance>) =>
    accessOf(design, design.derived || {}, byPath);
  const pathsOf = (design: Built) => new Map(design.instances.map(one => [one.path, one]));
  unionAccess.set(
    result,
    merge(before ? access(before, pathsOf(before)) : [], access(after, pathsOf(after)), one => one.id),
  );
  // Removed hardware keeps the drawing it had. Where its type has since been
  // redrawn, the old symbol is written into the instance itself.
  const current = new Set(after.instances.map(one => one.path));
  result.instances = result.instances.map((instance): Instance => {
    const uses = shown(instance).symbol;
    if (current.has(instance.path) || !uses) return instance;
    const symbol = Object.fromEntries(
      Object.entries(uses).map(([view, use]) => {
        const def = symbolDef(before, instance, use);
        return [
          view,
          def && stable(def) !== stable(symbolDef(result, instance, use)) ? {...use, definition: def} : use,
        ];
      }),
    );
    return {...instance, aspects: {...instance.aspects, presentation: {...shown(instance), symbol}}};
  });
  return result;
}
// Authored prose is plain text. Blank lines separate paragraphs; other line
// breaks are the author's and are preserved by the viewer.
function paragraphs(doc: unknown): string[] {
  return String(doc || "")
    .split(/\n\s*\n/)
    .map(part => part.replace(/^\n+|\n+$/g, ""))
    .filter(Boolean);
}
function changedKeys(before: object | null | undefined, after: object | null | undefined): string[] {
  const names = new Set([...Object.keys(before || {}), ...Object.keys(after || {})]);
  const field = (one: object | null | undefined, name: string) => (isRecord(one) ? one[name] : undefined);
  return [...names].filter(name => stable(field(before, name)) !== stable(field(after, name))).sort();
}
// Instances by name, tag, part number or what they are; the nets a sheet
// stated or a connection implies, by name; and connections by designator.
// A part's own nets are found through the part.
function search(idx: Index, query: string): {kind: Kind; id: string}[] {
  const q = query.trim().toLowerCase();
  if (!q) return [];
  const has = (...values: unknown[]) =>
    values.some(v =>
      String(v || "")
        .toLowerCase()
        .includes(q),
    );
  return [
    ...idx.design.instances
      .filter(i => has(i.path, i.attributes?.tag, aspects(i).part?.mpn, identity(i).type, identity(i).purpose))
      .map(i => ({kind: "instances" as const, id: i.path})),
    ...idx.design.nets
      .filter(n => !idx.joins.has(n.id) && has(n.name, n.id))
      .map(n => ({kind: "nets" as const, id: n.id})),
    ...records(idx.design, "connections")
      .filter(c => c.by !== "mate" && has(connectionName(idx, c.id), c.id))
      .map(c => ({kind: "connections" as const, id: c.id})),
  ];
}
// A module has one logical lead per net, even when several fields name
// it. The projection separates the physical landings of visible wires.
const ioLeads = (idx: Index, instance: Instance | null | undefined): IoLead[] => {
  const fields = new Map<string, string[]>();
  for (const [name, net] of Object.entries(ioOf(instance))) {
    if (!fields.has(net)) fields.set(net, []);
    fields.get(net)!.push(name);
  }
  return [...fields].map(([net, names]) => ({
    name: names[0]!,
    names,
    net,
    field: ioField(names[0]!),
    ...(names.length > 1 ? {shown: idx.nets.get(net)?.name || names[0]!} : {}),
  }));
};
// A split always has a last piece.
const localName = (path: string): string => String(path).split("/").at(-1)!;
// The circuit a conductor belongs to: the field both of its ends agree on,
// so `back.rtd1_p` meeting `a.rtd1_p` reads as `rtd1_p`. Ends that disagree
// fall back to the net's own name rather than inventing a shared circuit.
// Ends naming the same field in full keep it whole, so the cabinet's
// `analog.c1` and `actuators.c1` stay two circuits on the overview.
function circuitName(idx: Index, ends: readonly unknown[], nets: readonly string[], scope?: string | null): string {
  if (ends[0] && String(ends[0]) === String(ends[1])) return String(ends[0]);
  const [a, b] = ends.map(name => String(name).split(".").at(-1));
  if (a && a === b) return a;
  return netName(idx, nets[0], scope).replace(/^io\./, "");
}
// What a net is called where it is being read. A net a module was handed,
// or had made for its io, is inside that module the io field it is:
// `x10.loop_p` in the cabinet, whatever its owner calls it one level up.
function netName(idx: Index, net: string, scope?: string | null): string {
  return (scope && idx.ioFields?.get(scope)?.get(net)) || idx.nets.get(net)?.name || net;
}
// A cable is a part with no ports of its own: its conductors are
// connections that name it. It is bought, cut and pulled as one piece, and
// runs between places without being one, so no drawing draws it as a box
// and it has no layout of its own to open.
const carries = (idx: Index, path: string) => idx.cables.has(path);
// The net a connection builds.
const netOf = (idx: Index, one: IndexedConductor) => idx.connections.get(one.id)?.net || one.a?.net || one.b?.net;
// Ports joined without a connection, as the open check joins them: through
// a part's own net, or through a net whose every port is joined by mounting
// (a bridge pushed into a terminal, a rail foot), which its type names as
// a construction port. Each port maps to the first port of its group.
const grouped = new WeakMap<Index, Map<string, string>>(),
  byNets = new WeakMap<Index, Map<string, Port[]>>();
function portsByNet(idx: Index): Map<string, Port[]> {
  if (!byNets.has(idx)) {
    const map = new Map<string, Port[]>();
    for (const port of idx.design.ports) {
      if (!map.has(port.net)) map.set(port.net, []);
      map.get(port.net)!.push(port);
    }
    byNets.set(idx, map);
  }
  return byNets.get(idx)!;
}
function groups(idx: Index, closed?: ReadonlyMap<string, string>): Map<string, string> {
  if (!closed && grouped.has(idx)) return grouped.get(idx)!;
  const root = new Map(idx.design.ports.map(port => [port.id, port.id]));
  const find = (id: string) => {
    while (root.get(id) !== id) id = root.get(id)!;
    return id;
  };
  const join = (a: string, b: string) => {
    const x = find(a),
      y = find(b);
    // biome-ignore lint/complexity/useMathMinMax: port ids are strings, ordered as strings
    if (x !== y) root.set(x < y ? y : x, x < y ? x : y);
  };
  for (const [id] of idx.joins) {
    const [first, ...others] = (idx.nets.get(id)!.ports || []).filter(port => root.has(port));
    for (const port of others) join(first, port);
  }
  for (const ports of portsByNet(idx).values())
    if (ports.length > 1 && ports.every(port => idx.mounted(port)))
      for (const port of ports.slice(1)) join(ports[0].id, port.id);
  // In a closed module the viewer also hides the wires between its
  // parts. Only a path wholly inside the box can join two of its pins.
  if (closed)
    for (const one of idx.conductors.values()) {
      if (one.a.lands.length !== 1 || one.b.lands.length !== 1) continue;
      const [a, b] = [one.a.lands[0], one.b.lands[0]];
      const box = lookup(closed, idx.ports.get(a)?.instance);
      if (box && box === lookup(closed, idx.ports.get(b)?.instance)) join(a, b);
    }
  const result = new Map([...root.keys()].map(id => [id, find(id)]));
  if (!closed) grouped.set(idx, result);
  return result;
}
// What one place made of several ports is called: one name, the range of
// its markings where they are numbered in a run (1–4), else the first and
// last (A1…A3), since a list of names reads as several places.
function placeName(names: readonly (string | undefined)[]): string {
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
function componentLeads(idx: Index, path: string): ComponentLead[] {
  const inside = new Map<string, string>();
  for (const [id] of idx.joins)
    if (idx.nets.get(id)!.owner === path)
      for (const port of idx.nets.get(id)!.ports || []) if (!inside.has(port)) inside.set(port, id);
  const leads = new Map<string, ComponentLead>();
  const alone = (port: Port) =>
    !(portsByNet(idx).get(port.net) || []).some(other => other.instance !== port.instance) && !idx.atPort.has(port.id);
  for (const port of idx.instancePorts.get(path) || []) {
    if (idx.mounted(port) && alone(port)) continue;
    const key = inside.has(port.id) ? `${inside.get(port.id)}|${port.net}` : port.id;
    if (!leads.has(key)) leads.set(key, {box: path, name: port.name, field: port.name, net: port.net, ports: []});
    leads.get(key)!.ports.push(port.id);
  }
  // A terminal's clamping points are one node, but each wire lands in its
  // own: the field wire in one, the cabinet wire or the bus on in another.
  // Drawn as one place, the wires would meet in a junction outside the
  // block rather than end where they are clamped. So each port a conductor
  // lands on is a place of its own, named by it. A free clamping point
  // beside them is not drawn, as an empty jumper slot is not: nothing is
  // connected there, and the part's table still lists it.
  return [...leads.values()].flatMap(lead => {
    const landed = lead.ports.filter(port => idx.atPort.has(port));
    if (landed.length < 2) return [lead];
    return landed.map(port => {
      const name = idx.ports.get(port)!.name;
      return {...lead, name, field: name, ports: [port]};
    });
  });
}
// One sheet of a scope: its children as boxes, and one line per
// connection between them, labelled with what is built. Where no
// connection joins the ports of a net here, the net itself is drawn: a
// line from one piece of it to each other piece. A cable is no box; its
// conductors are the lines.
// Whether a module is drawn open on its parent's sheet: a frame with its
// children inside. Show distributed functions across their locations by
// default. A sheet may choose BOX or FRAME, and the reader may override
// either in place. Products stay closed until the reader opens them.
// Where a module's sheet lives, the project or a library, changes nothing
// here: a library's module is opened and entered like any other.
function drawnOpen(idx: Index, path: string, opened?: Opened | null): boolean {
  const instance = idx.instances.get(path);
  if (instance?.kind !== "module") return false;
  if (opened?.has(path)) return opened.get(path)!;
  const meta = aspects(instance);
  if (meta.assembly) return false;
  const draw = shown(instance).draw;
  return draw ? draw === "frame" : !!meta["pf.function"];
}
// Only exact io nets carry a device onto a function sheet. Following an
// entire connected node here would cross connectors, jumpers and products.
// A product contributes its public fields and hides all its internal parts.
function sharedDevices(idx: Index, scope: Instance | undefined) {
  const shared = new Map<string, {signals: Set<string>; references: Set<string>}>();
  const product = (part: Instance) => aspects(part).assembly || aspects(part)["pf.product"];
  if (scope?.kind !== "module" || product(scope) || boardOf(idx, scope.path)) return shared;
  const above = (part: Instance) => idx.instances.get(sheetOf(part) || "");
  const ancestors = new Set<string>();
  for (let at = above(scope); at; at = above(at)) {
    ancestors.add(at.path);
    if (product(at)) break;
  }
  const io = new Set(Object.values(ioOf(scope)));
  const channels = new Set([...idx.channels.values()].map(channel => channel.instance));
  // A common reference terminates at the sheet edge. A device reached
  // on another signal may still need that reference for its channel.
  const reference = (id: string) => /^(?:pe|gnd|ground|dc[0-9]+v|ac-[ln])(?:-|$)/i.test(idx.nets.get(id)?.class || "");
  for (const net of io) {
    if (reference(net)) continue;
    for (const pin of portsByNet(idx).get(net) || []) {
      let device = idx.instances.get(pin.instance);
      if (!device || belongs(idx, device.path, scope.path)) continue;
      // Walk authoring sheets, never the physical location tree. A card
      // may have been declared in a sibling infrastructure function.
      let at = above(device);
      while (at && !ancestors.has(at.path)) {
        if (product(at)) device = at;
        at = above(at);
      }
      if (!at) continue;
      const module = device.kind === "module";
      if (module && !Object.values(ioOf(device)).includes(net)) continue;
      const channel = channels.has(device.path) || typeRecord(idx.design, device.type)?.units;
      if (!channel && (!ancestors.has(sheetOf(device) || "") || idx.nets.get(net)?.domain !== "electrical")) continue;
      if (!shared.has(device.path)) shared.set(device.path, {signals: new Set(), references: new Set()});
      shared.get(device.path)!.signals.add(net);
    }
  }
  for (const channel of idx.channels.values()) {
    const visible = shared.get(channel.instance);
    if (!visible) continue;
    const fields = channel.fields.map(field => ({
      port: field.port,
      net: field.port ? idx.ports.get(field.port)?.net : field.net,
    }));
    if (!fields.some(({net}) => net && visible.signals.has(net))) continue;
    // Two channels may share a return net on different terminals. Draw
    // only this channel's terminal and retain the supply flag.
    for (const {net, port} of fields) if (port && net && io.has(net) && reference(net)) visible.references.add(port);
  }
  return shared;
}

function project(idx: Index, scope: string, opened?: Opened | null): Projection {
  if (aspects(idx.instances.get(scope))["pf.location"]) return {boxes: [], sockets: new Map(), edges: [], frames: []};
  // What stands on this sheet: the scope's children, and the children of
  // every module drawn open, inside its frame.
  const frames: Frame[] = [],
    children: Instance[] = [],
    frameOf = new Map<string, string | null>();
  const stand = (parent: string, frame: string | null) => {
    for (const one of idx.design.instances.filter(i => onSheet(idx, parent, i) && !carries(idx, i.path))) {
      if (drawnOpen(idx, one.path, opened)) {
        frames.push({id: one.path, instance: one, frame});
        stand(one.path, one.path);
      } else {
        children.push(one);
        frameOf.set(one.path, frame);
      }
    }
  };
  stand(scope, null);
  const framed = new Set(frames.map(frame => frame.id));
  // A sheet's functions frame its parts wherever the sheet is drawn: on
  // its own sheet, and inside its frame where it is drawn open. A part
  // stands in its function's frame, and a module drawn open in one is
  // framed by it.
  const inFunction = new Map<string, string>();
  for (const host of [scope, ...framed])
    (aspects(idx.instances.get(host)).functions || []).forEach((one, n) => {
      const id = `function:${host}#${n}`;
      frames.push({
        id,
        function: {name: one.name, doc: one.doc || null, host, parts: one.parts || []},
        frame: host === scope ? null : host,
      });
      for (const part of one.parts || []) inFunction.set(part, id);
    });
  for (const frame of frames) if (inFunction.has(frame.id)) frame.frame = inFunction.get(frame.id)!;
  for (const [part, id] of inFunction) if (frameOf.has(part)) frameOf.set(part, id);
  const scopeInstance = idx.instances.get(scope);
  const shared = sharedDevices(idx, scopeInstance);
  for (const path of shared.keys()) children.push(idx.instances.get(path)!);
  const supplied = new Set([...shared.values()].flatMap(({signals}) => [...signals]));
  // Opening a component shows that component, including its own ports and
  // continuity. An empty child list does not mean the hardware is absent.
  if (!children.length && scopeInstance?.kind === "component") children.push(scopeInstance);
  // One boundary box per io group, so a harness can leave the sheet at both
  // ends instead of folding every lead back into a single off-page box.
  const boundaryLeads = (
    scopeInstance?.kind === "component" ? [] : ioLeads(idx, scopeInstance).filter(lead => !supplied.has(lead.net))
  ).map(
    (lead): Lead => ({
      ...lead,
      box: `@boundary:${lead.field}`,
    }),
  );
  const boundaries = [...new Set(boundaryLeads.map(lead => lead.box))].map(
    (id): Box => ({
      id,
      instance: scopeInstance,
      boundary: true,
      field: id.slice("@boundary:".length),
      sockets: [],
    }),
  );
  const owner = new Map<string, string>();
  for (const child of children)
    for (const i of idx.design.instances)
      if (within(i.path, child.path) || (aspects(child)["pf.function"] && belongs(idx, i.path, child.path)))
        owner.set(i.path, child.path);
  // A part its type draws as a connection, a tee, is no box: its ports
  // meet at one point, as lines do, and it carries no name.
  const boxes = children.map(
    (instance): Box => ({
      id: instance.path,
      instance,
      sockets: [],
      frame: frameOf.get(instance.path),
      ...(shared.has(instance.path) ? {shared: true} : {}),
      ...(instance.kind === "component" && shown(instance).draw === "connection" ? {junction: true} : {}),
    }),
  );
  boxes.unshift(...boundaries);
  const byId = new Map(boxes.map(box => [box.id, box]));
  const leads: Lead[] = [];
  for (const box of boxes) {
    if (box.boundary) leads.push(...boundaryLeads.filter(lead => lead.box === box.id));
    else {
      const visible = shared.get(box.id);
      const all: Lead[] =
        box.instance!.kind === "component"
          ? componentLeads(idx, box.id)
          : ioLeads(idx, box.instance).map(lead => ({...lead, box: box.id}));
      for (const lead of all) {
        if (!visible || visible.signals.has(lead.net)) leads.push(lead);
        else {
          const ports = lead.ports?.filter(id => visible.references.has(id));
          if (ports?.length) leads.push({...lead, ports});
        }
      }
    }
  }
  // A retained module may have lost io fields in a comparison. Preserve those
  // ports using actual cross-boundary net memberships.
  for (const box of boxes.filter(b => !b.boundary && !b.shared && b.instance?.kind === "module")) {
    const exposed = new Set(leads.filter(lead => lead.box === box.id).map(lead => lead.net));
    for (const port of idx.design.ports.filter(p => within(p.instance, box.id))) {
      if (exposed.has(port.net)) continue;
      if (!idx.design.ports.some(p => p.net === port.net && !within(p.instance, box.id))) continue;
      const name = `${port.instance.slice(box.id.length + 1)}:${port.name}`;
      leads.push({box: box.id, name, field: name, net: port.net});
      exposed.add(port.net);
    }
  }
  const byNet = new Map<string, Lead[]>();
  for (const lead of leads) {
    if (!byNet.has(lead.net)) byNet.set(lead.net, []);
    byNet.get(lead.net)!.push(lead);
  }
  const leadOf = new Map(leads.flatMap(lead => (lead.ports || []).map(port => [port, lead] as const)));
  const inBox = (box: string, net: string) => (byNet.get(net) || []).find(lead => lead.box === box) || null;
  // Where an end of a connection is drawn on this sheet: on the place of the
  // box its port is in; for an end on its owner's io, on that io; at the
  // sheet's edge where it leaves the sheet; and where it ends free, at a
  // point of its own beside its owner.
  // A flying lead that leaves a box here at its io and lands in another
  // joins the two: the box's io is where it leaves.
  const exits: [Lead | null, Lead | null][] = [];
  function place(one: IndexedConductor, end: End, built: string): Lead | {box: string; inside: true} | null {
    const at: Partial<ConductorEnd> = one[end] || {},
      ports = at.lands?.length ? at.lands : portAt(at.at) ? [portAt(at.at)!] : [];
    // An end at an io field is on the net that field names, which is the
    // conductor's own unless a net of the owner joins fields inside it.
    const net = ioAt(at.at) ? ioOf(idx.instances.get(one.owner))[ioAt(at.at)!] || built : built;
    for (const port of ports) {
      const box = lookup(owner, idx.ports.get(port)?.instance);
      if (!box) continue;
      const lead = leadOf.get(port) || inBox(box, net),
        from = owner.get(one.owner);
      if (ioAt(at.at) && from && from !== box && inBox(from, net)) exits.push([inBox(from, net), lead]);
      return lead;
    }
    const io = ioAt(at.at);
    if (io && one.owner === scope && !ports.length)
      return boundaryLeads.find(lead => (lead.names || [lead.name]).includes(io)) || null;
    if (io && owner.has(one.owner) && !ports.length) return inBox(owner.get(one.owner)!, net);
    // A conductor that comes from beyond the sheet enters at its edge: on
    // its own net, or on the net its other end's io field names, where a
    // net of its owner joins the two sides.
    const far = ioAt(one[end === "a" ? "b" : "a"]?.at),
      farNet = far ? ioOf(idx.instances.get(one.owner))[far] : null;
    if (ports.length || io)
      return (
        boundaryLeads.find(lead => lead.net === net) ||
        (farNet && boundaryLeads.find(lead => lead.net === farNet)) ||
        null
      );
    if (one.owner === scope || framed.has(one.owner)) {
      const box: Box = {
        id: `junction:${one.id}#${end}`,
        junction: true,
        sockets: [],
        frame: framed.has(one.owner) ? one.owner : null,
      };
      boxes.push(box);
      byId.set(box.id, box);
      return {box: box.id, name: "free", field: "free", net};
    }
    return owner.has(one.owner) ? {box: owner.get(one.owner)!, inside: true} : null;
  }
  interface Run {
    a: Lead;
    b: Lead;
    nets: string[];
    connection?: string;
    cable?: string;
  }
  const runs: Run[] = [],
    through: [Lead, Lead][] = [];
  // A cable is one box its conductors pass through: in on one side, out on
  // the other, one row each in the cable's order. It groups and never
  // bundles: each conductor is still its own line.
  function cableBox(path: string): Box {
    const id = `cable:${path}`;
    if (!byId.has(id)) {
      // A cable spanning locations still belongs inside its open function.
      const instance = idx.instances.get(path);
      const sheet = sheetOf(instance);
      const frame = sheet && framed.has(sheet) ? sheet : null;
      const box: Box = {id, instance, frame, cable: path, sockets: [], rows: cableRows(idx, path)};
      boxes.push(box);
      byId.set(id, box);
    }
    return byId.get(id)!;
  }
  for (const one of idx.conductors.values()) {
    const net = netOf(idx, one);
    // A cable is a box on the sheet it is on: inside a junction box its
    // leads arrive, and the cable stays outside. One inside a box drawn
    // closed here, a harness's own cable, is that box's: its conductors
    // leave the box as lines, and the cable is drawn where it is, inside.
    if (one.cable && belongs(idx, one.cable, scope) && one.cable !== scope && !owner.has(one.cable)) {
      // A free end has no line on its side; the box is the other end of
      // each line that is drawn.
      const free = (end: End) => one[end]?.at === "free";
      const [a, b] = (["a", "b"] as const).map(end => (free(end) ? "free" : place(one, end, net)));
      // A free end is no place, and is never inside one.
      if (!a || !b || (a !== "free" && a.inside) || (b !== "free" && b.inside) || (a === "free" && b === "free"))
        continue;
      if (a !== "free" && b !== "free" && a.box === b.box && byId.get(a.box)?.instance?.kind !== "component") continue;
      const box = cableBox(one.cable),
        row = box.rows!.find(r => r.id === one.id) || {id: one.id, name: rowName(idx, one)};
      const [inA, outB] = (["a", "b"] as const).map(
        (end): Lead => ({
          box: box.id,
          name: `${row.name}#${end}`,
          field: row.name,
          net,
          ports: [],
          row: row.name,
          end,
          conductor: one.id,
        }),
      );
      through.push([inA, outB]);
      if (a !== "free") runs.push({a, b: inA, nets: [net], connection: one.id, cable: one.cable});
      if (b !== "free") runs.push({a: outB, b, nets: [net], connection: one.id, cable: one.cable});
      continue;
    }
    const [a, b] = (["a", "b"] as const).map(end => place(one, end, net));
    if (!a || !b || a.inside || b.inside) continue;
    // A connection inside one box is that box's, and one outside the sheet
    // at both ends is not on it.
    if (a.box === b.box && (a === b || byId.get(a.box)?.instance?.kind !== "component")) continue;
    runs.push({a, b, nets: [net], connection: one.id});
  }
  // A net is drawn as a net where no connection joins it: each piece of it
  // the connections here leave apart is joined to the first by a line. A
  // piece is entered where a port of it has nothing built on it.
  const root = new Map<string, string>();
  const find = (key: string) => {
    while (root.get(key) !== key) key = root.get(key)!;
    return key;
  };
  const keyOf = (lead: Lead) => `${lead.box}\u0000${lead.name}`;
  for (const lead of leads) root.set(keyOf(lead), keyOf(lead));
  for (const run of runs)
    for (const lead of [run.a, run.b]) if (!root.has(keyOf(lead))) root.set(keyOf(lead), keyOf(lead));
  const unite = (a: string, b: string) => {
    const x = find(a),
      y = find(b);
    if (x !== y) root.set(x, y);
  };
  for (const [a, b] of through)
    for (const lead of [a, b]) if (!root.has(keyOf(lead))) root.set(keyOf(lead), keyOf(lead));
  for (const run of runs) unite(keyOf(run.a), keyOf(run.b));
  for (const [a, b] of through) unite(keyOf(a), keyOf(b));
  for (const [a, b] of exits) if (a && b) unite(keyOf(a), keyOf(b));
  // Ports a part or its mounting joins are one piece already. A net that
  // only mounting joins is still drawn, as the net it is: nothing is built
  // on it.
  const group = groups(idx),
    first = new Map<string | undefined, string>(),
    mounted = new Set<string>();
  for (const [net, ports] of portsByNet(idx))
    if (ports.length > 1 && ports.every(port => idx.mounted(port))) mounted.add(net);
  for (const lead of leads)
    for (const port of lead.ports || []) {
      if (mounted.has(lead.net)) continue;
      const at = group.get(port);
      if (first.has(at)) unite(first.get(at)!, keyOf(lead));
      else first.set(at, keyOf(lead));
    }
  const open = (lead: Lead) => !(lead.ports || []).length || (lead.ports || []).some(port => !idx.atPort.has(port));
  for (const [net, group] of byNet) {
    const pieces = new Map<string, Lead[]>();
    for (const lead of group) {
      const key = find(keyOf(lead));
      if (!pieces.has(key)) pieces.set(key, []);
      pieces.get(key)!.push(lead);
    }
    if (pieces.size < 2) continue;
    const entry = (piece: Lead[]) => piece.find(open) || piece[0];
    const [first, ...others] = [...pieces.values()].map(entry);
    for (const other of others) runs.push({a: first, b: other, nets: [net]});
  }
  // Keep the io lead for net connectivity above. For drawing, distinguish
  // the actual ports reached by visible conductors on that lead. Internal
  // wiring and ambiguous flying ends must not create extra pins.
  const landings = new Map<Lead, Set<string>>();
  function landing(lead: Lead, one: IndexedConductor | null | undefined, end: End) {
    if (one?.by !== "conductor" || byId.get(lead.box)?.instance?.kind !== "module") return;
    const ports = one[end].lands;
    if (ports.length === 1 && idx.ports.has(ports[0])) return ports[0];
  }
  for (const run of runs) {
    const one = run.connection && idx.conductors.get(run.connection);
    if (!one) continue;
    for (const end of ["a", "b"] as const) {
      const lead = run[end],
        port = landing(lead, one, end);
      if (!port) continue;
      if (!landings.has(lead)) landings.set(lead, new Set());
      landings.get(lead)!.add(port);
    }
  }
  let internal: Map<string, string> | undefined;
  const sockets = new Map<string, Socket>();
  function socketOf(lead: Lead, port?: string): Socket {
    const box = byId.get(lead.box)!,
      split = port && (landings.get(lead)?.size || 0) > 1,
      id = `socket:${lead.box}:${lead.name}${split ? `#${port}` : ""}`;
    if (!sockets.has(id)) {
      const socket: Socket = {
        id,
        box: lead.box,
        name: lead.shown || lead.name,
        nets: [],
        ports: [],
        domain: idx.nets.get(lead.net)?.domain || "electrical",
      };
      if (split && !box.boundary) {
        socket.ports.push(port);
        internal ??= groups(idx, owner);
        socket.internalGroup = internal.get(port);
      }
      sockets.set(id, socket);
      box.sockets.push(socket);
    }
    const socket = sockets.get(id)!;
    if (lead.row !== undefined)
      Object.assign(socket, {row: lead.row, end: lead.end, conductor: lead.conductor, label: lead.row});
    if (!socket.nets.includes(lead.net)) socket.nets.push(lead.net);
    for (const port of lead.ports || []) if (!socket.ports.includes(port)) socket.ports.push(port);
    return socket;
  }
  const edges: Edge[] = [];
  // Both sides of every row of a cable, drawn or not, so its rows line up.
  for (const [a, b] of through) {
    socketOf(a);
    socketOf(b);
  }
  runs.forEach((run, n) => {
    const one = run.connection ? idx.conductors.get(run.connection) : null;
    const a = socketOf(run.a, landing(run.a, one, "a")),
      b = socketOf(run.b, landing(run.b, one, "b")),
      domain = idx.nets.get(run.nets[0])?.domain;
    const side = run.cable ? (run.b.box === `cable:${run.cable}` ? "#a" : "#b") : "";
    edges.push({
      id: one ? `edge:${one.id}${side}` : `edge:net:${run.nets[0]}#${n}`,
      a: a.id,
      b: b.id,
      nets: run.nets,
      connections: one ? [one.id] : [],
      owner: one?.owner || null,
      domain,
      // A line carries no words for what is built on it: its look says
      // conductor, pipe or mate, a cable's box names its cores, and the
      // name and a pipe's size are one hover or click away. Only a bare
      // net keeps its name.
      ...(run.cable ? {cable: run.cable} : {}),
      ...(run.cable || one ? {quiet: true} : {}),
      label: one ? lineLabel(idx, one.id) : netName(idx, run.nets[0], scope),
    });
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
    const box = byId.get(socket.box)!;
    if (!box.instance || socket.domain !== "electrical" || box.boundary) continue;
    const path = box.instance.path;
    if (box.instance.kind === "component") {
      if (socket.ports.length > 1)
        socket.label = socket.physicalName = placeName(socket.ports.map(port => idx.ports.get(port)?.name));
      socket.physicalPorts = [...socket.ports];
      continue;
    }
    const ports = socket.ports.length
      ? socket.ports.map(id => idx.ports.get(id)!)
      : idx.design.ports.filter(
          p =>
            (aspects(box.instance)["pf.function"] ? belongs(idx, p.instance, path) : within(p.instance, path)) &&
            socket.nets.includes(p.net),
        );
    socket.physicalPorts = ports.map(p => p.id);
    if (ports.length !== 1) continue; // A fan-out has no single physical endpoint.
    const port = ports[0];
    if (box.shared) {
      // Only link two public contacts if their actual hidden conductors
      // and the continuity of the parts inside form a path between them.
      internal ??= groups(idx, owner);
      socket.internalGroup = internal.get(port.id);
    }
    if (!within(port.instance, path)) continue;
    const endpoint = port.instance === path ? port.name : `${port.instance.slice(path.length + 1)}:${port.name}`;
    socket.physicalName = endpoint;
    socket.label = endpoint;
  }
  joinFunctions(idx, boxes, sockets, edges, frames);
  // A location encloses continuous wires. Unlike a page break it never
  // interrupts a run, and its header leads to the actual assembly.
  if (!aspects(scopeInstance)["pf.location"] && !boardOf(idx, scope)) {
    const locations = new Map<string, Frame>();
    for (const box of boxes) {
      if (
        !box.instance ||
        box.boundary ||
        (box.cable && !aspects(idx.instances.get(box.instance.parent || ""))["pf.location"]) ||
        (!box.shared && !aspects(box.instance)["pf.sheet"])
      )
        continue;
      // A product seen at its public interface already has its own
      // enclosing box. Only a separate physical parent needs a frame.
      box.product = true;
      let location: Instance | undefined = aspects(box.instance).assembly
        ? idx.instances.get(box.instance.parent || "")
        : box.instance;
      if (
        box.shared &&
        location?.path === sheetOf(box.instance) &&
        !aspects(location)["pf.location"] &&
        box.instance.kind === "module"
      )
        continue;
      while (location && !aspects(location).assembly) location = idx.instances.get(location.parent || "");
      if (!location || location.path === scope || aspects(location).assembly?.kind === "board") continue;
      const id = `location:${box.frame || scope}#${location.path}`;
      if (!locations.has(id)) locations.set(id, {id, location: location.path, frame: box.frame ?? null});
      box.frame = id;
    }
    frames.push(...locations.values());
  }
  // An io group with nothing attached in this drawing, such as an unused
  // screen, would render as an empty off-page box.
  return {boxes: boxes.filter(box => !(box.boundary || box.junction) || box.sockets.length), sockets, edges, frames};
}
// A function frames the parts its sheet names, and with them what only
// joins them: a cable, which the layout sheet states and the sheet cannot
// name; a part with no place of its own, a jumper bar fitted into
// terminals; and a tee. Each stands in the function that every part it
// joins is in, so a block is drawn whole, its wiring inside its frame. One
// that joins parts of two functions, or a part in none, is the link
// between them and stays outside both. A part the sheet names stays where
// it is named.
function joinFunctions(idx: Index, boxes: Box[], sockets: Map<string, Socket>, edges: Edge[], frames: Frame[]) {
  if (!frames.some(frame => frame.function)) return;
  const frameById = new Map(frames.map(frame => [frame.id, frame]));
  const functionOf = (box: Box | undefined) => {
    for (let at = box?.frame; at; at = frameById.get(at)?.frame) if (frameById.get(at)?.function) return at;
    return null;
  };
  const joins = (box: Box) => {
    if (box.boundary || box.interruption || !box.instance || functionOf(box)) return false;
    if (box.cable || box.junction) return true;
    const ports = idx.instancePorts.get(box.instance.path) || [];
    return box.instance.kind === "component" && !!ports.length && ports.every(idx.mounted);
  };
  const byId = new Map(boxes.map(box => [box.id, box]));
  const around = new Map<Box, Box[]>();
  for (const edge of edges) {
    const [a, b] = [edge.a, edge.b].map(id => byId.get(sockets.get(id)?.box || ""));
    if (!a || !b || a === b) continue;
    for (const [one, other] of [
      [a, b],
      [b, a],
    ]) {
      if (!around.has(one)) around.set(one, []);
      around.get(one)!.push(other);
    }
  }
  // A joining part beside another, two bars side by side, goes by the
  // parts beyond it, and counts for the other once it has found its
  // function.
  for (let changed = true; changed; ) {
    changed = false;
    for (const box of boxes.filter(joins)) {
      const others = (around.get(box) || []).filter(other => !other.boundary && !joins(other));
      const found = new Set(others.map(functionOf));
      const [only] = found;
      if (found.size !== 1 || !only || (frameById.get(only)!.frame || null) !== (box.frame || null)) continue;
      box.frame = only;
      changed = true;
    }
  }
}
// A cable's conductors in its own order: by designator, the screen last.
function cableRows(idx: Index, path: string): CableRow[] {
  const ids = [...(idx.cables.get(path) || [])];
  const screen = (id: string) => Array.isArray(idx.conductors.get(id)?.attributes?.encloses);
  return ids
    .map(id => ({
      id,
      name: rowName(idx, idx.conductors.get(id)!),
      screen: screen(id),
      pair: idx.conductors.get(id)?.attributes?.pair || null,
    }))
    .sort((x, y) => Number(x.screen) - Number(y.screen) || x.name.localeCompare(y.name, undefined, {numeric: true}));
}
// What a conductor is called inside its cable: `1` of `W1/1`, `S` of the screen.
function rowName(idx: Index, one: {id: string}): string {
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
const cableOf = (idx: Index, id: string): string => idx.conductors.get(id)?.cable || id;
// Open leads that leave one point together, each as long as the others,
// are made as one: cut to length, bundled, their far ends left free to land
// where the sheet above lands them. The board says that once rather than
// once per end: one run from the point, its length, and a pigtail where the
// leads end, standing for all of them. The run is named by the sections it
// stands for, `S1+S2+S3`, and carries what they carry. A lead that ends on
// a part, or is cut to a length of its own, keeps its own run.
const PIGTAIL = 3;
function pigtails(
  idx: Index,
  harness: Harness,
  points: Map<string, LoomPoint>,
  sections: LoomSection[],
  carried: Map<string, string[]>,
) {
  const open = (point: LoomPoint | null) =>
    !!point && point.kind === "placement" && !!point.instance && idx.connections.has(point.instance);
  const groups = new Map<string, LoomSection[]>();
  for (const section of sections) {
    const [hub, end] = open(section.to) ? [section.from, section.to] : [section.to, section.from];
    if (!hub || !open(end) || open(hub)) continue;
    const key = JSON.stringify([
      hub.id,
      section.length?.value,
      section.label,
      harness.segments[section.id]?.allowance,
      harness.covers?.[section.id],
    ]);
    if (!groups.has(key)) groups.set(key, []);
    groups.get(key)!.push(section);
  }
  for (const group of groups.values()) {
    if (group.length < PIGTAIL) continue;
    const first = group[0],
      hub = open(first.to) ? first.from! : first.to!;
    const ends = group.map(one => (one.from === hub ? one.to! : one.from!));
    // Where the leads end: their way from the point, on average, so the
    // run leaves the way they did.
    const mean = (axis: 0 | 1) => ends.reduce((sum, one) => sum + one.at[axis], 0) / ends.length;
    const id = group.map(one => one.id).join("+");
    const leads = ends.map(one => one.instance!);
    const pigtail: LoomPoint = {
      id: `pigtail:${id}`,
      kind: "pigtail",
      at: Math.hypot(mean(0) - hub.at[0], mean(1) - hub.at[1]) < 70 ? ends[0].at : [mean(0), mean(1)],
      label: `${leads.length} leads · open`,
      labels: [],
      leads,
    };
    for (const end of ends) points.delete(end.id);
    points.set(pigtail.id, pigtail);
    const carries = [...new Set(group.flatMap(one => one.carries))];
    const merged: LoomSection = {
      ...first,
      id,
      a: hub.id,
      b: pigtail.id,
      from: hub,
      to: pigtail,
      carries,
      conductors: group.flatMap(one => one.conductors),
    };
    sections.splice(sections.indexOf(first), 1, merged);
    for (const one of group.slice(1)) sections.splice(sections.indexOf(one), 1);
    // What each lead or cable was carried in is now the one run.
    const gone = new Set(group.map(one => one.id));
    for (const [what, runs] of carried)
      if (runs.some(run => gone.has(run))) carried.set(what, [...new Set(runs.map(run => (gone.has(run) ? id : run)))]);
  }
}
function loom(idx: Index, scope: string): Loom | null {
  const harness = idx.harnesses.get(scope);
  if (!harness) return null;
  const points = new Map<string, LoomPoint>();
  // A formboard node is a placed instance or a point the bundle divides at.
  // A section names its ends by the instance where one is placed there.
  const end = (id: string) => harness.nodes?.[id]?.instance || id;
  // The labels the harness puts at each node, by their text.
  const labelled = new Map<string, string[]>();
  for (const label of harness.labels || [])
    if (label.at) {
      if (!labelled.has(label.at)) labelled.set(label.at, []);
      labelled.get(label.at)!.push(label.text);
    }
  for (const [id, node] of entries(harness.nodes))
    points.set(
      end(id),
      node.instance
        ? {
            id: node.instance,
            kind: "placement",
            at: node.at,
            rotation: 0,
            label: node.label || null,
            instance: node.instance,
            labels: labelled.get(id) || [],
          }
        : {id, kind: "branch", at: node.at, label: node.label || null, labels: labelled.get(id) || []},
    );
  // Which conductors run along each segment: the routes the build derived,
  // each one conductor's way from one end to the other.
  const along = new Map<string, Set<string>>();
  for (const route of harness.routes || [])
    for (const id of route.segments || []) {
      if (!along.has(id)) along.set(id, new Set());
      for (const path of route.conductors || []) along.get(id)!.add(path);
    }
  const carried = new Map<string, string[]>();
  // A run lists what it carries by cable, and either a cable or one of its
  // cores finds the runs it takes.
  const sections = entries(harness.segments).map(([id, segment]): LoomSection => {
    const cables: string[] = [];
    for (const path of segment.carries || []) {
      const cable = cableOf(idx, path);
      if (!cables.includes(cable)) cables.push(cable);
      for (const one of new Set([path, cable])) {
        if (!carried.has(one)) carried.set(one, []);
        if (!carried.get(one)!.includes(id)) carried.get(one)!.push(id);
      }
    }
    return {
      id,
      a: end(segment.from),
      b: end(segment.to),
      from: points.get(end(segment.from)) || null,
      to: points.get(end(segment.to)) || null,
      ...(typeof segment.length === "number" ? {length: {value: segment.length, unit: "mm" as const}} : {}),
      label: segment.label || null,
      carries: cables,
      conductors: [...(along.get(id) || [])]
        .map(path => idx.conductors.get(path))
        .filter((one): one is IndexedConductor => !!one),
    };
  });
  pigtails(idx, harness, points, sections, carried);
  // The conductors inside the assembly, each drawn whole. What no section
  // carries is named rather than left out: a conductor nobody routed is a
  // fact about the design, not an absence in the drawing.
  const inside = [...idx.conductors.values()]
    .filter(one => one.by !== "mate" && within(one.owner, scope))
    .map(one => one.id)
    .sort();
  // The crate reserves room for whole subtrees. Recalculating distances
  // from material lengths here would also move explicitly pinned nodes.
  const at = (axis: 0 | 1) => [...points.values()].map(point => point.at[axis]);
  const bounds = points.size
    ? {minX: Math.min(...at(0)), maxX: Math.max(...at(0)), minY: Math.min(...at(1)), maxY: Math.max(...at(1))}
    : {minX: 0, maxX: 0, minY: 0, maxY: 0};
  return {
    source: harness.source || null,
    doc: harness.doc || null,
    units: "mm",
    points: [...points.values()],
    sections,
    carried,
    bounds,
    routed: inside.filter(path => carried.has(path)),
    unrouted: inside.filter(path => !carried.has(path)),
  };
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
function projectSchematic(
  idx: Index,
  scope: string,
  domain: Domain,
  opened?: Opened | null,
  expanded: ReadonlySet<string> = new Set(),
): Schematic {
  const full = project(idx, scope, opened);
  const sockets = new Map<string, Socket>();
  for (const [id, s] of full.sockets) {
    const nets = s.nets.filter(net => idx.nets.get(net)?.domain === domain);
    if (!nets.length) continue;
    sockets.set(id, {...s, nets, domain, ports: s.ports.filter(port => idx.ports.get(port)?.domain === domain)});
  }
  const boxes = full.boxes
    .map(box => ({...box, sockets: box.sockets.map(s => sockets.get(s.id)).filter((s): s is Socket => !!s)}))
    .filter(
      box =>
        box.sockets.length ||
        (!box.boundary &&
          !box.shared &&
          !box.junction &&
          !box.cable &&
          instanceDomains(idx, box.instance!.path).includes(domain)),
    );
  const edges = interrupt(
    idx,
    scope,
    boxes,
    sockets,
    full.edges.filter(edge => edge.domain === domain && sockets.has(edge.a) && sockets.has(edge.b)),
    full.frames,
  );
  attachSymbols(idx, boxes, domain);
  // A frame is drawn where something inside it is.
  const inside = new Set();
  for (const box of boxes)
    for (let at = box.frame; at; at = full.frames.find(one => one.id === at)?.frame) inside.add(at);
  const frames = full.frames.filter(frame => inside.has(frame.id));
  const sheet = {
    boxes,
    sockets,
    edges,
    domain,
    frames,
    hidden: {boxes: full.boxes.length - boxes.length, edges: full.edges.length - edges.length},
  };
  if (domain === "electrical") foldInterfaces(idx, sheet, expanded);
  return sheet;
}
// A whole interface between two modules (or a module and the sheet edge)
// takes one row at each end. Match declared fields by name and net, never
// by parallel routes. At a component, a branch, or a built wire, the
// individual pins matter. The detailed projection and traces stay intact.
function foldInterfaces(idx: Index, sheet: Schematic, expanded: ReadonlySet<string>) {
  const {boxes, sockets, edges} = sheet;
  const alone = new Map<string, Edge | null>();
  for (const edge of edges) for (const net of edge.nets) alone.set(net, alone.has(net) ? null : edge);

  type End = {box: Box; name: string; pins: Socket[]};
  const pairs = new Map<string, End[]>();
  for (const box of boxes) {
    if (box.instance?.kind !== "module" || box.symbol?.drawn || box.cable) continue;
    const declared = aspects(box.instance)["pf.io"] || {};
    const byName = new Map(box.sockets.map(pin => [pin.name, pin]));
    for (const [name, {fields, type}] of Object.entries(declared)) {
      if (!fields || fields.length < 2 || !fields.every(field => field.startsWith(`${name}.`))) continue;
      const pins = fields.map(field => byName.get(field)).filter((pin): pin is Socket => !!pin);
      if (
        pins.length !== fields.length ||
        !pins.every(pin => {
          const edge = alone.get(pin.nets[0]);
          return pin.nets.length === 1 && edge && !edge.interrupted && (edge.a === pin.id || edge.b === pin.id);
        })
      )
        continue;
      const key = JSON.stringify([type, pins.map(pin => [pin.name.slice(name.length), pin.nets[0]]).sort()]);
      if (!pairs.has(key)) pairs.set(key, []);
      pairs.get(key)!.push({box, name, pins});
    }
  }

  const replaced = new Set<Edge>();
  for (const ends of pairs.values()) {
    if (ends.length !== 2) continue;
    const [a, b] = ends;
    const nets = a.pins.map(pin => pin.nets[0]);
    if (new Set(nets).size !== nets.length) continue;
    const members = nets.map(net => alone.get(net)!);
    // A mix of loose nets and mates, or two different mates, is not
    // one crossing. A harness's actual conductors always keep their rows.
    const connections = members.flatMap(edge => edge.connections);
    if (
      connections.length &&
      (connections.length !== nets.length ||
        connections.some(id => idx.conductors.get(id)?.by !== "mate") ||
        !idx.mates.some(mate => nets.every(net => mate.nets.includes(net))))
    )
      continue;
    const id = ends
      .map(end => `${end.box.id}#${end.name}`)
      .sort()
      .join("|");
    if (expanded.has(id)) {
      for (const {box, name, pins} of ends) if (!box.boundary) pins[0].disclosure = {id, name, open: true};
      continue;
    }
    const endOf = ({box, name, pins}: End) => {
      const physicalPorts = pins.flatMap(pin => pin.physicalPorts || []);
      const owners = new Set(physicalPorts.map(port => idx.ports.get(port)?.instance));
      const part = owners.size === 1 ? [...owners][0] : null;
      const physicalName = part?.startsWith(`${box.id}/`) ? part.slice(box.id.length + 1) : undefined;
      const label = physicalName ? `${physicalName} · ${name}` : name;
      const socket: Socket = {
        id: `interface:${box.id}#${name}`,
        box: box.id,
        name,
        physicalName,
        physicalPorts,
        label: shortInterface(label, pins.length),
        domain: sheet.domain,
        nets,
        ports: [],
        disclosure: {id, name, open: false},
      };
      for (const pin of pins) sockets.delete(pin.id);
      sockets.set(socket.id, socket);
      box.sockets = box.sockets.filter(pin => !pins.includes(pin));
      box.sockets.push(socket);
      return socket;
    };
    const left = endOf(a),
      right = endOf(b);
    for (const edge of members) replaced.add(edge);
    edges.push({
      id: `edge:interface:${id}`,
      fold: id,
      a: left.id,
      b: right.id,
      domain: sheet.domain,
      nets,
      connections,
      owner: members[0].owner,
      quiet: true,
      label: a.name === b.name ? a.name : `${a.name} ↔ ${b.name}`,
    });
  }
  sheet.edges = edges.filter(edge => !replaced.has(edge));
}

function shortInterface(label: string, count: number) {
  const suffix = ` ×${count}`;
  return (label.length + suffix.length > 28 ? `${label.slice(0, 27 - suffix.length)}…` : label) + suffix;
}
// A trace as a drawing: the hardware on what is followed and nothing
// else, across every sheet it passes through. Each part keeps only its
// pins on the trace, and stands inside a frame for each module it is in
// under the design's root, so the drawing says which assemblies the node
// crosses, and where a trace that stays in one of them is. A line is a
// connection on the trace, or one piece of a net nothing builds joined to
// the next, as on a sheet. `ports` and `connections` are the followed
// sets: a node's, or one wire and the two ports it lands on.
function projectTrace(
  idx: Index,
  {ports, connections}: {ports: Iterable<string>; connections: Iterable<string>},
): Trace {
  const traced = [...ports].map(id => idx.ports.get(id)).filter((port): port is Port => !!port);
  const domain = traced[0]?.domain || "electrical";
  const onTrace = new Set(traced.filter(port => port.domain === domain).map(port => port.id));
  const owners = [...new Set(traced.filter(port => onTrace.has(port.id)).map(port => port.instance))]
    .filter(path => idx.instances.has(path))
    .sort((a, b) => a.localeCompare(b, undefined, {numeric: true}));
  const scope = idx.design.root;
  // The modules a part stands in under the root, outermost first.
  const above = (path: string) => {
    const chain: string[] = [];
    for (let at = idx.instances.get(path)?.parent; at && at !== scope; at = idx.instances.get(at)?.parent)
      chain.unshift(at);
    return chain;
  };
  const frames = new Map<string, Frame>(),
    boxes: Box[] = [],
    sockets = new Map<string, Socket>(),
    socketOfPort = new Map<string, Socket>();
  for (const path of owners) {
    const below = above(path);
    below.forEach((module, n) => {
      if (!frames.has(module))
        frames.set(module, {id: module, instance: idx.instances.get(module), frame: below[n - 1] || null});
    });
    const instance = idx.instances.get(path)!;
    const box: Box = {
      id: path,
      instance,
      sockets: [],
      frame: below.at(-1) || null,
      ...(instance.kind === "component" && shown(instance).draw === "connection" ? {junction: true} : {}),
    };
    boxes.push(box);
    // A place on the part, as its sheet draws it: ports its own net joins
    // on one net are one place. Only the ports on the trace are drawn.
    const leads = componentLeads(idx, path);
    for (const port of (idx.instancePorts.get(path) || []).filter(one => onTrace.has(one.id))) {
      const lead = leads.find(one => one.ports.includes(port.id)) || {name: port.name, net: port.net, ports: [port.id]};
      const id = `socket:${path}:${lead.name}`;
      if (!sockets.has(id)) {
        const socket: Socket = {id, box: path, name: lead.name, nets: [lead.net], ports: [], domain};
        sockets.set(id, socket);
        box.sockets.push(socket);
      }
      sockets.get(id)!.ports.push(port.id);
      socketOfPort.set(port.id, sockets.get(id)!);
    }
  }
  for (const socket of sockets.values()) {
    socket.physicalPorts = [...socket.ports];
    if (socket.ports.length > 1)
      socket.label = socket.physicalName = placeName(socket.ports.map(port => idx.ports.get(port)?.name));
  }
  // One line per connection on the trace, between the places its ends land on.
  const edges: Edge[] = [];
  for (const id of connections) {
    const one = idx.conductors.get(id);
    const [a, b] = (["a", "b"] as const).map(end =>
      (one?.[end]?.lands || []).map(port => socketOfPort.get(port)).find(Boolean),
    );
    if (!a || !b || a === b) continue;
    edges.push({
      id: `edge:${id}`,
      a: a.id,
      b: b.id,
      nets: [netOf(idx, one!)],
      connections: [id],
      owner: one!.owner || null,
      domain,
      label: lineLabel(idx, id),
      // A wire says which it is beside its line: a trace is read for
      // where each conductor runs. A mate's dashed line already says mated.
      ...(one!.by === "mate" ? {quiet: true} : {}),
    });
  }
  // A net nothing builds between the places on it is drawn as the net:
  // each piece the lines leave apart joined to the first, as on a sheet.
  // Ports a part or its mounting joins are one piece already.
  const root = new Map([...sockets.keys()].map(id => [id, id]));
  const find = (id: string) => {
    while (root.get(id) !== id) id = root.get(id)!;
    return id;
  };
  const unite = (a: string, b: string) => {
    const x = find(a),
      y = find(b);
    if (x !== y) root.set(x, y);
  };
  for (const edge of edges) unite(edge.a, edge.b);
  const group = groups(idx),
    first = new Map<string | undefined, string>();
  for (const socket of sockets.values())
    for (const port of socket.ports) {
      const at = group.get(port);
      if (first.has(at)) unite(first.get(at)!, socket.id);
      else first.set(at, socket.id);
    }
  const open = (socket: Socket) => socket.ports.some(port => !idx.atPort.has(port));
  const nets = [...new Set([...sockets.values()].flatMap(socket => socket.nets))];
  for (const net of nets) {
    const pieces = new Map<string, Socket[]>();
    for (const socket of [...sockets.values()].filter(one => one.nets.includes(net))) {
      if (!pieces.has(find(socket.id))) pieces.set(find(socket.id), []);
      pieces.get(find(socket.id))!.push(socket);
    }
    const [head, ...others] = [...pieces.values()].map(piece => piece.find(open) || piece[0]);
    others.forEach((other, n) =>
      edges.push({
        id: `edge:net:${net}#${n}`,
        a: head.id,
        b: other.id,
        nets: [net],
        connections: [],
        owner: null,
        domain,
        label: netName(idx, net, scope),
      }),
    );
  }
  attachSymbols(idx, boxes, domain);
  return {boxes, sockets, edges, domain, scope, frames: [...frames.values()]};
}
// A wire's destination is its far landing, even where a cable row or
// sheet boundary stands between the two ends. Keep the cabinet name for
// off-sheet ports. An unresolved flying lead can only name its io.
function destination(scope: string, end: ConductorEnd): string {
  const port = end.lands.length === 1 ? end.lands[0] : portAt(end.at);
  if (!port) return ioAt(end.at) || "free";
  const path = port.split("/");
  for (const part of scope.split("/")) {
    if (path[0] !== part) break;
    path.shift();
  }
  return path.join("/");
}
// No line crosses a function's frame. Each interrupted wire gets its own
// flag at either side of the cut. Only logical continuations share a point
// by net. A boundary io replaced by flags need not appear a second time.
function interrupt(
  idx: Index,
  scope: string,
  boxes: Box[],
  sockets: Map<string, Socket>,
  edges: Edge[],
  frames: Frame[],
): Edge[] {
  if (!frames.some(frame => frame.function)) return edges;
  const frameById = new Map(frames.map(frame => [frame.id, frame]));
  const functionOf = (box: Box | undefined) => {
    for (let at = box?.frame; at; at = frameById.get(at)?.frame) if (frameById.get(at)?.function) return at;
    return null;
  };
  const byId = new Map(boxes.map(box => [box.id, box]));
  // Each point, and the places it says its net goes on, by what they are.
  const points = new Map<string, Box>(),
    goesOn = new Map<Box, Map<string, Where>>(),
    kept: Edge[] = [],
    drawn = new Set<string>(),
    cut = new Set<string>();
  const whereIs = (box: Box, socket: Socket): Where => {
    const at = functionOf(box);
    if (at) return {kind: "function", name: frameById.get(at)!.function!.name};
    if (box.boundary) return {kind: "io", name: socket.name};
    return {kind: "part", name: localName(box.instance?.path || box.id)};
  };
  for (const edge of edges) {
    const ends = [edge.a, edge.b].map(id => ({socket: sockets.get(id)!, box: lookup(byId, sockets.get(id)?.box)!}));
    const [fa, fb] = ends.map(end => functionOf(end.box));
    if (fa === fb) {
      kept.push(edge);
      continue;
    }
    const one = idx.conductors.get(edge.connections[0]);
    ends.forEach((end, i) => {
      const other = ends[1 - i];
      if (end.box.boundary) {
        cut.add(end.socket.id);
        return;
      }
      const at = i ? fb : fa,
        net = edge.nets[0],
        half = `${edge.id}@${i ? "b" : "a"}`,
        wire = one?.by === "conductor" ? one : null,
        key = wire ? half : `${at || ""}|${net}`;
      if (!points.has(key)) {
        const id = `point:${key}`;
        const socket: Socket = {
          id: `socket:${id}`,
          box: id,
          name: netName(idx, net, scope),
          nets: [net],
          ports: [],
          // Every edge a sheet interrupts is of the domain it shows.
          domain: edge.domain!,
        };
        const point: Box = {id, interruption: true, frame: at, net, to: [], sockets: [socket]};
        if (wire) point.continuation = {conductor: wire.id, destination: destination(scope, i ? wire.a : wire.b)};
        points.set(key, point);
        goesOn.set(point, new Map());
        boxes.push(point);
        sockets.set(socket.id, socket);
      }
      const point = points.get(key)!,
        there = whereIs(other.box, other.socket);
      goesOn.get(point)!.set(`${there.kind}:${there.name}`, there);
      // Two pieces of one net that nothing is built on reach the point once.
      const once = `${end.socket.id}|${point.id}|${edge.connections.join(" ")}`;
      if (!edge.connections.length && drawn.has(once)) return;
      drawn.add(once);
      kept.push({
        ...edge,
        id: half,
        a: end.socket.id,
        b: point.sockets[0].id,
        quiet: true,
        interrupted: true,
      });
    });
  }
  // An io's place on the sheet's edge goes where none of its lines is left.
  const still = new Set(kept.flatMap(edge => [edge.a, edge.b]));
  for (const box of boxes)
    if (box.boundary) box.sockets = box.sockets.filter(socket => !cut.has(socket.id) || still.has(socket.id));
  for (let n = boxes.length - 1; n >= 0; n--) if (boxes[n].boundary && !boxes[n].sockets.length) boxes.splice(n, 1);
  for (const point of points.values()) point.to = [...goesOn.get(point)!.values()];
  return kept;
}
// What a design opens on. Only an authored lens seeds the domains, and only
// once: after that the toggles are the reader's, and entering a cabinet is
// not an occasion to change what they asked to see.
function initialDomains(idx: Index, path: string): Set<Domain> {
  const declared = String(shown(idx.instances.get(path)).lens);
  return Object.hasOwn(lenses, declared) ? domainsForLens(declared) : new Set(DOMAINS);
}
// Display swatches, not a core-assignment standard or inferred wire material.
const wireSwatches: Record<string, string> = {
  BK: "#171717",
  WH: "#ffffff",
  BN: "#87502d",
  RD: "#d52b28",
  OG: "#ef831d",
  YE: "#f5d52b",
  GN: "#27823e",
  BU: "#2469d8",
  DB: "#23379b",
  LB: "#7fb8ec",
  VT: "#8845ae",
  GY: "#969696",
  PK: "#ef91b4",
  TQ: "#35b8b0",
  SR: "#bfc3c7",
  SN: "#bfc3c7",
};
function wireColour(value: unknown): WireColour {
  if (typeof value !== "string" || !value.trim()) return {colours: [], label: "Colour unspecified"};
  const code = value
    .trim()
    .toUpperCase()
    .replace(/[\s/+-]/g, "");
  const parts = code.match(/.{2}/g) || [];
  if (code.length % 2 || !parts.length || parts.length > 3 || parts.some(p => !wireSwatches[p]))
    return {colours: [], label: `Unrecognized colour: ${value}`};
  return {
    colours: parts.map(p => wireSwatches[p]),
    inks: parts.map(p => `var(--wire-${p},${wireSwatches[p]})`),
    label: parts.join("/"),
  };
}
// The board a sheet is drawn inside: the board assembly it shows, or the
// one a module it shows sits on.
function boardOf(idx: Index, path: string | null | undefined): string | null {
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
function edgeColour(idx: Index, edge: {connections?: readonly string[]}, scope?: string | null): WireColour {
  const one = lookup(idx.conductors, edge.connections?.[0]);
  if (one?.by === "mate") return {colours: [], label: "Mated", mated: true};
  if (one) return wireColour(one.attributes?.colour);
  if (scope && boardOf(idx, scope)) return {colours: [], label: "Copper on the board", copper: true};
  return {colours: [], label: "Net — nothing built on it", logical: true};
}
// Whether the sheet passed a port NotConnected(): free on purpose.
function notConnected(idx: Index, port: Port): boolean {
  const free = idx.instances.get(port.instance)?.aspects?.["pf.not_connected"];
  return Array.isArray(free) && free.includes(port.name);
}
// A contact of a part is two of its ports joined inside it, one that a
// conductor lands on and one that does not: a connector's cavity, its
// mating side and its wire side, `face.1` and `back.1` or `1` and
// `1 back`. A terminal block's points all take a conductor, so each is
// its own pin. Each port's other side, per index.
const contactSides = new WeakMap<Index, Map<string, string>>();
function otherSide(idx: Index, port: Port): Port | undefined {
  let sides = contactSides.get(idx);
  if (!sides) {
    sides = new Map();
    for (const net of idx.design.nets) {
      const ends = (net.ports || []).map(id => idx.ports.get(id));
      if (ends.length !== 2 || ends.some(one => !one || one.instance !== net.owner)) continue;
      const [a, b] = ends as [Port, Port];
      const landing = typeRecord(idx.design, idx.instances.get(a.instance)?.type)?.landing || {};
      if (Object.hasOwn(landing, a.name) === Object.hasOwn(landing, b.name)) continue;
      sides.set(a.id, b.id);
      sides.set(b.id, a.id);
    }
    contactSides.set(idx, sides);
  }
  return lookup(idx.ports, sides.get(port.id));
}
// What is on a pin, as a part's layout draws it: the conductors landed on
// it, each with its insulation colour, where one of them has a colour;
// else NotConnected(), where the sheet says so; else nothing to say. A
// contact is one pin seen from either side: its mating face shows the
// conductor landed at its back, and a spare cavity is spare on both. What
// is built wins over NotConnected(), which a conductor on it contradicts.
export type OnPin =
  | {kind: "wired"; conductors: {id: string; colour: WireColour}[]}
  | {kind: "not-connected"}
  | {kind: "neutral"};
function onPin(idx: Index, port: Port): OnPin {
  const other = otherSide(idx, port);
  const sides = other ? [port, other] : [port];
  const ids = new Set(sides.flatMap(side => (idx.atPort.get(side.id) || []).map(({id}) => id)));
  const conductors = [...ids]
    .filter(id => idx.conductors.get(id)?.by === "conductor")
    .map(id => ({id, colour: wireColour(idx.conductors.get(id)?.attributes?.colour)}));
  if (conductors.some(one => one.colour.colours.length)) return {kind: "wired", conductors};
  if (sides.some(side => notConnected(idx, side))) return {kind: "not-connected"};
  return {kind: "neutral"};
}

export {
  rackSheet,
  solidView,
  mmValue,
  aspects,
  typeRecord,
  kinds,
  key,
  records,
  within,
  stable,
  carries,
  IR_VERSION,
  index,
  netName,
  compare,
  union,
  search,
  project,
  DOMAINS,
  domainSet,
  drawnOpen,
  boundariesOf,
  boundaryName,
  accessKind,
  mated,
  laidOut,
  exposedPorts,
  initialDomains,
  projectSchematic,
  projectTrace,
  identity,
  doc,
  sourceOf,
  presented,
  instanceDomains,
  paragraphs,
  changedKeys,
  circuitName,
  partValue as valueOf,
  symbolFor,
  placeSymbol,
  anchorSide,
  views,
  portsOn,
  portsByNet,
  tracedParts,
  ioNets,
  subject,
  findingInfo,
  findings,
  verdict,
  presentationSides,
  wireColour,
  edgeColour,
  notConnected,
  onPin,
  loom,
  cableOf,
  connectionName,
  connectionLabel,
  lineLabel,
  connectionKind,
  componentLeads,
  netOf,
  words,
  followedNodes,
  netOfNode,
  carriedBy,
  signalsOnNode,
  signalMembers,
  channelsIn,
};
