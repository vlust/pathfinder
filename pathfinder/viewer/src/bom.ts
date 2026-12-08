/* Inclusive material reports over each snapshot's real Part instances. */
// @ts-nocheck
import * as PF from "./model.ts";
import * as PFUI from "./ui.ts";
const model = typeof PF !== "undefined" ? PF : require("./model.js");
const cache = new WeakMap();
const relative = (path, scope) =>
  path === scope ? "." : path.startsWith(`${scope}/`) ? path.slice(scope.length + 1) : path;
const lengthOf = instance => {
  const value = instance.attributes?.length;
  return value?.unit === "mm" && Number.isFinite(value.value) ? value.value : null;
};
function inventory(idx) {
  if (cache.has(idx)) return cache.get(idx);
  const domains = new Map([...idx.instances.keys()].map(path => [path, new Set()]));
  const add = (path, domain) => {
    if (!model.DOMAINS.includes(domain)) return;
    while (path && domains.has(path)) {
      domains.get(path).add(domain);
      path = idx.instances.get(path).parent;
    }
  };
  for (const port of idx.ports.values()) add(port.instance, port.domain);
  // A cable has no ports: it carries the domain of the nets its conductors build.
  for (const one of idx.conductors.values()) if (one.cable) add(one.cable, idx.nets.get(model.netOf(idx, one))?.domain);
  for (const id of idx.joins.keys()) add(idx.nets.get(id).owner, idx.nets.get(id).domain);
  for (const instance of idx.instances.values())
    for (const net of Object.values(instance.io || {})) add(instance.path, idx.nets.get(net)?.domain);
  const items = [...idx.instances.values()]
    .filter(instance => instance.aspects?.part != null)
    .map(instance => {
      let owner = instance;
      while (!owner.aspects?.assembly && owner.parent) owner = idx.instances.get(owner.parent);
      return {
        path: instance.path,
        assembly: owner.path,
        part: instance.aspects.part,
        tag: instance.attributes?.tag || instance.path.split("/").at(-1),
        domains: [...domains.get(instance.path)].sort(),
        length: lengthOf(instance),
      };
    });
  // A conductor or a pipe on its own is bought by its part too, and is on
  // the bill of the assembly that states it. One of a cable's is the
  // cable's, which is a part like any other.
  for (const connection of idx.connections.values()) {
    if (connection.cable || connection.aspects?.part == null) continue;
    let owner = idx.instances.get(connection.owner);
    while (owner && !owner.aspects?.assembly && owner.parent) owner = idx.instances.get(owner.parent);
    const domain = idx.nets.get(connection.net)?.domain;
    items.push({
      path: connection.id,
      assembly: owner?.path || connection.owner,
      part: connection.aspects.part,
      tag: model.connectionName(idx, connection.id),
      domains: domain ? [domain] : [],
      length: lengthOf(connection),
    });
  }
  // A termination's parts are on the bill of the assembly that builds it.
  // They are no instance: each is named by the ends it finishes and the
  // port it is made at, as `pf bom` names it, and points at the conductor
  // of its first end, which is where it is found and filtered.
  // The one point each conductor end lands on, where it lands on one: where
  // a ferrule stated before its ends were landed ends up.
  const landing = new Map();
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
        part,
        tag: label,
        termination: {label, form: termination.form, ends, at, fittedAt},
        domains: domains.has(path) ? [...domains.get(path)].sort() : [],
        length: null,
      });
  }
  // Mounting hardware is on the bill of the assembly whose layout places
  // it, and is no instance either: a rail or a duct by its cut length, a
  // bracket by where it sits. Each is named by its place in the layout.
  const mm = value => `${Math.round(value * 10) / 10} mm`;
  for (const arranged of idx.design.derived?.arrangements || []) {
    const add = (part, label, where, length = null) =>
      part &&
      items.push({
        path: arranged.assembly,
        assembly: arranged.assembly,
        part,
        tag: label,
        mounting: {label, where},
        domains: [],
        length,
      });
    for (const [id, rail] of Object.entries(arranged.rails || {}))
      add(rail.part, `rail ${id}`, `${mm(rail.length)} cut`, rail.length);
    for (const [id, duct] of Object.entries(arranged.ducts || {}))
      add(duct.part, `duct ${id}`, `${mm(duct.length)} cut`, Math.round(duct.length * 10) / 10);
    for (const item of arranged.items || []) add(item.part, item.id, `on rail ${item.rail} at ${mm(item.offset)}`);
  }
  cache.set(idx, items);
  return items;
}
const visible = (item, domains) => !item.domains.length || item.domains.some(domain => domains.has(domain));
function summarize(items) {
  const measured = items.filter(item => item.length !== null);
  const known = measured.reduce((sum, item) => sum + item.length, 0);
  return {
    quantity: items.length,
    instances: items.filter(item => !item.termination && !item.mounting).map(item => item.path),
    terminations: items.filter(item => item.termination).map(item => item.termination.label),
    mounted: items.filter(item => item.mounting).map(item => item.mounting.label),
    items,
    total_length: items.length && measured.length === items.length ? {value: known, unit: "mm"} : null,
    known_length: measured.length ? {value: known, unit: "mm"} : null,
    missing_lengths: items.length - measured.length,
  };
}
function snapshot(idx, scope, domains = model.DOMAINS) {
  const active = model.domainSet(domains);
  const all = idx ? inventory(idx).filter(item => model.within(item.path, scope)) : [];
  const items = all.filter(item => visible(item, active)),
    groups = new Map();
  // Parts finishing conductor ends are a row of their own beside the same
  // part recorded as an instance: one is fitted, the other is stocked.
  for (const item of items) {
    const id = model.stable([
      scope,
      item.assembly,
      item.part,
      ...(item.termination ? ["termination"] : []),
      ...(item.mounting ? ["mounting"] : []),
    ]);
    if (!groups.has(id))
      groups.set(id, {
        id,
        assembly: item.assembly,
        part: item.part,
        termination: !!item.termination,
        mounting: !!item.mounting,
        items: [],
      });
    groups.get(id).items.push(item);
  }
  const order = item => item.termination?.label ?? item.mounting?.label ?? item.path;
  const instance = item => !item.termination && !item.mounting;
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
      ...summarize(row.items.sort((a, b) => order(a).localeCompare(order(b)))),
    })),
  };
}
const title = part => [part.manufacturer, part.mpn, part.kind].filter(Boolean).join(" · ") || "Recorded part";
// What is ordered, named the way a buyer reads it: the maker and the part
// number, else what kind of part it is.
const named = part => [part.manufacturer, part.mpn].filter(Boolean).join(" ") || part.kind || "Recorded part";
// A part's record as fields, each value under its key: a quantity with its
// unit, a list joined, a record's own values under its key and theirs.
// What kind of part it is comes first, then its series and its size, then
// the rest by name. The maker and the part number are its heading, and its
// prose and datasheet describe it rather than specify it.
const FIRST = ["kind", "series", "width", "height", "depth", "length"];
function fields(part) {
  const out = [];
  const value = item => {
    if (item && typeof item === "object" && "value" in item) return `${item.value} ${item.unit || ""}`.trim();
    if (Array.isArray(item) && item.every(one => one === null || typeof one !== "object")) return item.join(", ");
    return item === null || typeof item === "object" ? null : String(item);
  };
  const add = (key, item) => {
    const text = value(item);
    if (text !== null) {
      if (text !== "") out.push([key, text]);
      return;
    }
    if (item && typeof item === "object") for (const [inner, one] of Object.entries(item)) add(`${key} ${inner}`, one);
  };
  const keys = Object.keys(part)
    .filter(key => !["manufacturer", "mpn", "doc", "datasheet"].includes(key))
    .sort((a, b) => (FIRST.indexOf(a) + 1 || 99) - (FIRST.indexOf(b) + 1 || 99) || a.localeCompare(b));
  for (const key of keys) add(key, part[key]);
  return out;
}
// A catalogue part carries its prose and its datasheet link with it. Both
// describe the part and neither specifies it, so a row and its export state
// what is ordered; the whole record stays in the selection panel.
const specification = ({doc, datasheet, ...ordered}) => model.stable(ordered);
function report(current, previous, scope, domains = model.DOMAINS) {
  const now = snapshot(current, scope, domains),
    before = snapshot(previous, scope, domains);
  const rows = new Map(),
    empty = () => summarize([]);
  for (const [name, data] of [
    ["previous", before],
    ["current", now],
  ])
    for (const item of data.rows) {
      if (!rows.has(item.id))
        rows.set(item.id, {
          id: item.id,
          assembly: item.assembly,
          part: item.part,
          termination: item.termination,
          mounting: item.mounting,
          current: empty(),
          previous: empty(),
        });
      rows.get(item.id)[name] = item;
    }
  for (const row of rows.values()) {
    row.delta = row.current.quantity - row.previous.quantity;
    const length = value => (value.quantity ? (value.total_length?.value ?? null) : 0);
    const a = length(row.current),
      b = length(row.previous);
    row.lengthDelta = a !== null && b !== null ? a - b : null;
    row.changed = model.stable(row.current.items) !== model.stable(row.previous.items);
  }
  return {scope, comparison: !!previous, current: now, previous: before, rows: [...rows.values()]};
}
function ordered(report, state = {}) {
  const key = row =>
    state.sort === "quantity"
      ? row.current.quantity
      : state.sort === "length"
        ? (row.current.total_length?.value ?? null)
        : title(row.part);
  return [...report.rows].sort((a, b) => {
    const group = a.assembly.localeCompare(b.assembly);
    if (group) return group;
    const x = key(a),
      y = key(b);
    const order =
      x === null ? (y === null ? 0 : 1) : y === null ? -1 : typeof x === "number" ? x - y : x.localeCompare(y);
    return (state.descending ? -order : order) || a.id.localeCompare(b.id);
  });
}
// Quote all cells and neutralize spreadsheet formula prefixes in authored text.
const cell = value => {
  let text = value == null ? "" : String(value);
  if (typeof value === "string" && /^[\s]*[=+\-@]/.test(text)) text = `'${text}`;
  return `"${text.replaceAll('"', '""')}"`;
};
function csv(data, rows) {
  const header = [
    "Assembly",
    "Part",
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
    const values = [
      row.assembly,
      title(row.part),
      specification(row.part),
      current.quantity,
      current.total_length?.value,
      current.known_length?.value,
      current.missing_lengths,
      domains.join("; "),
      current.instances.join("; "),
      current.items
        .filter(item => !item.termination && !item.mounting)
        .map(item => item.tag)
        .join("; "),
      current.terminations.join("; "),
      current.items
        .filter(item => item.mounting)
        .map(item => `${item.mounting.label}: ${item.mounting.where}`)
        .join("; "),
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
const lengthText = value =>
  value.total_length
    ? `${value.total_length.value} mm`
    : value.known_length
      ? `${value.known_length.value} mm known; ${value.missing_lengths} unrecorded`
      : "Not recorded";
const deltaText = number => (number > 0 ? `+${number}` : String(number));
// A termination read from where the reader stands: its ends, and the
// port it is made at.
const ends = (termination, scope) => {
  const shown = termination.ends.map(end => relative(end, scope)).join(" + ");
  return termination.at ? `${shown} at ${relative(termination.at, scope)}` : shown;
};
// One table for the scope: a heading row per assembly, a row per part.
// The sortable columns sort on a click and reverse on the next.
const SORTS = [
  ["part", "Part"],
  ["quantity", "Quantity"],
  ["length", "Material length"],
];
function render(ctx, ticket) {
  const {$, el, button} = PFUI,
    host = $("report"),
    state = ctx.reportState();
  const focused = host.contains(document.activeElement) ? document.activeElement.dataset.reportFocus : null;
  const data = report(ctx.current, ctx.old, ctx.scope);
  const rows = ordered(data, state);
  host.replaceChildren();
  host.setAttribute("aria-label", `Bill of materials of ${ctx.scope}`);
  const controls = el("div", undefined, "report-controls");
  const download = button(
    "Export CSV",
    () => {
      const url = URL.createObjectURL(new Blob([csv(data, rows)], {type: "text/csv;charset=utf-8"}));
      const link = el("a");
      link.href = url;
      link.download = `${ctx.scope.replaceAll("/", "-")}-bom.csv`;
      link.click();
      setTimeout(() => URL.revokeObjectURL(url), 1000);
    },
    "report-action",
  );
  download.dataset.reportFocus = "export";
  controls.append(download);
  host.appendChild(controls);
  const table = el("table", undefined, "bom-table"),
    head = el("thead"),
    header = el("tr");
  for (const [key, name] of SORTS) {
    const cell = el("th");
    cell.scope = "col";
    const sort = button(
      name + (state.sort === key ? (state.descending ? " ↓" : " ↑") : ""),
      () => ctx.updateReport(state.sort === key ? {descending: !state.descending} : {sort: key, descending: false}),
      "column-sort",
    );
    sort.dataset.reportFocus = `sort-${key}`;
    sort.dataset.sort = key;
    cell.appendChild(sort);
    header.appendChild(cell);
  }
  if (data.comparison)
    for (const name of ["Previous", "Δ quantity", "Previous length", "Δ length"]) {
      const cell = el("th", name);
      cell.scope = "col";
      header.appendChild(cell);
    }
  head.appendChild(header);
  table.appendChild(head);
  const groups = new Map();
  for (const row of rows) {
    if (!groups.has(row.assembly)) groups.set(row.assembly, []);
    groups.get(row.assembly).push(row);
  }
  for (const [assembly, items] of groups) {
    const body = el("tbody");
    body.dataset.assembly = assembly;
    const group = el("tr", undefined, "bom-group"),
      heading = el("th", relative(assembly, ctx.scope));
    heading.colSpan = data.comparison ? 7 : 3;
    heading.scope = "rowgroup";
    group.appendChild(heading);
    body.appendChild(group);
    for (const row of items) {
      const tr = el("tr");
      tr.dataset.bomRow = row.id;
      const name = el("td");
      const facts = el("dl", undefined, "bom-fields");
      for (const [key, text] of fields(row.part)) {
        const field = el("div", undefined, "bom-field");
        field.dataset.field = key;
        field.append(el("dt", key), el("dd", text));
        facts.appendChild(field);
      }
      if (typeof row.part.datasheet === "string" && /^https?:\/\//.test(row.part.datasheet)) {
        const field = el("div", undefined, "bom-field"),
          anchor = el("a", "Datasheet", "datasheet-link");
        anchor.href = row.part.datasheet;
        anchor.target = "_blank";
        anchor.rel = "noopener noreferrer";
        field.appendChild(anchor);
        facts.appendChild(field);
      }
      name.append(el("div", named(row.part), "bom-title"), facts);
      const sources = row.current.quantity ? row.current.items : row.previous.items;
      const where = el("div", undefined, "bom-sources");
      if (row.termination) where.textContent = sources.map(item => ends(item.termination, ctx.scope)).join(", ");
      else if (row.mounting) where.textContent = sources.map(item => item.mounting.label).join(", ");
      else
        sources.forEach((item, n) => {
          if (n) where.append(", ");
          const kind = ctx.merged.connections.has(item.path) ? "connections" : "instances";
          const label =
            kind === "connections" ? model.connectionName(ctx.merged, item.path) : relative(item.path, ctx.scope);
          const one = button(label, () => ctx.select(kind, item.path), "link");
          one.dataset.bomInstance = item.path;
          where.appendChild(one);
        });
      name.appendChild(where);
      tr.append(name, el("td", String(row.current.quantity)), el("td", lengthText(row.current)));
      if (data.comparison)
        tr.append(
          el("td", String(row.previous.quantity)),
          el("td", deltaText(row.delta)),
          el("td", lengthText(row.previous)),
          el("td", row.lengthDelta === null ? "Not recorded" : `${deltaText(row.lengthDelta)} mm`),
        );
      body.appendChild(tr);
    }
    table.appendChild(body);
  }
  host.appendChild(table);
  host.scrollTo(state.left, state.top);
  if (focused) host.querySelector(`[data-report-focus="${CSS.escape(focused)}"]`)?.focus({preventScroll: true});
  ctx.finish(ticket, {provider: "bom", availability: "ready", rows: String(rows.length)});
}

export {inventory, snapshot, report, ordered, csv, render, title, fields};
