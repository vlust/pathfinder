/* Scoped presentation of authoritative engineering results, never a check engine. */
// @ts-nocheck
import * as PF from "./model.ts";
import * as PFUI from "./ui.ts";
const model = typeof PF !== "undefined" ? PF : require("./model.js");
const rank = {fail: 0, insufficient: 1, pass: 2, "not-applicable": 3};
const unresolved = finding => finding && ["fail", "insufficient"].includes(finding.outcome);
function snapshot(idx, scope) {
  const findings = model.findings(idx, scope);
  const diagnostics = idx
    ? idx.diagnostics.filter(
        one => scope === idx.design.root || model.subject(idx, one.at).owners.some(owner => model.within(owner, scope)),
      )
    : [];
  return {findings, verdict: model.verdict(findings), diagnostics};
}
function report(current, previous, scope) {
  const now = snapshot(current, scope),
    before = snapshot(previous, scope),
    rows = new Map();
  for (const [name, data, idx] of [
    ["previous", before, previous],
    ["current", now, current],
  ])
    for (const finding of data.findings) {
      if (!rows.has(finding.id)) rows.set(finding.id, {id: finding.id, current: null, previous: null});
      rows.get(finding.id)[name] = {...finding, ...model.findingInfo(idx, finding)};
    }
  for (const row of rows.values()) {
    row.change = !previous
      ? ""
      : !row.previous
        ? "new"
        : !row.current
          ? "removed"
          : unresolved(row.previous) && !unresolved(row.current)
            ? "resolved"
            : model.stable(row.current) !== model.stable(row.previous)
              ? "changed"
              : "unchanged";
    row.finding = row.current || row.previous;
  }
  return {scope, current: now, previous: before, comparison: !!previous, rows: [...rows.values()]};
}
function visible(row, domains, outcome = "all") {
  const finding = row.finding,
    active = model.domainSet(domains);
  return (
    (!finding.domains.length || finding.domains.some(d => active.has(d))) &&
    (outcome === "all" || finding.outcome === outcome)
  );
}
function ordered(data, domains = model.DOMAINS, state = {}) {
  const key = row =>
    state.sort === "check" ? row.finding.check : state.sort === "change" ? row.change : rank[row.finding.outcome];
  return data.rows
    .filter(row => visible(row, domains, state.outcome))
    .sort((a, b) => {
      const x = key(a),
        y = key(b),
        order = typeof x === "number" ? x - y : x.localeCompare(y);
      return (state.descending ? -order : order) || a.id.localeCompare(b.id);
    });
}
const changeLabel = change =>
  change === "removed" ? "No longer recorded" : change ? change[0].toUpperCase() + change.slice(1) : "";
function exported(data, rows, freshness) {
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
// One finding as recorded: its outcome, what it says, which check said it,
// and the things it is about, each of which selects that thing.
function card(ctx, finding, idx, snapshotName = "current") {
  const {el, button, OUTCOMES} = PFUI,
    item = el("li", undefined, `finding ${finding.outcome}`);
  const tag = el("span", OUTCOMES[finding.outcome] || finding.outcome, "finding-outcome");
  tag.prepend(PFUI.mark(finding.outcome));
  item.append(
    tag,
    el("span", finding.message, "finding-message"),
    el("span", `${finding.check}${snapshotName === "previous" ? " · previous build" : ""}`, "finding-check"),
  );
  const info = model.findingInfo(idx, finding),
    where = el("div", undefined, "finding-where");
  for (const ref of info.subjects) {
    const name = `${ref.scope ? `${ref.scope} / ` : ""}${ref.id}`,
      owner = ref.owners[0];
    // A net or a connection is a selection of its own, named as a reader
    // knows it.
    if (ref.resolved && ["nets", "connections"].includes(ref.kind)) {
      const label = ref.kind === "nets" ? model.netName(idx, ref.id) : model.connectionName(idx, ref.id);
      const subject = button(
        label,
        () => ctx.select(ref.kind, ref.id, ref.kind === "nets" ? ref.id : idx.connections.get(ref.id)?.net),
        "link",
      );
      subject.dataset.findingSubject = ref.id;
      subject.dataset.findingKind = ref.kind;
      subject.title = ref.id;
      where.appendChild(subject);
    } else if (ref.resolved && owner && idx.instances.has(owner)) {
      const subject = button(name, () => ctx.select("instances", owner), "link");
      subject.dataset.findingSubject = owner;
      where.appendChild(subject);
    } else where.appendChild(el("span", name));
  }
  item.appendChild(where);
  const sources = [...new Set(info.coverage.map(path => model.sourceOf(idx, path)).filter(Boolean))];
  if (sources.length) item.appendChild(el("span", sources.join(", "), "finding-source"));
  return item;
}
function expansion(ctx, row) {
  const {el} = PFUI,
    panel = el("section", undefined, "validation-expansion");
  panel.setAttribute("aria-label", `Details for ${row.finding.check}`);
  const list = el("ul", undefined, "record-list finding-list");
  if (row.current) list.appendChild(card(ctx, row.current, ctx.current));
  if (row.previous) list.appendChild(card(ctx, row.previous, row.previousIndex || ctx.old, "previous"));
  panel.appendChild(list);
  return panel;
}
// The findings of this scope in one table. The outcome filter narrows it;
// a sortable column sorts on a click and reverses on the next.
function render(ctx, ticket) {
  const {$, el, button, OUTCOMES} = PFUI,
    host = $("report"),
    state = ctx.reportState();
  const focused = host.contains(document.activeElement) ? document.activeElement.dataset.reportFocus : null;
  const data = report(ctx.current, ctx.old, ctx.scope),
    rows = ordered(data, model.DOMAINS, state);
  host.replaceChildren();
  host.setAttribute("aria-label", `Validation of ${ctx.scope}`);
  const controls = el("div", undefined, "report-controls");
  const outcome = el("select");
  outcome.dataset.reportFocus = "outcome";
  outcome.setAttribute("aria-label", "Outcome");
  for (const [value, text] of [["all", "All outcomes"], ...Object.entries(OUTCOMES)]) {
    const option = el("option", text);
    option.value = value;
    outcome.appendChild(option);
  }
  outcome.value = state.outcome;
  outcome.addEventListener("change", () => ctx.updateReport({outcome: outcome.value}));
  const download = button(
    "Export JSON",
    () => {
      const url = URL.createObjectURL(new Blob([exported(data, rows, ctx.freshness)], {type: "application/json"}));
      const link = el("a");
      link.href = url;
      link.download = `${ctx.scope.replaceAll("/", "-")}-validation.json`;
      link.click();
      setTimeout(() => URL.revokeObjectURL(url), 1000);
    },
    "report-action",
  );
  download.dataset.reportFocus = "export";
  controls.append(outcome, download);
  host.appendChild(controls);
  const diagnostics = [
    ...data.current.diagnostics,
    ...data.previous.diagnostics.map(one => ({...one, previous: true})),
  ];
  if (diagnostics.length) {
    const list = el("ul", undefined, "record-list diagnostics");
    for (const diagnostic of diagnostics)
      list.appendChild(
        el(
          "li",
          `${diagnostic.level}: ${diagnostic.at} — ${diagnostic.message}${diagnostic.previous ? " (previous build)" : ""}`,
        ),
      );
    host.appendChild(list);
  }
  const table = el("table", undefined, "bom-table validation-table"),
    head = el("thead"),
    header = el("tr");
  const sortable = (key, name) => {
    const sort = button(
      name + (state.sort === key ? (state.descending ? " ↓" : " ↑") : ""),
      () => ctx.updateReport(state.sort === key ? {descending: !state.descending} : {sort: key, descending: false}),
      "column-sort",
    );
    sort.dataset.reportFocus = `sort-${key}`;
    sort.dataset.sort = key;
    return sort;
  };
  for (const [key, name] of [
    ["check", "Rule"],
    ["outcome", "Outcome"],
    [null, "Affected objects"],
    ...(data.comparison
      ? [
          [null, "Previous outcome"],
          ["change", "Change"],
        ]
      : []),
  ]) {
    const th = el("th");
    th.scope = "col";
    th.appendChild(key ? sortable(key, name) : document.createTextNode(name));
    header.appendChild(th);
  }
  head.appendChild(header);
  table.appendChild(head);
  const body = el("tbody");
  for (const row of rows) {
    const tr = el("tr");
    tr.dataset.findingRow = row.id;
    tr.dataset.outcome = row.finding.outcome;
    const selected = state.expanded === row.id;
    if (selected) tr.classList.add("selected");
    const rule = el("td"),
      choose = button(row.finding.check, () => ctx.selectFinding(row), "link");
    choose.dataset.reportFocus = row.id;
    choose.setAttribute("aria-expanded", String(selected));
    rule.appendChild(choose);
    const details = el("td");
    details.append(
      el("div", row.finding.coverage.join(", ") || "Unresolved subject"),
      el("p", row.finding.message, "finding-message"),
    );
    const outcome = el("td"),
      said = el(
        "span",
        row.current ? OUTCOMES[row.current.outcome] : "Not recorded",
        row.current ? `validation-outcome ${row.current.outcome}` : "validation-outcome unrecorded",
      );
    if (row.current) said.prepend(PFUI.mark(row.current.outcome));
    outcome.appendChild(said);
    tr.append(rule, outcome, details);
    if (data.comparison)
      tr.append(
        el("td", row.previous ? OUTCOMES[row.previous.outcome] : "Not recorded"),
        el("td", changeLabel(row.change)),
      );
    body.appendChild(tr);
    if (selected) {
      const detailRow = el("tr", undefined, "validation-detail-row"),
        detail = el("td");
      detail.colSpan = data.comparison ? 5 : 3;
      detail.appendChild(expansion(ctx, row));
      detailRow.appendChild(detail);
      body.appendChild(detailRow);
    }
  }
  table.appendChild(body);
  host.appendChild(table);
  host.scrollTo(state.left, state.top);
  if (focused) host.querySelector(`[data-report-focus="${CSS.escape(focused)}"]`)?.focus({preventScroll: true});
  ctx.finish(ticket, {provider: "validation", availability: "ready", rows: String(rows.length)});
}

export {snapshot, report, ordered, visible, exported, card, render};
