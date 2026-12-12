/* The bill of materials of a scope, as a table: a heading row per
 * assembly, a row per part, each part's record and the instances that are
 * it. What is counted is bom.ts's; this only shows it.
 *
 * Also what both table reports are made of: the pane they are drawn into,
 * the column a click sorts on, and the file an export saves.
 */
import {type ComponentChild, render as mount} from "preact";
import type {Context} from "./context.ts";

import * as PF from "./model.ts";
import {
  csv,
  deltaText,
  ends,
  fields,
  type Item,
  lengthText,
  named,
  ordered,
  type Report,
  type ReportRow,
  type Summary,
  relative,
  report,
} from "./bom.ts";
import type {BomState} from "./state.ts";
import {$} from "./ui.ts";
import {manufacturing} from "./print.ts";

// --- What both table reports share -------------------------------------------
// What was last drawn into the pane, by its first node: Source draws there
// by hand, so a tree drawn before is let go of once the pane holds
// something else.
let drawn: ChildNode | null = null;
/** Draw a table report into the page's report pane. It comes back where
 * it was scrolled to, and a control that had the focus keeps it. */
export function showReport(view: ComponentChild, label: string, state: {top: number; left: number}) {
  const host = $("report"),
    active = document.activeElement;
  const focused = active instanceof HTMLElement && host.contains(active) ? active.dataset.reportFocus : undefined;
  if (host.firstChild !== drawn) {
    mount(null, host);
    host.replaceChildren();
  }
  host.setAttribute("aria-label", label);
  mount(view, host);
  drawn = host.firstChild;
  host.scrollTo(state.left, state.top);
  if (focused)
    host.querySelector<HTMLElement>(`[data-report-focus="${CSS.escape(focused)}"]`)?.focus({preventScroll: true});
}

/** A column's heading that sorts the table on a click and reverses it on
 * the next; the arrow says which column sorts and which way. */
export function SortButton({
  name,
  label,
  state,
  update,
}: {
  name: string;
  label: string;
  state: {sort: string; descending: boolean};
  update: Context["updateReport"];
}) {
  const sorted = state.sort === name;
  return (
    <button
      class="column-sort"
      type="button"
      data-report-focus={`sort-${name}`}
      data-sort={name}
      onClick={() => update(sorted ? {descending: !state.descending} : {sort: name, descending: false})}
    >
      {label + (sorted ? (state.descending ? " ↓" : " ↑") : "")}
    </button>
  );
}

/** Save a text as a file of the reader's. */
export function save(text: string, type: string, name: string) {
  const url = URL.createObjectURL(new Blob([text], {type}));
  const link = document.createElement("a");
  link.href = url;
  link.download = name;
  link.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

// --- The bill of materials ---------------------------------------------------
type Shown = Pick<Context, "merged" | "select" | "selected" | "updateReport">;

// A catalogue number identifies a bought part. For stock without one,
// show the specification that tells two cuts or fittings apart.
function description(row: ReportRow, specs: Map<string, string>) {
  const keys = row.part.mpn
    ? ["kind", "designation"]
    : ["kind", "series", "spec", "specification", "gauge", "colour", "dn", "pn"];
  const values = keys.flatMap(key => {
    const value = specs.get(key);
    if (!value || value === named(row.part)) return [];
    if (key === "gauge" && specs.get("spec")?.includes(value)) return [];
    return [
      key === "kind"
        ? value.replaceAll("-", " ").replace(/^io /, "I/O ").replace(/^din /, "DIN ").replace(/^pe /, "PE ")
        : value,
    ];
  });
  return [...new Set(values)].join(" · ");
}

function Fields({specs, row}: {specs: Map<string, string>; row: ReportRow}) {
  const url = row.part.datasheet;
  return (
    <dl class="bom-fields">
      {[...specs].map(([key, text]) => (
        <div class="bom-field" data-field={key} key={key}>
          <dt>{key.replaceAll("_", " ")}</dt>
          <dd>{text}</dd>
        </div>
      ))}
      {typeof url === "string" && /^https?:\/\//.test(url) && (
        <div class="bom-field">
          <a class="datasheet-link" href={url} target="_blank" rel="noopener noreferrer">
            Datasheet
          </a>
        </div>
      )}
    </dl>
  );
}

function Length({summary}: {summary: Summary}) {
  if (!summary.known_length)
    return (
      <span class="bom-missing" role="img" title="Not recorded" aria-label="Not recorded">
        —
      </span>
    );
  if (summary.total_length) return <>{lengthText(summary)}</>;
  return (
    <>
      {summary.known_length.value} mm known<small>{summary.missing_lengths} unrecorded</small>
    </>
  );
}

// Keep comparisons next to the values that changed. Never subtract
// partial measurements or treat an unrecorded length as zero.
function Change({before, delta, unit = ""}: {before: string; delta: number | null; unit?: string}) {
  return (
    <small>
      was {before}
      {delta !== null && delta !== 0 && (
        <span class={delta > 0 ? "bom-increase" : "bom-decrease"}>
          {" "}
          ({deltaText(delta)}
          {unit})
        </span>
      )}
    </small>
  );
}

interface Line {
  row: ReportRow;
  specs: Map<string, string>;
  detail: string;
  items: Item[];
}

// Rank references within a matching row, keeping the complete row for export.
function lineFor(row: ReportRow, words: string[]): Line | null {
  const specs = new Map(fields(row.part));
  const detail = description(row, specs);
  const items = row.current.quantity ? row.current.items : row.previous.items;
  if (!words.length) return {row, specs, detail, items};
  const part = [row.assembly, named(row.part), detail, ...[...specs].flat()].join(" ").toLowerCase();
  const remaining = words.filter(word => !part.includes(word));
  if (!remaining.length) return {row, specs, detail, items};
  const matches: Item[] = [],
    others: Item[] = [];
  for (const item of items) {
    const label = `${item.tag} ${item.path}`.toLowerCase();
    if (remaining.every(word => label.includes(word))) matches.push(item);
    else others.push(item);
  }
  return matches.length ? {row, specs, detail, items: matches.concat(others)} : null;
}

function PartRow({line, comparison, state, ctx}: {line: Line; comparison: boolean; state: BomState; ctx: Shown}) {
  const {row, specs, detail, items} = line;
  const {current, previous} = row;
  const open = state.expandedRows.has(row.id);
  const toggle = () => {
    const expandedRows = new Set(state.expandedRows);
    if (open) expandedRows.delete(row.id);
    else expandedRows.add(row.id);
    ctx.updateReport({expandedRows});
  };
  const references = (list: typeof items) =>
    list.map((item, n) => {
      if (item.termination)
        return (
          <span key={n} title={item.termination.label}>
            {ends(item.termination, row.assembly)}
          </span>
        );
      if (item.mounting)
        return (
          <span key={n} title={item.mounting.where}>
            {item.mounting.label}
          </span>
        );
      const kind = ctx.merged.connections.has(item.path) ? "connections" : "instances";
      const who =
        kind === "connections"
          ? PF.connectionName(ctx.merged, item.path)
          : item.path === row.assembly
            ? item.path.split("/").at(-1)
            : relative(item.path, row.assembly);
      return (
        <button
          key={n}
          class="link"
          type="button"
          title={item.path}
          data-bom-instance={item.path}
          aria-current={ctx.selected.kind === kind && ctx.selected.id === item.path ? "true" : undefined}
          onClick={() => ctx.select(kind, item.path)}
        >
          {item.fitted ? `${item.fitted.role} of ${who}` : who}
        </button>
      );
    });
  const limit = row.termination ? 0 : 2;
  const more = items.length - limit;
  return (
    <>
      <tr data-bom-row={row.id} data-supply={row.made ? "make" : "buy"} class={open ? "bom-open" : ""}>
        <td>
          <button type="button" class="bom-part" aria-expanded={open} onClick={toggle}>
            <span class="bom-title">{named(row.part)}</span>
            <span class="bom-description">{detail}</span>
          </button>
        </td>
        <td>
          <div class="bom-sources">
            {references(items.slice(0, limit))}
            {more > 0 && (
              <button class="bom-more" type="button" aria-expanded={open} onClick={toggle}>
                {row.termination ? `${more} termination${more === 1 ? "" : "s"}` : open ? "Less" : `+${more}`}
              </button>
            )}
          </div>
        </td>
        <td class="bom-qty">
          {current.quantity}
          {comparison && row.delta !== 0 && <Change before={String(previous.quantity)} delta={row.delta} />}
        </td>
        <td class="bom-length">
          <Length summary={current} />
          {comparison && lengthText(previous) !== lengthText(current) && (
            <Change before={lengthText(previous)} delta={row.lengthDelta} unit=" mm" />
          )}
        </td>
      </tr>
      {open && (
        <tr class="bom-details">
          <td colSpan={4}>
            <Fields row={row} specs={specs} />
            {more > 0 && (
              <div class={row.termination ? "bom-sources bom-ends" : "bom-sources"}>
                {references(items.slice(limit))}
              </div>
            )}
          </td>
        </tr>
      )}
    </>
  );
}

function BomReport({
  data,
  rows,
  scope,
  state,
  ctx,
}: {
  data: Report;
  rows: ReportRow[];
  scope: string;
  state: BomState;
  ctx: Shown;
}) {
  const work = manufacturing(scope);
  const words = state.filter.toLowerCase().split(/\s+/).filter(Boolean);
  const groups = new Map<string, Line[]>();
  const visible: ReportRow[] = [];
  for (const row of rows) {
    const line = lineFor(row, words);
    if (!line) continue;
    const group = groups.get(row.assembly) ?? [];
    group.push(line);
    groups.set(row.assembly, group);
    visible.push(row);
  }
  const header = (name: string, label: string) => (
    <th scope="col" aria-sort={state.sort === name ? (state.descending ? "descending" : "ascending") : undefined}>
      <SortButton name={name} label={label} state={state} update={ctx.updateReport} />
    </th>
  );
  return (
    <>
      <div class="report-controls bom-controls">
        <input
          type="search"
          aria-label="Filter parts"
          placeholder="Filter parts or references"
          value={state.filter}
          data-report-focus="filter"
          onInput={event => ctx.updateReport({filter: event.currentTarget.value, top: 0})}
        />
        <button
          class="report-action"
          type="button"
          data-report-focus="export"
          disabled={!visible.length}
          onClick={() => save(csv(data, visible), "text/csv;charset=utf-8", `${scope.replaceAll("/", "-")}-bom.csv`)}
        >
          Export CSV
        </button>
        {work && (
          <button
            class="report-action"
            type="button"
            data-report-focus="manufacturing"
            onClick={() => save(work(), "text/html;charset=utf-8", `${scope.replaceAll("/", "-")}-manufacturing.html`)}
          >
            Manufacturing HTML
          </button>
        )}
      </div>
      <table class="bom-table materials">
        <colgroup>
          <col />
          <col class="bom-ref-col" />
          <col class="bom-qty-col" />
          <col class="bom-length-col" />
        </colgroup>
        <thead>
          <tr>
            {header("part", "Part")}
            <th scope="col">References</th>
            {header("quantity", "Qty")}
            {header("length", "Length")}
          </tr>
        </thead>
        {[...groups].map(([assembly, items]) => (
          <tbody data-assembly={assembly} key={assembly}>
            <tr class="bom-group">
              <th colSpan={4} scope="rowgroup">
                {assembly === scope ? scope.split("/").at(-1) : relative(assembly, scope)}
              </th>
            </tr>
            {items.map((line, n) => [
              line.row.made && !items[n - 1]?.row.made ? (
                <tr class="bom-make" key="made">
                  <th colSpan={4} scope="rowgroup">
                    Made
                  </th>
                </tr>
              ) : null,
              <PartRow key={line.row.id} line={line} comparison={data.comparison} state={state} ctx={ctx} />,
            ])}
          </tbody>
        ))}
      </table>
      {!visible.length && <div class="report-empty">{words.length ? "No matching parts" : "No parts"}</div>}
    </>
  );
}

/** Draw the scope's bill of materials into the report pane. */
export function render(ctx: Context, ticket: number) {
  const state = ctx.reportState<BomState>(),
    scope = ctx.scope;
  const data = report(ctx.current, ctx.old, scope);
  const rows = ordered(data, state);
  // What the table reads of the state, read here: the table is drawn
  // again when the drawing is, and never on its own.
  const shown = {merged: ctx.merged, selected: ctx.selected, select: ctx.select, updateReport: ctx.updateReport};
  showReport(
    <BomReport data={data} rows={rows} scope={scope} state={state} ctx={shown} />,
    `Bill of materials of ${scope}`,
    state,
  );
  ctx.finish(ticket, {
    provider: "bom",
    availability: "ready",
    rows: String(rows.length),
    made: String(rows.filter(row => row.made).length),
  });
}
