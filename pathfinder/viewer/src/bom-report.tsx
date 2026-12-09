/* The bill of materials of a scope, as a table: a heading row per
 * assembly, a row per part, each part's record and the instances that are
 * it. What is counted is bom.ts's; this only shows it.
 *
 * Also what both table reports are made of: the pane they are drawn into,
 * the column a click sorts on, and the file an export saves.
 */
import {type ComponentChild, render as mount} from "preact";
import type {Context} from "./context.ts";
import type {Part} from "./design.gen.ts";
import * as PF from "./model.ts";
import {
  csv,
  deltaText,
  ends,
  fields,
  lengthText,
  named,
  ordered,
  type Report,
  type ReportRow,
  relative,
  report,
} from "./bom.ts";
import type {BomState} from "./state.ts";
import {$} from "./ui.ts";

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
const SORTS = [
  ["part", "Part"],
  ["quantity", "Quantity"],
  ["length", "Material length"],
] as const;

/** A part's record, each value under its key, and its datasheet where it
 * links to one. */
function Fields({part}: {part: Part}) {
  const datasheet = typeof part.datasheet === "string" && /^https?:\/\//.test(part.datasheet) ? part.datasheet : null;
  return (
    <dl class="bom-fields">
      {fields(part).map(([key, text]) => (
        <div class="bom-field" data-field={key} key={key}>
          <dt>{key}</dt>
          <dd>{text}</dd>
        </div>
      ))}
      {datasheet && (
        <div class="bom-field">
          <a class="datasheet-link" href={datasheet} target="_blank" rel="noopener noreferrer">
            Datasheet
          </a>
        </div>
      )}
    </dl>
  );
}

/** What a row is: the ends a termination finishes, the places mounting
 * hardware sits, the components a part is fitted to, else the instances,
 * each of which selects itself. */
function Sources({row, scope, merged, select}: {row: ReportRow; scope: string} & Pick<Context, "merged" | "select">) {
  const items = row.current.quantity ? row.current.items : row.previous.items;
  if (row.termination)
    return (
      <div class="bom-sources">
        {items.flatMap(item => (item.termination ? [ends(item.termination, scope)] : [])).join(", ")}
      </div>
    );
  if (row.mounting)
    return (
      <div class="bom-sources">{items.flatMap(item => (item.mounting ? [item.mounting.label] : [])).join(", ")}</div>
    );
  return (
    <div class="bom-sources">
      {items.map((item, n) => {
        const kind = merged.connections.has(item.path) ? "connections" : "instances";
        const who = kind === "connections" ? PF.connectionName(merged, item.path) : relative(item.path, scope);
        const label = item.fitted ? `${item.fitted.role} of ${who}` : who;
        return [
          n ? ", " : null,
          <button
            key={item.path}
            class="link"
            type="button"
            data-bom-instance={item.path}
            onClick={() => select(kind, item.path)}
          >
            {label}
          </button>,
        ];
      })}
    </div>
  );
}

/** One table for the scope: a heading row per assembly, a row per part,
 * what is made after what is bought under a heading of its own. The
 * sortable columns sort on a click and reverse on the next. */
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
  ctx: Pick<Context, "merged" | "select" | "updateReport">;
}) {
  const groups = new Map<string, ReportRow[]>();
  for (const row of rows) groups.set(row.assembly, [...(groups.get(row.assembly) ?? []), row]);
  return (
    <>
      <div class="report-controls">
        <button
          class="report-action"
          type="button"
          data-report-focus="export"
          onClick={() => save(csv(data, rows), "text/csv;charset=utf-8", `${scope.replaceAll("/", "-")}-bom.csv`)}
        >
          Export CSV
        </button>
      </div>
      <table class="bom-table">
        <thead>
          <tr>
            {SORTS.map(([name, label]) => (
              <th scope="col" key={name}>
                <SortButton name={name} label={label} state={state} update={ctx.updateReport} />
              </th>
            ))}
            {data.comparison &&
              ["Previous", "Δ quantity", "Previous length", "Δ length"].map(name => (
                <th scope="col" key={name}>
                  {name}
                </th>
              ))}
          </tr>
        </thead>
        {[...groups].map(([assembly, items]) => (
          <tbody data-assembly={assembly} key={assembly}>
            <tr class="bom-group">
              <th colSpan={data.comparison ? 7 : 3} scope="rowgroup">
                {relative(assembly, scope)}
              </th>
            </tr>
            {items.map((row, n) => [
              row.made && !items[n - 1]?.made ? (
                <tr class="bom-make" key="made">
                  <th colSpan={data.comparison ? 7 : 3} scope="rowgroup">
                    Made
                  </th>
                </tr>
              ) : null,
              <tr data-bom-row={row.id} data-supply={row.made ? "make" : "buy"} key={row.id}>
                <td>
                  <div class="bom-title">{named(row.part)}</div>
                  <Fields part={row.part} />
                  <Sources row={row} scope={scope} merged={ctx.merged} select={ctx.select} />
                </td>
                <td>{String(row.current.quantity)}</td>
                <td>{lengthText(row.current)}</td>
                {data.comparison && [
                  <td key="previous">{String(row.previous.quantity)}</td>,
                  <td key="delta">{deltaText(row.delta)}</td>,
                  <td key="previous-length">{lengthText(row.previous)}</td>,
                  <td key="length-delta">
                    {row.lengthDelta === null ? "Not recorded" : `${deltaText(row.lengthDelta)} mm`}
                  </td>,
                ]}
              </tr>,
            ])}
          </tbody>
        ))}
      </table>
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
  const shown = {merged: ctx.merged, select: ctx.select, updateReport: ctx.updateReport};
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
