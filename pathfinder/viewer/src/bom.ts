/* Inclusive material reports over each snapshot's real Part instances.
 *
 * Everything here is a reading of the build: what is bought, by which
 * assembly, and how it changed. The table that shows it is
 * bom-report.tsx.
 */
import type {JsonValue, Part, Quantity} from "./design.gen.ts";
import * as PF from "./model.ts";

/** One thing bought or made: an instance with a part, a conductor or a
 * pipe with one, a termination's part, a part fitted to a component, or a
 * piece of mounting hardware. */
export interface Item {
  /** Where it is found and filtered: an instance path or a connection id. */
  path: string;
  /** The assembly whose bill it is on. */
  assembly: string;
  part: Part;
  tag: string;
  /** A termination's part: the ends it finishes, and the port it is made at. */
  termination?: {label: string; form: string; ends: string[]; at: string | null; fittedAt: string | null};
  /** Mounting hardware: its name in the layout, and where it sits there. */
  mounting?: {label: string; where: string};
  /** A part fitted to a component: what it is to it, and to which. */
  fitted?: {label: string; role: string};
  domains: string[];
  /** Its length in millimetres, where one is recorded. */
  length: number | null;
}
/** What a row adds up to in one snapshot. */
export interface Summary {
  quantity: number;
  instances: string[];
  terminations: string[];
  mounted: string[];
  items: Item[];
  total_length: Quantity | null;
  known_length: Quantity | null;
  missing_lengths: number;
}
/** One part of one assembly: how it is bought, and what it adds up to. */
export interface Row extends Summary {
  id: string;
  assembly: string;
  part: Part;
  termination: boolean;
  mounting: boolean;
  fitted: boolean;
  /** It is made from its source rather than bought: its part says how. */
  made: boolean;
}
/** A scope's bill in one snapshot. */
export interface Snapshot {
  fullCount: number;
  count: number;
  mountingCount: number;
  terminationCount: number;
  neutralCount: number;
  rows: Row[];
}
/** One part of one assembly in both snapshots, and the difference. */
export interface ReportRow {
  id: string;
  assembly: string;
  part: Part;
  termination: boolean;
  mounting: boolean;
  fitted: boolean;
  made: boolean;
  current: Summary;
  previous: Summary;
  delta: number;
  lengthDelta: number | null;
  changed: boolean;
}
/** A scope's bill, compared with the build before where there is one. */
export interface Report {
  scope: string;
  comparison: boolean;
  current: Snapshot;
  previous: Snapshot;
  rows: ReportRow[];
}
/** How the table is ordered: by which column, and which way. */
export interface Order {
  sort?: string;
  descending?: boolean;
}

/** The domains a reading is in: a list or a set of them. */
export type Domains = readonly string[] | ReadonlySet<string>;

const cache = new WeakMap<PF.Index, Item[]>();
/** A path as read from the scope: `.` for the scope itself. */
export const relative = (path: string, scope: string) =>
  path === scope ? "." : path.startsWith(`${scope}/`) ? path.slice(scope.length + 1) : path;
// A value written as a quantity: an object with a value, and perhaps a unit.
const isQuantity = (value: unknown): value is {value: unknown; unit?: unknown} =>
  !!value && typeof value === "object" && "value" in value;
const lengthOf = (record: {attributes?: {[key: string]: JsonValue | undefined}}) => {
  const value = record.attributes?.length;
  return isQuantity(value) && value.unit === "mm" && typeof value.value === "number" && Number.isFinite(value.value)
    ? value.value
    : null;
};
// A part as the build writes it is a JSON record; a part list may hold
// anything JSON, and what is not a record is still a part of the bill.
const partOf = (value: JsonValue | undefined) => value as Part;
// A cord is bought in the lengths its type says it is sold in, each its
// own part: one of such a length is that part, and any other connection,
// or a cord of no length yet, its own.
const billed = (
  idx: PF.Index,
  connection: {
    type?: string;
    attributes?: {[key: string]: JsonValue | undefined};
    aspects?: {[key: string]: JsonValue | undefined};
  },
) => {
  const length = lengthOf(connection);
  const cord = (idx.design.types?.[String(connection.type)] as {cord?: {sold?: JsonValue}} | undefined)?.cord;
  const sold = Array.isArray(cord?.sold) ? cord.sold : [];
  const one = sold.find(
    s =>
      s &&
      typeof s === "object" &&
      !Array.isArray(s) &&
      length != null &&
      lengthOf({attributes: {length: s.length}}) === length,
  );
  return one && typeof one === "object" && !Array.isArray(one) && one.part != null
    ? one.part
    : connection.aspects?.part;
};
/** Whether a part is made rather than bought: its record says how. */
export const isMade = (part: Part) => part.made != null;
// An item that is an instance or a connection, and not a part of one.
const own = (item: Item) => !item.termination && !item.mounting && !item.fitted;

/** Everything bought in the build, each by the assembly that buys it. */
export function inventory(idx: PF.Index): Item[] {
  const known = cache.get(idx);
  if (known) return known;
  const domains = new Map([...idx.instances.keys()].map(path => [path, new Set<string>()]));
  const add = (from: string | null | undefined, domain: string | undefined) => {
    if (!domain || !(PF.DOMAINS as readonly string[]).includes(domain)) return;
    let path = from;
    while (path && domains.has(path)) {
      domains.get(path)?.add(domain);
      path = idx.instances.get(path)?.parent;
    }
  };
  const domainOf = (net: string | null | undefined) => (net ? idx.nets.get(net)?.domain : undefined);
  for (const port of idx.ports.values()) add(port.instance, port.domain);
  // A cable has no ports: it carries the domain of the nets its conductors build.
  for (const one of idx.conductors.values()) if (one.cable) add(one.cable, domainOf(PF.netOf(idx, one)));
  for (const id of idx.joins.keys()) add(idx.nets.get(id)?.owner, domainOf(id));
  for (const instance of idx.instances.values())
    for (const net of Object.values(instance.io || {})) add(instance.path, domainOf(net));
  const items: Item[] = [...idx.instances.values()]
    .filter(instance => PF.aspects(instance).part != null)
    .map(instance => {
      let owner = instance;
      while (!PF.aspects(owner).assembly && owner.parent) owner = idx.instances.get(owner.parent) ?? owner;
      return {
        path: instance.path,
        assembly: owner.path,
        part: PF.aspects(instance).part as Part,
        tag: String(instance.attributes?.tag || instance.path.split("/").at(-1)),
        domains: [...(domains.get(instance.path) ?? [])].sort(),
        length: lengthOf(instance),
      };
    });
  // A conductor, a pipe or a cord on its own is bought by its part too,
  // and is on the bill of the assembly that states it; a cord as the part
  // of its length. One of a cable's is the cable's, which is a part like
  // any other.
  for (const connection of idx.connections.values()) {
    if (connection.cable || connection.aspects?.part == null) continue;
    let owner = idx.instances.get(connection.owner);
    while (owner && !PF.aspects(owner).assembly && owner.parent) owner = idx.instances.get(owner.parent);
    const domain = domainOf(connection.net);
    items.push({
      path: connection.id,
      assembly: owner?.path || connection.owner,
      part: partOf(billed(idx, connection)),
      tag: PF.connectionName(idx, connection.id),
      domains: domain ? [domain] : [],
      length: lengthOf(connection),
    });
  }
  // A part fitted to a component, a housing or a printed holder, is on the
  // bill of the component's assembly, named by what it is to it.
  for (const item of [...items])
    for (const one of (idx.instances.get(item.path)?.aspects?.["pf.parts"] as JsonValue[] | undefined) || []) {
      if (!one || typeof one !== "object" || Array.isArray(one) || one.part == null) continue;
      const role = typeof one.role === "string" ? one.role : "part";
      const label = typeof one.at === "string" ? `${role} at ${item.path}:${one.at}` : `${role} of ${item.path}`;
      items.push({...item, part: partOf(one.part), tag: label, fitted: {label, role}, length: null});
    }
  // A termination's parts are on the bill of the assembly that builds it.
  // They are no instance: each is named by the ends it finishes and the
  // port it is made at, as `pf bom` names it, and points at the conductor
  // of its first end, which is where it is found and filtered.
  // The one point each conductor end lands on, where it lands on one: where
  // a ferrule stated before its ends were landed ends up.
  const landing = new Map<string, string>();
  for (const conductor of idx.conductors.values())
    for (const end of [conductor.a, conductor.b])
      if (end?.lands?.length === 1) landing.set(`${conductor.id}#${end.name}`, end.lands[0]);
  for (const termination of idx.design.derived?.terminations || []) {
    const ends = termination.ends || [],
      at = termination.at || null,
      first = ends[0] || at;
    const points = ends.map(end => landing.get(end));
    const fittedAt = at || (points.length && points.every(point => point && point === points[0]) ? points[0] : null);
    if (!first) continue;
    const path =
      idx.ports.get(first)?.instance || (first.includes("#") ? first.slice(0, first.lastIndexOf("#")) : first);
    const label = at ? `${ends.join(" + ")} at ${at}` : ends.join(" + ");
    for (const part of termination.parts || [])
      items.push({
        path,
        assembly: termination.assembly,
        part: partOf(part),
        tag: label,
        termination: {label, form: termination.form, ends, at, fittedAt: fittedAt ?? null},
        domains: [...(domains.get(path) ?? [])].sort(),
        length: null,
      });
  }
  // Mounting hardware is on the bill of the assembly whose layout places
  // it, and is no instance either: a rail or a duct by its cut length, a
  // bracket by where it sits. Each is named by its place in the layout.
  const mm = (value: number) => `${Math.round(value * 10) / 10} mm`;
  for (const arranged of idx.design.derived?.arrangements || []) {
    const add = (part: JsonValue | undefined, label: string, where: string, length: number | null = null) => {
      if (part)
        items.push({
          path: arranged.assembly,
          assembly: arranged.assembly,
          part: partOf(part),
          tag: label,
          mounting: {label, where},
          domains: [],
          length,
        });
    };
    for (const [id, rail] of Object.entries(arranged.rails || {}))
      if (rail) add(rail.part, `rail ${id}`, `${mm(rail.length)} cut`, rail.length);
    for (const [id, duct] of Object.entries(arranged.ducts || {}))
      if (duct) add(duct.part, `duct ${id}`, `${mm(duct.length)} cut`, Math.round(duct.length * 10) / 10);
    for (const item of arranged.items || []) add(item.part, item.id, `on rail ${item.rail} at ${mm(item.offset)}`);
  }
  // A rack's own hardware: the rack, each unit that is no component, and
  // each plate's as a cabinet's.
  for (const rack of idx.design.derived?.racks || []) {
    const add = (part: JsonValue | undefined, label: string, where: string, length: number | null = null) => {
      if (part)
        items.push({
          path: rack.assembly,
          assembly: rack.assembly,
          part: partOf(part),
          tag: label,
          mounting: {label, where},
          domains: [],
          length,
        });
    };
    add(rack.part, "rack", `${rack.units} U`);
    for (const unit of rack.elevation || [])
      if (!unit.instance) add(unit.part, unit.id, `${unit.side} U${unit.at}, ${unit.units} U`);
    for (const plate of Object.values(rack.plates || {})) {
      if (!plate) continue;
      const arranged = plate.arrangement;
      for (const [id, rail] of Object.entries(arranged.rails || {}))
        if (rail) add(rail.part, `rail ${id}`, `${mm(rail.length)} cut`, rail.length);
      for (const [id, duct] of Object.entries(arranged.ducts || {}))
        if (duct) add(duct.part, `duct ${id}`, `${mm(duct.length)} cut`, Math.round(duct.length * 10) / 10);
      for (const item of arranged.items || []) add(item.part, item.id, `on rail ${item.rail} at ${mm(item.offset)}`);
    }
  }
  cache.set(idx, items);
  return items;
}
const visible = (item: Item, domains: ReadonlySet<string>) =>
  !item.domains.length || item.domains.some(domain => domains.has(domain));
function summarize(items: Item[]): Summary {
  const measured = items.filter(item => item.length !== null);
  const known = measured.reduce((sum, item) => sum + (item.length ?? 0), 0);
  return {
    quantity: items.length,
    instances: items.filter(own).map(item => item.path),
    terminations: items.flatMap(item => (item.termination ? [item.termination.label] : [])),
    mounted: items.flatMap(item => (item.mounting ? [item.mounting.label] : [])),
    items,
    total_length: items.length && measured.length === items.length ? {value: known, unit: "mm"} : null,
    known_length: measured.length ? {value: known, unit: "mm"} : null,
    missing_lengths: items.length - measured.length,
  };
}
/** The scope's bill in one build, in the domains shown: a row per part
 * of each assembly. */
export function snapshot(idx: PF.Index | null | undefined, scope: string, domains: Domains = PF.DOMAINS): Snapshot {
  const active: ReadonlySet<string> = PF.domainSet(domains);
  const all = idx ? inventory(idx).filter(item => PF.within(item.path, scope)) : [];
  const items = all.filter(item => visible(item, active)),
    groups = new Map<string, Omit<Row, keyof Summary> & {items: Item[]}>();
  // Parts finishing conductor ends are a row of their own beside the same
  // part recorded as an instance: one is fitted, the other is stocked.
  for (const item of items) {
    const id = PF.stable([
      scope,
      item.assembly,
      item.part,
      ...(item.termination ? ["termination"] : []),
      ...(item.mounting ? ["mounting"] : []),
      ...(item.fitted ? ["fitted"] : []),
    ]);
    let group = groups.get(id);
    if (!group) {
      group = {
        id,
        assembly: item.assembly,
        part: item.part,
        termination: !!item.termination,
        mounting: !!item.mounting,
        fitted: !!item.fitted,
        made: isMade(item.part),
        items: [],
      };
      groups.set(id, group);
    }
    group.items.push(item);
  }
  const order = (item: Item) => item.termination?.label ?? item.mounting?.label ?? item.fitted?.label ?? item.path;
  const instance = own;
  return {
    fullCount: all.filter(instance).length,
    count: items.filter(instance).length,
    mountingCount: all.filter(item => item.mounting).length,
    terminationCount: all.filter(item => item.termination).length,
    neutralCount: items.filter(item => !item.domains.length).length,
    rows: [...groups.values()].map(row => ({
      id: row.id,
      assembly: row.assembly,
      part: row.part,
      termination: row.termination,
      mounting: row.mounting,
      fitted: row.fitted,
      made: row.made,
      ...summarize(row.items.sort((a, b) => order(a).localeCompare(order(b)))),
    })),
  };
}
/** A part by its maker, its number and its kind. */
export const title = (part: Part) =>
  [part.manufacturer, part.mpn, part.kind].filter(Boolean).join(" · ") || "Recorded part";
/** What is ordered, named the way a buyer reads it: the maker and the
 * part number, else what kind of part it is. */
export const named = (part: Part) =>
  [part.manufacturer, part.mpn].filter(Boolean).join(" ") || String(part.kind || "Recorded part");
// What kind of part it is comes first, then its series and its size.
const FIRST = ["kind", "series", "width", "height", "depth", "length"];
/** A part's record as fields, each value under its key: a quantity with
 * its unit, a list joined, a record's own values under its key and
 * theirs. What kind of part it is comes first, then its series and its
 * size, then the rest by name. The maker and the part number are its
 * heading, and its prose, its datasheet and its model describe it rather
 * than specify it. */
export function fields(part: Part): [string, string][] {
  const out: [string, string][] = [];
  const value = (item: JsonValue | undefined): string | null => {
    if (isQuantity(item)) return `${item.value} ${item.unit || ""}`.trim();
    if (Array.isArray(item) && item.every(one => one === null || typeof one !== "object")) return item.join(", ");
    return item === null || item === undefined || typeof item === "object" ? null : String(item);
  };
  const add = (key: string, item: JsonValue | undefined) => {
    const text = value(item);
    if (text !== null) {
      if (text !== "") out.push([key, text]);
      return;
    }
    // A record's `pf` names what std made it as, and says nothing of the part.
    if (item && typeof item === "object")
      for (const [inner, one] of Object.entries(item)) if (inner !== "pf") add(`${key} ${inner}`, one);
  };
  const keys = Object.keys(part)
    .filter(key => !["manufacturer", "mpn", "doc", "datasheet", "solid", "kinds"].includes(key))
    .sort((a, b) => (FIRST.indexOf(a) + 1 || 99) - (FIRST.indexOf(b) + 1 || 99) || a.localeCompare(b));
  for (const key of keys) add(key, part[key]);
  return out;
}
// A catalogue part carries its prose and its datasheet link with it. Both
// describe the part and neither specifies it, so a row and its export state
// what is ordered; the whole record stays in the selection panel.
const specification = ({doc: _doc, datasheet: _datasheet, ...ordered}: Part) => PF.stable(ordered);
/** The scope's bill in this build and the one before, row by row. */
export function report(
  current: PF.Index | null | undefined,
  previous: PF.Index | null | undefined,
  scope: string,
  domains: Domains = PF.DOMAINS,
): Report {
  const now = snapshot(current, scope, domains),
    before = snapshot(previous, scope, domains);
  const rows = new Map<string, ReportRow>();
  for (const [name, data] of [
    ["previous", before],
    ["current", now],
  ] as const)
    for (const item of data.rows) {
      let row = rows.get(item.id);
      if (!row) {
        row = {
          id: item.id,
          assembly: item.assembly,
          part: item.part,
          termination: item.termination,
          mounting: item.mounting,
          fitted: item.fitted,
          made: item.made,
          current: summarize([]),
          previous: summarize([]),
          delta: 0,
          lengthDelta: null,
          changed: false,
        };
        rows.set(item.id, row);
      }
      row[name] = item;
    }
  for (const row of rows.values()) {
    row.delta = row.current.quantity - row.previous.quantity;
    const length = (value: Summary) => (value.quantity ? (value.total_length?.value ?? null) : 0);
    const a = length(row.current),
      b = length(row.previous);
    row.lengthDelta = a !== null && b !== null ? a - b : null;
    row.changed = PF.stable(row.current.items) !== PF.stable(row.previous.items);
  }
  return {scope, comparison: !!previous, current: now, previous: before, rows: [...rows.values()]};
}
/** The rows as the table lists them: by assembly, what is bought before
 * what is made, then by the column sorted on, an unrecorded value last. */
export function ordered(data: Report, state: Order = {}): ReportRow[] {
  const key = (row: ReportRow): string | number | null =>
    state.sort === "quantity"
      ? row.current.quantity
      : state.sort === "length"
        ? (row.current.total_length?.value ?? null)
        : title(row.part);
  return [...data.rows].sort((a, b) => {
    const group = a.assembly.localeCompare(b.assembly) || Number(a.made) - Number(b.made);
    if (group) return group;
    const x = key(a),
      y = key(b);
    const order =
      x === null
        ? y === null
          ? 0
          : 1
        : y === null
          ? -1
          : typeof x === "number" && typeof y === "number"
            ? x - y
            : String(x).localeCompare(String(y));
    return (state.descending ? -order : order) || a.id.localeCompare(b.id);
  });
}
// Quote all cells and neutralize spreadsheet formula prefixes in authored text.
const cell = (value: string | number | null | undefined) => {
  let text = value == null ? "" : String(value);
  if (typeof value === "string" && /^[\s]*[=+\-@]/.test(text)) text = `'${text}`;
  return `"${text.replaceAll('"', '""')}"`;
};
/** The rows shown, as a spreadsheet reads them. */
export function csv(data: Report, rows: ReportRow[]): string {
  const header = [
    "Assembly",
    "Part",
    "Supply",
    "Specification",
    "Quantity",
    "Total length (mm)",
    "Known subtotal (mm)",
    "Instances without length",
    "Domains",
    "Instances",
    "Tags",
    "Terminations",
    "Mounted",
    "Fitted",
  ];
  if (data.comparison)
    header.push(
      "Previous quantity",
      "Quantity delta",
      "Previous total length (mm)",
      "Length delta (mm)",
      "Previous instances",
    );
  const records = rows.map(row => {
    const current = row.current,
      previous = row.previous;
    const domains = [
      ...new Set(
        [...current.items, ...previous.items].flatMap(item => (item.domains.length ? item.domains : ["unclassified"])),
      ),
    ].sort();
    const values: (string | number | null | undefined)[] = [
      row.assembly,
      title(row.part),
      row.made ? "make" : "buy",
      specification(row.part),
      current.quantity,
      current.total_length?.value,
      current.known_length?.value,
      current.missing_lengths,
      domains.join("; "),
      current.instances.join("; "),
      current.items
        .filter(own)
        .map(item => item.tag)
        .join("; "),
      current.terminations.join("; "),
      current.items
        .flatMap(item => (item.mounting ? [`${item.mounting.label}: ${item.mounting.where}`] : []))
        .join("; "),
      current.items.flatMap(item => (item.fitted ? [item.fitted.label] : [])).join("; "),
    ];
    if (data.comparison)
      values.push(
        previous.quantity,
        row.delta,
        previous.total_length?.value,
        row.lengthDelta,
        previous.instances.join("; "),
      );
    return values;
  });
  return `${[header, ...records].map(row => row.map(cell).join(",")).join("\r\n")}\r\n`;
}
/** A summary's material length, in words where none is recorded. */
export const lengthText = (value: Summary) =>
  value.total_length
    ? `${value.total_length.value} mm`
    : value.known_length
      ? `${value.known_length.value} mm known; ${value.missing_lengths} unrecorded`
      : "Not recorded";
/** A difference with its sign. */
export const deltaText = (number: number) => (number > 0 ? `+${number}` : String(number));
/** A termination read from where the reader stands: its ends, and the
 * port it is made at. */
export const ends = (termination: NonNullable<Item["termination"]>, scope: string) => {
  const shown = termination.ends.map(end => relative(end, scope).replace(/(^|\/)connection:/, "$1")).join(" + ");
  return termination.at ? `${shown} at ${relative(termination.at, scope)}` : shown;
};
