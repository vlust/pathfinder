/* The findings of a scope in one table: a row per check, its outcome now
 * and, where a build is compared, before. A row opens to the finding's
 * card, whose subjects select there. What is listed is validation.ts's;
 * this only shows it.
 */
import {Picture} from "./pictures.tsx";
import {SortButton, save, showReport} from "./bom-report.tsx";
import type {Context} from "./context.ts";
import * as PF from "./model.ts";
import type {ValidationState} from "./state.ts";
import {OUTCOMES} from "./ui.ts";
import {changeLabel, exported, ordered, type Report, type Row, recordCard, report} from "./validation.ts";

type Shown = Pick<Context, "current" | "old" | "freshness" | "select" | "selectFinding" | "updateReport">;

/** A finding opened: its card in this build, and in the one before where
 * it was recorded there. The card is validation.ts's, which the selection
 * panel draws too, so it is put in as it is drawn. */
function Expansion({row, ctx}: {row: Row; ctx: Shown}) {
  const fill = (list: HTMLUListElement | null) => {
    if (!list) return;
    const cards = [];
    if (row.current) cards.push(recordCard(ctx, row.current, row.current, ctx.current));
    if (row.previous && ctx.old) cards.push(recordCard(ctx, row.previous, row.previous, ctx.old, "previous"));
    list.replaceChildren(...cards);
  };
  return (
    <section class="validation-expansion" aria-label={`Details for ${row.finding.check}`}>
      <ul class="record-list finding-list" ref={fill} />
    </section>
  );
}

/** What the scope's build said about its sources, this one's and the one
 * before's. */
function Diagnostics({data}: {data: Report}) {
  const all = [...data.current.diagnostics, ...data.previous.diagnostics.map(one => ({...one, previous: true}))];
  if (!all.length) return null;
  return (
    <ul class="record-list diagnostics">
      {all.map((one, n) => (
        <li key={n}>{`${one.level}: ${one.at} — ${one.message}${"previous" in one ? " (previous build)" : ""}`}</li>
      ))}
    </ul>
  );
}

/** One check's row, and its card below it while it is open. */
function FindingRow({row, open, comparison, ctx}: {row: Row; open: boolean; comparison: boolean; ctx: Shown}) {
  const now = row.current;
  return (
    <>
      <tr data-finding-row={row.id} data-outcome={row.finding.outcome} class={open ? "selected" : undefined}>
        <td>
          <button
            class="link"
            type="button"
            data-report-focus={row.id}
            aria-expanded={open}
            onClick={() => ctx.selectFinding(row)}
          >
            {row.finding.check}
          </button>
        </td>
        <td>
          <span class={now ? `validation-outcome ${now.outcome}` : "validation-outcome unrecorded"}>
            {now && <Picture name={now.outcome} class="outcome-mark" />}
            {now ? OUTCOMES[now.outcome] : "Not recorded"}
          </span>
        </td>
        <td>
          <div>{row.finding.coverage.join(", ") || "Unresolved subject"}</div>
          <p class="finding-message">{row.finding.message}</p>
        </td>
        {comparison && [
          <td key="previous">{row.previous ? OUTCOMES[row.previous.outcome] : "Not recorded"}</td>,
          <td key="change">{changeLabel(row.change)}</td>,
        ]}
      </tr>
      {open && (
        <tr class="validation-detail-row">
          <td colSpan={comparison ? 5 : 3}>
            <Expansion row={row} ctx={ctx} />
          </td>
        </tr>
      )}
    </>
  );
}

/** The findings of this scope in one table. The outcome filter narrows
 * it; a sortable column sorts on a click and reverses on the next. */
function ValidationReport({
  data,
  rows,
  scope,
  state,
  ctx,
}: {
  data: Report;
  rows: Row[];
  scope: string;
  state: ValidationState;
  ctx: Shown;
}) {
  const columns: (readonly [string | null, string])[] = [
    ["check", "Rule"],
    ["outcome", "Outcome"],
    [null, "Affected objects"],
    ...(data.comparison
      ? ([
          [null, "Previous outcome"],
          ["change", "Change"],
        ] as const)
      : []),
  ];
  return (
    <>
      <div class="report-controls">
        <select
          data-report-focus="outcome"
          aria-label="Outcome"
          value={state.outcome}
          onChange={event => ctx.updateReport({outcome: event.currentTarget.value})}
        >
          {[["all", "All outcomes"], ...Object.entries(OUTCOMES)].map(([value, text]) => (
            <option value={value} key={value}>
              {text}
            </option>
          ))}
        </select>
        <button
          class="report-action"
          type="button"
          data-report-focus="export"
          onClick={() =>
            save(
              exported(data, rows, ctx.freshness),
              "application/json",
              `${scope.replaceAll("/", "-")}-validation.json`,
            )
          }
        >
          Export JSON
        </button>
      </div>
      <Diagnostics data={data} />
      <table class="bom-table validation-table">
        <thead>
          <tr>
            {columns.map(([name, label]) => (
              <th scope="col" key={label}>
                {name ? <SortButton name={name} label={label} state={state} update={ctx.updateReport} /> : label}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map(row => (
            <FindingRow
              key={row.id}
              row={row}
              open={state.expanded === row.id}
              comparison={data.comparison}
              ctx={ctx}
            />
          ))}
        </tbody>
      </table>
    </>
  );
}

/** Draw the scope's findings into the report pane. */
export function render(ctx: Context, ticket: number) {
  const state = ctx.reportState<ValidationState>(),
    scope = ctx.scope;
  const data = report(ctx.current, ctx.old, scope),
    rows = ordered(data, PF.DOMAINS, state);
  // What the table reads of the state, read here: the table is drawn
  // again when the drawing is, and never on its own.
  const shown: Shown = {
    current: ctx.current,
    old: ctx.old,
    freshness: ctx.freshness,
    select: ctx.select,
    selectFinding: ctx.selectFinding,
    updateReport: ctx.updateReport,
  };
  showReport(
    <ValidationReport data={data} rows={rows} scope={scope} state={state} ctx={shown} />,
    `Validation of ${scope}`,
    state,
  );
  ctx.finish(ticket, {provider: "validation", availability: "ready", rows: String(rows.length)});
}
