import {wireColour} from "../model.ts";
import {
  type Bench,
  type BenchPart,
  type Cavity,
  type Finished,
  local,
  part,
  size,
  strip,
  type WireEnd,
} from "../bench.ts";

type Field = [name: string, value: string | undefined];

// A single set of rows feeds the checklist, the progress counts and the
// permanent record. Reference rows and missing instructions are never jobs.
export interface Row {
  cells: string[];
  fields?: Field[][];
  hint?: string;
  landings?: string[];
  instance?: string;
  connection?: string;
  mounting?: string;
  enclosure?: boolean;
  cavity?: string;
  colour?: string;
  issue?: string;
  blocked?: boolean;
  id?: string;
}
export interface Group {
  columns?: string[];
  title: string;
  detail?: string;
  rows: Row[];
}
export interface View {
  title: string;
  note?: string;
  columns: string[];
  groups: Group[];
}
const join = (...items: (string | undefined | null)[]) => items.filter(Boolean).join(" · ");
const lines = (...items: (string | undefined | null)[]) => items.filter(Boolean).join("\n");
const missing = (issue: string, name = "—"): Row => ({cells: [name], issue, blocked: true});
// Use the names in std/colours.star. Preserve the printed code, including
// codes this version of the viewer does not recognise.
const colours: Record<string, string> = {
  BK: "black",
  BN: "brown",
  RD: "red",
  OG: "orange",
  YE: "yellow",
  GN: "green",
  BU: "blue",
  DB: "dark blue",
  LB: "light blue",
  VT: "violet",
  GY: "grey",
  WH: "white",
  PK: "pink",
  TQ: "turquoise",
  SR: "silver",
  SN: "tinned",
};
function colourName(code?: string) {
  const {label, colours: swatches} = wireColour(code);
  if (!swatches.length) return code;
  const [base, ...stripes] = label.split("/").map(c => colours[c]);
  const name = stripes.length
    ? `${base} with ${stripes.join(" and ")} ${stripes.length === 1 ? "stripe" : "stripes"}`
    : base;
  return `${name} (${code})`;
}
const describe = (fields: Field[]) => lines(...fields.map(([name, value]) => value && `${name} ${value}`));
function termination(end?: Finished, far = false): Field[] {
  const method = far ? "Far end termination" : "Termination";
  const parts = end?.parts?.map(part).filter(Boolean).join(" + ");
  if (parts && (!end?.form || parts.startsWith(end.form))) return [[method, parts]];
  return [
    [method, end?.form],
    [far ? "Far end part" : "Part", parts],
  ];
}
function wire(row: Pick<Cavity, "colour" | "gauge" | "length">, estimated = false): Field[] {
  return [
    ["Colour", colourName(row.colour)],
    ["Size", size(row.gauge)],
    [estimated ? "Est. length" : "Length", size(row.length)],
  ];
}

function harness(one: Bench): View[] {
  const here = (path?: string) => local(path, one.assembly);
  const cuts = one.cutlist ?? [];
  const lengths = new Map(cuts.map(cut => [cut.instance ?? cut.connection, cut.length]));
  function cavity(row: Cavity): Row {
    if (!row.conductor) {
      if (!row.spare) return missing("No conductor or spare designation", row.cavity);
      const parts = termination(row);
      if (!describe(parts)) parts.push(["Parts", "No parts specified"]);
      return {cells: [row.cavity, "Spare", "", describe(parts)], fields: [[["Cavity", "Spare"]], [], [], parts]};
    }
    const cable = here(row.cable);
    const screen = row.layers?.join(" + ");
    const length = row.length ?? lengths.get(row.cable ?? row.connection);
    const opposite = row.destinations?.map(d => `${here(d.instance)}:${d.name.replace(/^back\./, "")}`).join(", ");
    const far = one.leads?.[`${row.connection}#${row.end === "a" ? "b" : "a"}`];
    const landing = opposite || (far?.free ? "Free end" : far ? "Flying lead" : "");
    const conductor: Field[] = [["Conductor", row.conductor], ...wire({...row, length})];
    const cableFields: Field[] = [
      ["Cable", cable],
      screen ? ["Screen", screen] : ["Core", cable ? row.conductor.split("/").at(-1) : undefined],
      ["Pair", row.pair],
    ];
    const oppositeEnd: Field[] = [["Opposite end", landing], ["Marker", row.marker], ...termination(far, true)];
    const parts = termination(row);
    const preparation: Field[] = [...parts, ["Strip", strip(row.strip)]];
    return {
      fields: [conductor, cableFields, oppositeEnd, preparation],
      cells: [row.cavity, describe([...conductor, ...cableFields]), describe(oppositeEnd), describe(preparation)],
      issue: join(
        !describe(parts) ? "Termination missing" : "",
        !length ? "Length missing" : "",
        !landing ? "Opposite end missing" : "",
        !row.layers?.length && !row.colour ? "Colour missing" : "",
        !row.layers?.length && !row.gauge ? "Size missing" : "",
      ),
    };
  }
  const connectors = [...(one.terminations ?? []), ...(one.other ?? [])].sort(
    (a, b) =>
      Number(b.part?.kind === "connector") - Number(a.part?.kind === "connector") ||
      a.designator.localeCompare(b.designator, "en", {numeric: true}),
  );
  const views: View[] = [
    {
      title: "Connectors",
      columns: ["Cavity", "Conductor", "Opposite end / marker", "Termination"],
      groups: connectors.map(c => ({
        title: c.designator,
        detail: part(c.part),
        rows: c.rows?.length
          ? c.rows.map(r => ({
              ...cavity(r),
              hint: r.conductor || (r.spare ? "Spare" : ""),
              instance: c.connector,
              cavity: r.cavity,
              connection: r.connection,
              colour: r.colour,
            }))
          : [missing("No cavities recorded")],
      })),
    },
  ];
  if (!connectors.length) views[0].groups.push({title: "Connectors", rows: [missing("No connector data")]});
  // Preserve the saved identifiers from the original cut and marker lists.
  // The technician sees them grouped by operation, not by source table.
  const groups: Group[] = [];
  const materials: Row[] = [],
    sleeves: Row[] = [];
  cuts.forEach((cut, i) => {
    const route = cut.route?.length;
    const short = route && cut.length && route.unit === cut.length.unit && cut.length.value < route.value;
    const blocked = short || !cut.length;
    const list = cut.part?.kind === "sleeve" ? sleeves : materials;
    list.push({
      id: blocked ? undefined : `Cut list-${i}`,
      instance: cut.instance,
      connection: cut.connection,
      cells: [
        cut.designator || here(cut.instance),
        part(cut.part),
        size(cut.length),
        lines(size(route), cut.route?.segments?.join(" → ")),
      ],
      issue: short ? "Cut shorter than route" : !cut.length ? "Cut length missing" : "",
      blocked,
    });
  });
  if (materials.length) groups.push({title: "Cut list", rows: materials});
  if (sleeves.length) groups.push({title: "Sleeves", rows: sleeves});
  if (one.labels?.length) {
    const ends = new Map<string, Cavity>();
    for (const connector of connectors)
      for (const row of connector.rows ?? [])
        if (row.connection && row.end) ends.set(`${row.connection}#${row.end}`, row);
    const wires: Row[] = [],
      cables: Row[] = [];
    one.labels.forEach((label, i) => {
      const target = label.on?.split("#")[0];
      const end = label.on ? ends.get(label.on) : undefined;
      const location = end?.cavity ? [label.at, `Cavity ${end.cavity}`].filter(Boolean).join(" / ") : label.at;
      const localTarget = here(target);
      const isWire = !!end || localTarget.startsWith("connection:");
      const item = isWire ? end?.conductor || localTarget.replace(/^connection:/, "") : localTarget;
      const list = isWire ? wires : cables;
      list.push({
        id: `Markers-${i}`,
        instance: label.at && `${one.assembly}/${label.at}`,
        connection: target,
        hint: label.at && label.text.includes(label.at) ? undefined : label.at,
        cells: [label.text, item || "—", location || "—", part(label.part)],
      });
    });
    if (wires.length)
      groups.push({title: "Wire labels", columns: ["Label text", "Wire", "At", "Label material"], rows: wires});
    if (cables.length)
      groups.push({title: "Cable labels", columns: ["Label text", "Cable", "At", "Label material"], rows: cables});
  }
  if (groups.length)
    views.unshift({title: "Preparation", columns: ["Item", "Material", "Cut length", "Route"], groups});
  return views;
}

const mm = (n: number) => `${Number(n.toFixed(3))} mm`;
const xy = ([x, y]: number[]) => `X ${mm(x)} · Y ${mm(y)}`;
const material = (value: unknown) => part(value as BenchPart);
function placement(one: Bench): View {
  const layout = one.layout;
  const groups: Group[] = [];
  const view: View = {title: "Placement", columns: ["Item", "Part", "Position", "Details"], groups};
  if (!layout) {
    groups.push({title: "Cabinet", rows: [missing("Panel layout missing")]});
    return view;
  }
  const {panel, parts, placed, enclosure} = layout;
  const name = (id: string) => parts[id]?.name || local(id, one.assembly);
  const base: Row[] = [];
  if (enclosure)
    base.push({
      enclosure: true,
      instance: enclosure.instance,
      cells: [
        enclosure.instance ? name(enclosure.instance) : "Enclosure",
        material(enclosure.part),
        `${enclosure.width} × ${enclosure.height} × ${enclosure.depth} mm`,
        "",
      ],
    });
  for (const [id, rail] of Object.entries(layout.rails ?? {})) {
    if (rail)
      base.push({
        mounting: `rail:${id}`,
        cells: [id, material(rail.part) || "DIN rail", xy(rail.at), `Length ${mm(rail.length)}`],
      });
  }
  for (const [id, duct] of Object.entries(layout.ducts ?? {})) {
    if (duct)
      base.push({
        mounting: `duct:${id}`,
        cells: [
          id,
          material(duct.part) || "Wiring duct",
          lines(xy(duct.from), `to ${xy(duct.to)}`),
          `Length ${mm(duct.length)}`,
        ],
      });
  }
  if (base.length)
    groups.push({title: "Panel", detail: panel && `Plate ${panel.width} × ${panel.height} mm`, rows: base});
  const hardware = new Map(layout.items?.map(item => [item.id, item]));
  const terminals = new Map(
    one.strips?.flatMap(strip => (strip.blocks ?? []).map(block => [block.instance, block] as const)),
  );
  const component = (path: string): Row => {
    const item = hardware.get(path);
    const place = placed[path];
    if (!place && !item) return missing("Position missing", name(path));
    const offset = item?.offset ?? place?.offset;
    const on = place?.on?.map(name).join(", ");
    const position = on ? `Fit to ${on}` : offset != null ? `${mm(offset)} from left` : xy((place ?? item!).at);
    const spec = material(item?.part ?? parts[path]?.part);
    const block = terminals.get(path);
    const purpose = parts[path]?.purpose || block?.purpose;
    const rotation = place?.rotation ? `${place.rotation}°` : "";
    const points: Field[] = [];
    for (const point of block?.points ?? []) {
      points.push([
        `Point ${point.point}`,
        point.wires?.map(w => `${w.conductor} — ${w.to.join(", ")}`).join("\n") || "—",
      ]);
      if (point.fitted?.length) points.push(["Fitted", point.fitted.join("\n")]);
    }
    return {
      instance: path,
      mounting: item ? `item:${path}` : undefined,
      fields: [
        [
          ["Part", spec],
          ["Purpose", purpose],
        ],
        [
          ["Position", position],
          ["Rotation", rotation],
        ],
        points,
      ],
      cells: [name(path), spec, position, lines(purpose, rotation && `Rotate ${rotation}`, describe(points))],
      issue: !spec ? "Part missing" : "",
    };
  };
  const remaining = new Set(Object.keys(placed));
  for (const [id, rail] of Object.entries(layout.rails ?? {})) {
    if (!rail?.holds.length) continue;
    groups.push({
      title: `Rail ${id}`,
      rows: rail.holds.map(path => {
        remaining.delete(path);
        return component(path);
      }),
    });
  }
  for (const fitted of [false, true]) {
    const rows = [...remaining].filter(path => !!placed[path]?.on?.length === fitted).map(component);
    if (rows.length) groups.push({title: fitted ? "Bridges and fittings" : "On the plate", rows});
  }
  for (const [face, data] of Object.entries(enclosure?.faces ?? {})) {
    if (!data?.items.length) continue;
    groups.push({
      title: `Face · ${face}`,
      detail: "Viewed from outside",
      rows: data.items.map(item => ({
        instance: item.id,
        cells: [
          name(item.id),
          material(item.part ?? parts[item.id]?.part),
          xy(item.at),
          join(
            item.turns && `Turns ${name(item.turns)}`,
            item.cable && `Cable ${name(item.cable)}`,
            parts[item.id]?.purpose,
          ),
        ],
      })),
    });
  }
  const gaps = [
    ...(layout.unplaced ?? []).map(path => missing("Position missing", name(path))),
    ...(layout.absent ?? []).map(note => missing("Absent from this assembly", note)),
  ];
  if (!groups.length && !gaps.length) gaps.push(missing("No placement instructions"));
  if (gaps.length) groups.push({title: "Unresolved placement", rows: gaps});
  view.note = "Coordinates are measured from the top left. Rail offsets locate the left edge of each part.";
  return view;
}

function cabinet(one: Bench): View[] {
  function end(value?: WireEnd): Field[] {
    const lands: Field[] = [];
    for (const point of value?.lands ?? []) {
      lands.push(["Terminal", `${point.part}:${point.port}`], ["Strip", strip(point.strip)]);
    }
    if (!lands.length) lands.push(["Terminal", "Landing missing"]);
    return [...lands, ...termination(value)];
  }
  const routes = new Map(one.layout?.estimates?.map(route => [route.conductor, route]));
  const wires = one.wires ?? [];
  return [
    placement(one),
    {
      title: "Wiring",
      columns: ["Wire", "End 1", "End 2"],
      groups: [
        {
          title: "Point to point",
          rows: wires.length
            ? wires.map(row => {
                const route = routes.get(row.connection);
                const blocked = !row.from?.lands?.length || !row.to?.lands?.length;
                const conductor = wire(row, !!route && route.authored == null);
                const ends = [end(row.from), end(row.to)];
                const landings = [row.from, row.to].map(
                  e => e?.lands?.map(l => `${l.part}:${l.port}`).join(", ") || "—",
                );
                return {
                  connection: row.connection,
                  landings,
                  hint: landings.join(" — "),
                  colour: row.colour,
                  fields: [conductor, ...ends],
                  cells: [lines(row.conductor, describe(conductor)), ...ends.map(describe)],
                  blocked,
                  issue: join(
                    blocked ? "Landing missing" : "",
                    !describe(termination(row.from)) || !describe(termination(row.to)) ? "Termination missing" : "",
                    !row.length ? "Length missing" : "",
                  ),
                };
              })
            : [missing("No wiring instructions")],
        },
      ],
    },
  ];
}

export const rows = (view: View) => view.groups.flatMap(group => group.rows);
export function instructions(one: Bench) {
  const views = one.kind === "harness" ? harness(one) : cabinet(one);
  // Ordinals within a versioned document keep duplicate cavities, labels
  // and shared terminals independent even when their printed names match.
  for (const view of views)
    rows(view).forEach((row, i) => {
      const failed = row.connection ? one.failed?.[row.connection] : undefined;
      const hardware = row.instance ? one.failed?.[row.instance] : undefined;
      // A fit finding covers the whole connector as well as the affected
      // conductor. Only flag the actual wire for that check.
      const checks = new Set([...(failed ?? []), ...(hardware ?? []).filter(check => !row.cavity || check !== "fit")]);
      if (checks.size)
        row.issue = join(row.issue, `Failed check · ${[...checks].map(c => c.replaceAll("-", " ")).join(", ")}`);
      if (!row.blocked) row.id ??= `${view.title}-${i}`;
    });
  return views;
}
