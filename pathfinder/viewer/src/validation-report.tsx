/* The findings of a scope in one table: a row per check, its outcome now
 * and, where a build is compared, before. A row opens to the finding's
 * card, whose subjects select there. What is listed is validation.ts's;
 * this only shows it.
 */
import {Fragment} from "preact";
import {Picture} from "./pictures.tsx";
import {SortButton, save, showReport} from "./bom-report.tsx";
import type {Context} from "./context.ts";
import * as PF from "./model.ts";
import type {ValidationState} from "./state.ts";
import {localName, OUTCOMES} from "./ui.ts";
import {
  changeLabel,
  exported,
  groups,
  ruleTitle,
  ordered,
  type Report,
  type Row,
  recordCard,
  report,
} from "./validation.ts";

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
  const {check, coverage, message} = row.finding;
  const primary = check.startsWith("power-") ? row.finding.subjects[0]?.id : undefined;
  const prefix = `${ctx.current.design.root}/`;
  const short = (id: string) => (id.startsWith(prefix) ? id.slice(prefix.length) : id);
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
            {ruleTitle(check)}
            <small>{check}</small>
          </button>
        </td>
        <td>
          <span class={now ? `validation-outcome ${now.outcome}` : "validation-outcome unrecorded"}>
            {now && <Picture name={now.outcome} class="outcome-mark" />}
            {now ? OUTCOMES[now.outcome] : "Not recorded"}
          </span>
        </td>
        <td>
          <div class="finding-objects">
            {primary ? short(primary) : coverage.slice(0, 2).map(short).join(", ") || "Unresolved subject"}
            {!primary && coverage.length > 2 && <span> +{coverage.length - 2} more</span>}
          </div>
          <p class="finding-message">{primary ? message.replaceAll(prefix, "") : message}</p>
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
    ["check", "Check"],
    ["outcome", "Outcome"],
    [null, "Affected objects and evidence"],
    ...(data.comparison
      ? ([
          [null, "Previous outcome"],
          ["change", "Change"],
        ] as const)
      : []),
  ];
  const sections = groups(rows);
  const cols = columns.length;
  const changeFilter = (outcome: string) =>
    ctx.updateReport({outcome, top: 0, toggled: new Set<string>(), expanded: null, retained: null});
  const toggle = (id: string) => {
    const toggled = new Set(state.toggled);
    if (!toggled.delete(id)) toggled.add(id);
    ctx.updateReport({toggled});
  };
  return (
    <>
      <section class="review-counts" aria-label="Checks in this scope">
        {(
          [
            ["fail", "Violations"],
            ["advisory", "Advisories"],
            ["insufficient", "Incomplete"],
            ["pass", "Verified"],
          ] as const
        ).map(([outcome, label]) => (
          <button
            type="button"
            class={outcome}
            key={outcome}
            data-report-focus={outcome}
            aria-pressed={state.outcome === outcome}
            onClick={() => changeFilter(state.outcome === outcome ? "attention" : outcome)}
          >
            <Picture name={outcome} class="outcome-mark" />
            <strong>{data.current.verdict[outcome]}</strong>
            {data.current.verdict[outcome] === 1 && (outcome === "fail" || outcome === "advisory")
              ? OUTCOMES[outcome]
              : label}
          </button>
        ))}
      </section>
      <div class="report-controls review-controls">
        <input
          type="search"
          aria-label="Search checks"
          data-report-focus="search"
          placeholder="Search parts, rules or messages"
          value={state.query}
          onInput={event => ctx.updateReport({query: event.currentTarget.value, top: 0, toggled: new Set<string>()})}
        />
        <select
          data-report-focus="outcome"
          aria-label="Outcome"
          value={state.outcome}
          onChange={event => changeFilter(event.currentTarget.value)}
        >
          {[["attention", "Needs attention"], ["all", "All outcomes"], ...Object.entries(OUTCOMES)].map(
            ([value, text]) => (
              <option value={value} key={value}>
                {text}
              </option>
            ),
          )}
        </select>
        <span class="review-total">
          {rows.length} of {data.rows.length} checks
        </span>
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
        {sections.map(({name, count, batches}) => {
          const open = !state.toggled.has(name);
          return (
            <tbody key={name} data-review-section={name}>
              <tr class="review-section">
                <td colSpan={cols}>
                  <button type="button" aria-expanded={open} data-report-focus={name} onClick={() => toggle(name)}>
                    <span aria-hidden="true">{open ? "▾" : "▸"}</span>
                    {name}
                    <span>{count}</span>
                  </button>
                </td>
              </tr>
              {open &&
                batches.map(({key, list}) => {
                  const {finding} = list[0];
                  const cartridge = finding.cause?.startsWith("cartridge:")
                    ? finding.cause.slice("cartridge:".length)
                    : null;
                  const host = cartridge && ctx.current.ports.get(cartridge)?.instance;
                  const title = cartridge
                    ? `${host ? `${localName(host)} · ` : ""}Select a fuse cartridge`
                    : ruleTitle(finding.check);
                  const grouped = !!cartridge || list.length >= 3;
                  // Keep confirmed violations visible until the reader folds them.
                  const expanded = !grouped || (finding.outcome === "fail") !== state.toggled.has(key);
                  return (
                    <Fragment key={key}>
                      {grouped && (
                        <tr class="review-batch">
                          <td colSpan={cols}>
                            <button
                              type="button"
                              data-report-focus={key}
                              aria-expanded={expanded}
                              onClick={() => toggle(key)}
                            >
                              <span aria-hidden="true">{expanded ? "▾" : "▸"}</span>
                              <span>{title}</span>
                              <span class={`review-state ${finding.outcome}`}>{OUTCOMES[finding.outcome]}</span>
                              <span>
                                {list.length} {list.length === 1 ? "check" : "checks"}
                              </span>
                            </button>
                          </td>
                        </tr>
                      )}
                      {expanded &&
                        list.map(row => (
                          <FindingRow
                            key={row.id}
                            row={row}
                            open={state.expanded === row.id}
                            comparison={data.comparison}
                            ctx={ctx}
                          />
                        ))}
                    </Fragment>
                  );
                })}
            </tbody>
          );
        })}
      </table>
      {!rows.length && (
        <div class="report-empty">
          {state.outcome === "attention" && !state.query
            ? "No checks need attention in this scope."
            : "No checks match this filter."}
          <button
            class="link"
            type="button"
            onClick={() => ctx.updateReport({query: "", outcome: "all", top: 0, toggled: new Set<string>()})}
          >
            Show all checks
          </button>
        </div>
      )}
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
