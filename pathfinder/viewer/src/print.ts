/* Printing: an assembly as a bench builds it, on whole pages.
 *
 * The tables are what the build derived, the page's `bench` record: for a
 * harness the cut list, one termination table per connector, the label list
 * and the bill; for a cabinet the wire list, the terminal strip table and the
 * bill. The drawings in front of them are the assembly's Layout, drawn for
 * the page: a harness's board, a cabinet's mounting plate and each face of
 * its enclosure. Every page is A3 landscape with a title block naming the
 * project, the assembly, the sheet it is described in and the commit it was
 * built from.
 *
 * A table row is one line, cut short where its text is longer, so how many
 * rows a page holds is known before anything is laid out: a table runs on
 * to the next page, and the page count is the same in every browser.
 */
import type {Commit, JsonValue} from "./design.gen.ts";
import {type Bench, type BenchPart, type WireEnd, local, part, size, strip, text} from "./bench.ts";
import * as PFUI from "./ui.ts";
const {el} = PFUI;

/** A table: its caption, its columns as [heading, width in %, value], and
 * its rows. */
interface Table<Row> {
  caption: string;
  columns: [string, number, (row: Row) => string | null | undefined][];
  rows: Row[];
}
/** A table of any rows, as a page holds it. */
type Tabled = Omit<Table<never>, "rows"> & {rows: readonly unknown[]};
/** A section of the pages: its title, and the tables it holds. */
type Section = [string, Tabled[]];
/** A page: its title, and its drawing or its tables. */
interface Page {
  title: string;
  drawing?: SVGSVGElement;
  tables?: Tabled[];
}
/** A drawing the shell made for the pages, under its title. */
export interface Drawing {
  title: string;
  svg: SVGSVGElement;
}
// Table rows on a page, at 5 mm each, under the page's heading and above
// its title block.
const ROWS = 44;
// A table's caption and its header take two rows; a table is not started
// with fewer than this many rows left on the page.
const HEAD = 2,
  LEAST = 3;
const read = (id: string): unknown => {
  try {
    return JSON.parse(document.getElementById(id)?.textContent || "null");
  } catch (_) {
    return null;
  }
};
// What the build wrote: `{commit, bench}`.
export interface Tables {
  bench: Bench[];
  commit: Commit | null;
}
let data = (read("bench") || {bench: [], commit: null}) as Tables;
export function replaceTables(tables: Tables | null) {
  data = tables && Array.isArray(tables.bench) ? tables : {bench: [], commit: null};
}
const entry = (path: string) =>
  (data.bench || []).find(one => one.assembly === path && one.has_layout !== false) || null;

/** Export the selected scope from a saved viewer as well as a live one.
 * Only the work records and the independent document template travel. */
export function manufacturing(scope: string) {
  const entries = (data.bench ?? []).filter(
    one => one.kind !== "rack" && (one.assembly === scope || one.assembly.startsWith(`${scope}/`)),
  );
  if (!entries.length) return null;
  return () => {
    const [head, tail] = read("manufacturing") as [string, string];
    const bench = entries.map(({bill, ...one}) => one);
    const json = JSON.stringify({commit: data.commit, bench}).replaceAll("<", "\\u003c");
    return head + json + tail;
  };
}

const finish = (form: string | undefined, parts: BenchPart[] | undefined) =>
  [...(parts || []).map(part), (parts || []).length ? "" : form || ""].filter(Boolean).join(" + ");
const table = <Row>(caption: string, columns: Table<Row>["columns"], rows: Row[]): Table<Row> => ({
  caption,
  columns,
  rows,
});

function bill(one: Bench) {
  return table(
    "Bill of materials",
    [
      ["Qty", 5, item => String(item.quantity)],
      ["Part", 28, item => part(item.part)],
      ["What", 16, item => text(item.part?.kind)],
      ["Manufacturer", 12, item => text(item.part?.manufacturer) || text(item.part?.standard)],
      ["Length", 8, item => size(item.total_length)],
      [
        "Where",
        31,
        item =>
          (item.instances || item.mounted || item.labels || item.parts || item.terminations || [])
            .map(at => text(at).replaceAll(`${one.assembly}/`, "").replaceAll("connection:", ""))
            .join(", "),
      ],
    ],
    one.bill || [],
  );
}

function harness(one: Bench): Section[] {
  const cut = table(
    "Cut list",
    [
      ["Item", 14, row => row.designator || local(row.instance, one.assembly)],
      ["Part", 46, row => part(row.part)],
      ["Cut length", 14, row => size(row.length)],
      ["Route", 14, row => (row.route?.length ? size(row.route.length) : "")],
      ["Sections", 12, row => (row.route?.segments || []).join(" ")],
    ],
    one.cutlist || [],
  );
  const connectors = (one.terminations || []).map(connector =>
    table(
      `Terminations ${connector.designator} · ${part(connector.part)}`,
      [
        ["Cavity", 8, row => row.cavity],
        ["Conductor", 14, row => row.conductor || (row.spare ? "spare" : "—")],
        ["Colour", 9, row => row.colour || ""],
        ["Size", 9, row => size(row.gauge)],
        ["Strip", 9, row => strip(row.strip)],
        ["Contact or ferrule", 51, row => finish(row.form, row.parts)],
      ],
      connector.rows || [],
    ),
  );
  const labels = table(
    "Labels",
    [
      ["Text", 30, label => label.text],
      ["Marker", 34, label => part(label.part)],
      ["At", 12, label => label.at || ""],
      ["On", 24, label => local(label.on, one.assembly).replace(/^connection:/, "")],
    ],
    one.labels || [],
  );
  return [
    ["Cut list", [cut]],
    ["Termination tables", connectors],
    ["Labels", [labels]],
    ["Bill of materials", [bill(one)]],
  ];
}

function cabinet(one: Bench): Section[] {
  const end = (side: WireEnd | undefined) => (side?.lands || []).map(at => `${at.part}:${at.port}`).join(", ");
  const wires = table(
    "Wire list",
    [
      ["Wire", 7, row => row.conductor],
      ["Colour", 6, row => row.colour || ""],
      ["Size", 7, row => size(row.gauge)],
      ["Length", 7, row => size(row.length)],
      ["From", 15, row => end(row.from)],
      ["Finish", 22, row => finish(row.from?.form, row.from?.parts)],
      ["To", 15, row => end(row.to)],
      ["Finish", 21, row => finish(row.to?.form, row.to?.parts)],
    ],
    one.wires || [],
  );
  const strips = (one.strips || []).map(strip => {
    const rows: {block: string; purpose: string; point: string; wire?: string; to?: string; fitted?: string}[] = [];
    for (const block of strip.blocks || []) {
      let first = true;
      for (const point of block.points || []) {
        const lines = [
          ...(point.wires || []).map(wire => ({wire: wire.conductor, to: wire.to.join(", ")})),
          ...(point.fitted?.length ? [{fitted: point.fitted.join(", ")}] : []),
        ];
        for (const line of lines.length ? lines : [{}]) {
          rows.push({
            block: first ? block.block : "",
            purpose: first ? block.purpose || "" : "",
            point: point.point,
            ...line,
          });
          first = false;
        }
      }
    }
    return table(
      `Terminal strip ${strip.strip} · rail ${strip.rail}`,
      [
        ["Block", 10, row => row.block],
        ["Point", 8, row => row.point],
        ["Wire", 9, row => row.wire || ""],
        ["To", 24, row => row.to || ""],
        ["Fitted", 19, row => row.fitted || ""],
        ["Purpose", 30, row => row.purpose],
      ],
      rows,
    );
  });
  return [
    ["Wire list", [wires]],
    ["Terminal strips", strips],
    ["Bill of materials", [bill(one)]],
  ];
}

// Tables onto pages: each section starts a page, a table follows the one
// before it while it fits, and one longer than what is left runs on.
function paginate(sections: Section[]): Page[] {
  const pages: Page[] = [];
  for (const [title, tables] of sections) {
    let page: Page = {title, tables: []},
      left = 0;
    const open = () => {
      page = {title, tables: []};
      pages.push(page);
      left = ROWS;
    };
    open();
    for (const one of tables) {
      let rows = one.rows,
        continued = false;
      do {
        if (left < HEAD + Math.min(LEAST, Math.max(rows.length, 1))) open();
        const take = rows.slice(0, Math.max(0, left - HEAD));
        page.tables!.push({...one, caption: continued ? `${one.caption} (continued)` : one.caption, rows: take});
        left -= HEAD + take.length;
        rows = rows.slice(take.length);
        continued = true;
        if (rows.length) open();
      } while (rows.length);
    }
  }
  return pages;
}

function drawn(one: Tabled, title: string) {
  const tableElement = el("table", undefined, "print-table");
  const columns = el("colgroup");
  for (const [, width] of one.columns) {
    const column = el("col");
    column.style.width = `${width}%`;
    columns.append(column);
  }
  const head = el("tr");
  for (const [heading] of one.columns) head.append(el("th", heading));
  const body = el("tbody");
  for (const row of one.rows) {
    const line = el("tr");
    for (const [, , value] of one.columns) {
      // Each row is one of those the table's own columns read.
      const text = String(value(row as never) ?? "");
      const cell = el("td", text);
      cell.title = text;
      line.append(cell);
    }
    body.append(line);
  }
  const header = el("thead");
  header.append(head);
  tableElement.append(columns, header, body);
  const block = el("section", undefined, "print-block");
  // A caption that only says what the page heading says is left off; its
  // row stays counted, so the page holds what was counted.
  const caption = el("h2", one.caption);
  if (one.caption === title) caption.className = "print-caption-same";
  block.append(caption, tableElement);
  return block;
}

/** What a title block names besides the page. */
interface Meta {
  // The project's name as its sheet states it.
  project: JsonValue;
  name: string;
  kind: string;
  sheet?: string | null;
}
function titleBlock(meta: Meta, page: Page, number: number, count: number) {
  const block = el("dl", undefined, "print-title");
  const commit = data.commit
    ? data.commit.id + (data.commit.modified ? ", with changes not committed" : "")
    : "not in a repository";
  for (const [term, value] of [
    ["Project", String(meta.project)],
    ["Assembly", `${meta.name} · ${meta.kind}`],
    ["Sheet", meta.sheet || ""],
    ["Page", `${page.title} · ${number} of ${count}`],
    ["Commit", commit],
  ]) {
    const row = el("div");
    row.append(el("dt", term), el("dd", value));
    block.append(row);
  }
  return block;
}

// The pages of an assembly: its drawings, then its tables. `drawings`
// are [{title, svg}], drawn by the shell; `meta` names the project.
function pages(one: Bench, drawings: readonly Drawing[]): Page[] {
  const sections = one.kind === "harness" ? harness(one) : cabinet(one);
  return [...drawings.map(drawing => ({title: drawing.title, drawing: drawing.svg})), ...paginate(sections)];
}

// The printed document: every page, numbered, with its title block.
function render(one: Bench, drawings: readonly Drawing[], project: JsonValue) {
  const meta: Meta = {project, name: one.name || local(one.assembly, ""), kind: one.kind, sheet: one.sheet};
  const all = pages(one, drawings);
  const root = el("div");
  root.id = "print";
  root.dataset.assembly = one.assembly;
  root.dataset.pages = String(all.length);
  all.forEach((page, n) => {
    const sheet = el("article", undefined, "print-page");
    sheet.dataset.page = String(n + 1);
    const body = el("div", undefined, "print-body");
    body.append(el("h1", page.title));
    if (page.drawing) {
      const frame = el("div", undefined, "print-drawing-frame");
      frame.append(page.drawing);
      body.append(frame);
    }
    for (const one of page.tables || []) body.append(drawn(one, page.title));
    sheet.append(body, titleBlock(meta, page, n + 1, all.length));
    root.append(sheet);
  });
  return root;
}

export {entry, pages, render, ROWS};
