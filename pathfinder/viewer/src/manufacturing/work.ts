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

// A single set of rows feeds the checklist, the progress counts and the
// permanent record. Reference rows and missing instructions are never jobs.
export interface Row {
  cells: string[];
  hint?: string;
  label?: string;
  instance?: string;
  connection?: string;
  mounting?: string;
  cavity?: string;
  colour?: string;
  issue?: string;
  blocked?: boolean;
  id?: string;
}
export interface Group {
  title: string;
  detail?: string;
  rows: Row[];
}
export interface View {
  title: string;
  note?: string;
  columns: string[];
  groups: Group[];
  reference?: boolean;
}
const join = (...items: (string | undefined | null)[]) => items.filter(Boolean).join(" · ");
const lines = (...items: (string | undefined | null)[]) => items.filter(Boolean).join("\n");
const missing = (issue: string, name = "—"): Row => ({cells: [name], issue, blocked: true});
const finish = (end?: Finished) => {
  const parts = end?.parts?.map(part).filter(Boolean).join(" + ");
  return parts && end?.form && parts.startsWith(end.form) ? parts : lines(end?.form, parts);
};
const wire = (row: Pick<Cavity, "conductor" | "colour" | "gauge" | "length">) =>
  lines(join(row.conductor, row.colour), join(size(row.gauge), size(row.length)));

function harness(one: Bench): View[] {
  const here = (path?: string) => local(path, one.assembly);
  const cuts = one.cutlist ?? [];
  const lengths = new Map(cuts.map(cut => [cut.instance ?? cut.connection, cut.length]));
  function cavity(row: Cavity): Row {
    if (!row.conductor) {
      if (!row.spare) return missing("No conductor or spare designation", row.cavity);
      return {cells: [row.cavity, "Spare", "", finish(row) || "No parts specified"]};
    }
    const cable = here(row.cable);
    const core = row.layers?.length ? `Screen · ${row.layers.join(" + ")}` : `Core ${row.conductor.split("/").at(-1)}`;
    const length = row.length ?? lengths.get(row.cable ?? row.connection);
    const opposite = row.destinations?.map(d => `${here(d.instance)}:${d.name.replace(/^back\./, "")}`).join(", ");
    const far = one.leads?.[`${row.connection}#${row.end === "a" ? "b" : "a"}`];
    const landing = opposite || (far?.free ? "Free end" : far ? "Flying lead" : "");
    const cut = strip(row.strip);
    return {
      cells: [
        row.cavity,
        lines(wire({...row, length}), join(cable && `Cable ${cable} · ${core}`, row.pair && `Pair ${row.pair}`)),
        lines(landing, finish(far), row.marker && `Marker ${row.marker}`),
        lines(finish(row), cut && `Strip ${cut}`),
      ],
      issue: join(
        !finish(row) ? "Termination missing" : "",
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
  if (cuts.length)
    views.push({
      title: "Cut list",
      columns: ["Item", "Material", "Cut length", "Route"],
      groups: [
        {
          title: "Prepare materials",
          rows: cuts.map(cut => {
            const route = cut.route?.length;
            const short = route && cut.length && route.unit === cut.length.unit && cut.length.value < route.value;
            return {
              instance: cut.instance,
              connection: cut.connection,
              cells: [
                cut.designator || here(cut.instance),
                part(cut.part),
                size(cut.length),
                lines(size(route), cut.route?.segments?.join(" → ")),
              ],
              issue: short ? "Cut shorter than route" : !cut.length ? "Cut length missing" : "",
              blocked: short || !cut.length,
            };
          }),
        },
      ],
    });
  if (one.labels?.length)
    views.push({
      title: "Markers",
      columns: ["Text", "At", "Apply to", "Material"],
      groups: [
        {
          title: "Apply markers",
          rows: one.labels.map(label => ({
            instance: label.at && `${one.assembly}/${label.at}`,
            connection: label.on?.split("#")[0],
            hint: label.at,
            cells: [label.text, label.at || "—", here(label.on).replace(/^connection:/, ""), part(label.part)],
          })),
        },
      ],
    });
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
  const component = (path: string): Row => {
    const item = hardware.get(path);
    const place = placed[path];
    if (!place && !item) return missing("Position missing", name(path));
    const offset = item?.offset ?? place?.offset;
    const on = place?.on?.map(name).join(", ");
    const position = on ? `Fit to ${on}` : offset != null ? `${mm(offset)} from left` : xy((place ?? item!).at);
    const spec = item?.part ?? parts[path]?.part;
    return {
      instance: path,
      mounting: item ? `item:${path}` : undefined,
      cells: [
        name(path),
        material(spec),
        position,
        join(parts[path]?.purpose, place?.rotation ? `Rotate ${place.rotation}°` : ""),
      ],
      issue: !material(spec) ? "Part missing" : "",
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
  const end = (end?: WireEnd) =>
    lines(
      end?.lands?.map(p => lines(`${p.part}:${p.port}`, p.strip && `Strip ${strip(p.strip)}`)).join("\n") ||
        "Landing missing",
      finish(end) || "Termination missing",
    );
  const routes = new Map(one.layout?.estimates?.map(route => [route.conductor, route]));
  const wires = one.wires ?? [];
  const views: View[] = [
    placement(one),
    {
      title: "Wiring",
      columns: ["Wire", "From", "To", "Duct route"],
      groups: [
        {
          title: "Point to point",
          rows: wires.length
            ? wires.map(row => {
                const route = routes.get(row.connection);
                const blocked = !row.from?.lands?.length || !row.to?.lands?.length;
                return {
                  connection: row.connection,
                  label: row.conductor,
                  hint: [row.from, row.to]
                    .map(e => e?.lands?.map(l => `${l.part}:${l.port}`).join(", ") || "—")
                    .join(" → "),
                  colour: row.colour,
                  cells: [
                    lines(wire(row), route && route.authored == null ? "Layout length" : ""),
                    end(row.from),
                    end(row.to),
                    route?.ducts?.join(" → ") || (route?.route?.length ? "Direct" : "No path supplied"),
                  ],
                  blocked,
                  issue: join(
                    blocked ? "Landing missing" : "",
                    !finish(row.from) || !finish(row.to) ? "Termination missing" : "",
                    !row.length ? "Length missing" : "",
                  ),
                };
              })
            : [missing("No wiring instructions")],
        },
      ],
    },
  ];
  if (one.strips?.length)
    views.push({
      title: "Terminal strips",
      reference: true,
      columns: ["Block", "Part", "Point · wire → destination", "Fitted"],
      groups: one.strips.map(strip => ({
        title: strip.strip,
        detail: `Rail ${strip.rail}`,
        rows: (strip.blocks ?? []).map(block => {
          const placed = rows(views[0]).find(r => r.instance === block.instance);
          return {
            instance: block.instance,
            cells: [
              lines(block.block, block.purpose),
              placed?.cells[1] || "",
              lines(
                ...(block.points ?? []).map(
                  point =>
                    `${point.point} · ${point.wires?.map(w => `${w.conductor} → ${w.to.join(", ")}`).join(", ") || "—"}`,
                ),
              ),
              lines(...(block.points ?? []).flatMap(point => point.fitted || [])),
            ],
            issue: placed?.issue,
          };
        }),
      })),
    });
  return views;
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
      if (view.reference) row.id = rows(views[0]).find(r => r.instance && r.instance === row.instance)?.id;
      else if (!row.blocked) row.id = `${view.title}-${i}`;
    });
  return views;
}
