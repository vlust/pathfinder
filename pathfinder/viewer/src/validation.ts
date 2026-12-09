/* Scoped presentation of authoritative engineering results, never a check engine.
 *
 * The findings a build recorded, read for one scope and compared with the
 * build before. The table that lists them is validation-report.tsx; a
 * finding's card is here, since the selection panel shows it too.
 */
import type {Context} from "./context.ts";
import type {Diagnostic, Finding, Outcome} from "./design.gen.ts";
import * as PF from "./model.ts";
import * as PFUI from "./ui.ts";
import type {Freshness} from "./state.ts";

/** What a finding is about, resolved in the build that recorded it. */
export type Info = ReturnType<typeof PF.findingInfo>;
/** A finding as recorded, with what it is about resolved in its build. */
export type Recorded = Omit<Finding, keyof Info> & Info;
/** How a finding changed since the build before; empty where nothing is
 * compared. */
export type Change = "" | "new" | "removed" | "resolved" | "changed" | "unchanged";
/** One check's finding in this build and the one before. */
export interface Row {
  id: string;
  current: Recorded | null;
  previous: Recorded | null;
  change: Change;
  /** The finding as it stands now, else as it last stood. */
  finding: Recorded;
}
/** A scope's findings in one build, the outcome that stands for them, and
 * what the build said about its sources. */
export interface Snapshot {
  findings: Finding[];
  verdict: PF.Verdict;
  diagnostics: Diagnostic[];
}
export interface Report {
  scope: string;
  current: Snapshot;
  previous: Snapshot;
  comparison: boolean;
  rows: Row[];
}
/** How the table is ordered and filtered: by which column, which way,
 * and which outcome it shows. */
export interface Order {
  sort?: string;
  descending?: boolean;
  outcome?: string;
}
/** The domains a reading is in: a list or a set of them. */
export type Domains = readonly string[] | ReadonlySet<string>;

const rank: Record<Outcome, number> = {fail: 0, insufficient: 1, pass: 2, "not-applicable": 3};
const unresolved = (finding: Recorded | null) => !!finding && ["fail", "insufficient"].includes(finding.outcome);
/** The scope's findings and diagnostics in one build. */
export function snapshot(idx: PF.Index | null | undefined, scope: string): Snapshot {
  const findings = PF.findings(idx, scope);
  const diagnostics = idx
    ? idx.diagnostics.filter(
        one => scope === idx.design.root || PF.subject(idx, one.at).owners.some(owner => PF.within(owner, scope)),
      )
    : [];
  return {findings, verdict: PF.verdict(findings), diagnostics};
}
/** The scope's findings in this build and the one before, check by check. */
export function report(
  current: PF.Index | null | undefined,
  previous: PF.Index | null | undefined,
  scope: string,
): Report {
  const now = snapshot(current, scope),
    before = snapshot(previous, scope),
    rows = new Map<string, Omit<Row, "change" | "finding">>();
  for (const [name, data, idx] of [
    ["previous", before, previous],
    ["current", now, current],
  ] as const) {
    if (!idx) continue;
    for (const finding of data.findings) {
      let row = rows.get(finding.id);
      if (!row) {
        row = {id: finding.id, current: null, previous: null};
        rows.set(finding.id, row);
      }
      row[name] = {...finding, ...PF.findingInfo(idx, finding)};
    }
  }
  const compared = [...rows.values()].map(
    (row): Row => ({
      ...row,
      change: !previous
        ? ""
        : !row.previous
          ? "new"
          : !row.current
            ? "removed"
            : unresolved(row.previous) && !unresolved(row.current)
              ? "resolved"
              : PF.stable(row.current) !== PF.stable(row.previous)
                ? "changed"
                : "unchanged",
      // A row holds a finding from one build or the other.
      finding: (row.current || row.previous) as Recorded,
    }),
  );
  return {scope, current: now, previous: before, comparison: !!previous, rows: compared};
}
/** Whether a row is listed: in a domain shown, or in none, and of the
 * outcome the filter asks for. */
export function visible(row: Row, domains: Domains, outcome = "all") {
  const finding = row.finding,
    active: ReadonlySet<string> = PF.domainSet(domains);
  return (
    (!finding.domains.length || finding.domains.some(d => active.has(d))) &&
    (outcome === "all" || finding.outcome === outcome)
  );
}
/** The rows the table lists, filtered and in its order. */
export function ordered(data: Report, domains: Domains = PF.DOMAINS, state: Order = {}): Row[] {
  const key = (row: Row): string | number =>
    state.sort === "check" ? row.finding.check : state.sort === "change" ? row.change : rank[row.finding.outcome];
  return data.rows
    .filter(row => visible(row, domains, state.outcome))
    .sort((a, b) => {
      const x = key(a),
        y = key(b),
        order = typeof x === "number" && typeof y === "number" ? x - y : String(x).localeCompare(String(y));
      return (state.descending ? -order : order) || a.id.localeCompare(b.id);
    });
}
/** How a finding changed, in words. */
export const changeLabel = (change: Change) =>
  change === "removed" ? "No longer recorded" : change ? change[0].toUpperCase() + change.slice(1) : "";
/** The rows shown, as JSON: with the verdicts, the diagnostics and how
 * fresh the build is. */
export function exported(data: Report, rows: Row[], freshness: Freshness | {state: string; error?: string}) {
  return `${JSON.stringify(
    {
      scope: data.scope,
      freshness,
      current: data.current.verdict,
      previous: data.comparison ? data.previous.verdict : null,
      diagnostics: data.current.diagnostics,
      previous_diagnostics: data.previous.diagnostics,
      findings: rows.map(({id, current, previous, change}) => ({id, current, previous, change})),
    },
    null,
    2,
  )}\n`;
}
/** One finding as recorded: its outcome, what it says, which check said
 * it, and the things it is about, each of which selects that thing. */
export function card(ctx: Pick<Context, "select">, finding: Finding, idx: PF.Index, snapshotName = "current") {
  return recordCard(ctx, finding, PF.findingInfo(idx, finding), idx, snapshotName);
}
/** A finding's card, with what it is about already resolved in `idx`. */
export function recordCard(
  ctx: Pick<Context, "select">,
  finding: Pick<Finding, "outcome" | "message" | "check">,
  info: Info,
  idx: PF.Index,
  snapshotName = "current",
): HTMLLIElement {
  const {el, button, OUTCOMES} = PFUI,
    item = el("li", undefined, `finding ${finding.outcome}`);
  const tag = el("span", OUTCOMES[finding.outcome] || finding.outcome, "finding-outcome");
  tag.prepend(PFUI.mark(finding.outcome));
  item.append(
    tag,
    el("span", finding.message, "finding-message"),
    el("span", `${finding.check}${snapshotName === "previous" ? " · previous build" : ""}`, "finding-check"),
  );
  const where = el("div", undefined, "finding-where");
  for (const ref of info.subjects) {
    const name = `${ref.scope ? `${ref.scope} / ` : ""}${ref.id}`,
      owner = ref.owners[0];
    // A net or a connection is a selection of its own, named as a reader
    // knows it.
    if (ref.resolved && (ref.kind === "nets" || ref.kind === "connections")) {
      const kind = ref.kind;
      const label = kind === "nets" ? PF.netName(idx, ref.id) : PF.connectionName(idx, ref.id);
      const subject = button(
        label,
        () => ctx.select(kind, ref.id, kind === "nets" ? ref.id : idx.connections.get(ref.id)?.net),
        "link",
      );
      subject.dataset.findingSubject = ref.id;
      subject.dataset.findingKind = kind;
      subject.title = ref.id;
      where.appendChild(subject);
    } else if (ref.resolved && owner && idx.instances.has(owner)) {
      const subject = button(name, () => ctx.select("instances", owner), "link");
      subject.dataset.findingSubject = owner;
      where.appendChild(subject);
    } else where.appendChild(el("span", name));
  }
  item.appendChild(where);
  const sources = [...new Set(info.coverage.map(path => PF.sourceOf(idx, path)).filter(Boolean))];
  if (sources.length) item.appendChild(el("span", sources.join(", "), "finding-source"));
  return item;
}
