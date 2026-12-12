import {useSignal} from "@preact/signals";
import {render} from "preact";
import {useEffect, useLayoutEffect, useMemo, useRef, useState} from "preact/hooks";
import {startTheme, ThemeButton} from "../theme.tsx";
import {wireColour} from "../model.ts";
import {Icon, Picture} from "../pictures.tsx";
import {Drawing} from "./drawing.tsx";
import type {Bench} from "../bench.ts";
import type {Commit} from "../design.gen.ts";
import {instructions, type Row, rows, type View} from "./work.ts";

interface Run {
  technician: string;
  started: string;
  checked: Record<string, string>;
  finished?: string;
}
const {commit, bench}: {commit: Commit | null; bench: Bench[]} = JSON.parse(
  document.getElementById("work")!.textContent!,
);
const prefix = `pf-work:1:${location.pathname}:`;
const now = () => new Date().toISOString();
const time = (stamp: string) => new Date(stamp).toLocaleString();
const validTime = (stamp: unknown) => typeof stamp === "string" && Number.isFinite(Date.parse(stamp));
const title = (one: Bench) => one.name || one.assembly.split("/").at(-1);
const tasks = (list: Row[]) => list.filter(row => row.id);
const done = (list: Row[], run?: Run) => list.filter(row => row.id && run?.checked[row.id]).length;
const count = (list: Row[], run?: Run) => `${done(list, run)} / ${tasks(list).length}`;
const storageWarning = "This browser cannot save progress. Download a report before leaving.";

// Storage can be disabled for files. A corrupt or older record must never
// turn into a signed report for a new build.
function resume(key: string, steps: Row[]): {run?: Run; warning?: string} {
  let saved: string | null;
  try {
    saved = localStorage.getItem(key);
  } catch {
    return {warning: storageWarning};
  }
  if (!saved) return {};
  try {
    const run: Run = JSON.parse(saved);
    const ids = new Set(steps.map(row => row.id));
    if (
      typeof run.technician === "string" &&
      run.technician.trim() &&
      validTime(run.started) &&
      run.checked &&
      typeof run.checked === "object" &&
      !Array.isArray(run.checked) &&
      Object.entries(run.checked).every(([id, at]) => ids.has(id) && validTime(at)) &&
      (run.finished === undefined || (validTime(run.finished) && steps.length && done(steps, run) === steps.length))
    )
      return {run};
  } catch {
    /* Leave the unreadable record alone until the technician starts. */
  }
  return {warning: "Saved progress could not be read. Starting will replace it."};
}

function download(one: Bench) {
  // Save just the rendered report. No controls, live state or executable
  // scripts are needed to open it again or send it to the printer.
  const report = document.getElementById("record")!;
  const html = `<!doctype html><html lang="en" data-theme="light"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Manufacturing report</title>${document.querySelector("style")!.outerHTML}</head><body class="static"><main>${report.outerHTML}</main></body></html>`;
  const link = document.createElement("a");
  link.href = URL.createObjectURL(new Blob([html], {type: "text/html;charset=utf-8"}));
  link.download = `${one.assembly.replaceAll("/", "-")}-report.html`;
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 1000);
}

interface TableProps {
  view: View;
  run?: Run;
  toggle?: (id: string) => void;
  report?: boolean;
  pending?: boolean;
  active?: Row;
  focus?: (row: Row) => void;
}
function Tables({view, run, toggle, report, pending, active, focus}: TableProps) {
  return (
    <>
      {view.groups.map((group, n) => {
        const columns = group.columns ?? view.columns;
        const visible = group.rows.filter(row => !(pending && row.id && run?.checked[row.id]));
        if (!visible.length && pending) return null;
        return (
          <section key={group.title} id={report ? undefined : `group-${n}`}>
            {(report || view.groups.length > 1) && (
              <h3>
                {group.title} {report && <small>{group.detail}</small>}
                <span>{count(group.rows, run)}</span>
              </h3>
            )}
            <table aria-label={group.title} data-view={view.title}>
              {report && (
                <thead>
                  <tr>
                    <th class="check">Status</th>
                    {columns.map(col => (
                      <th key={col}>{col}</th>
                    ))}
                  </tr>
                </thead>
              )}
              <tbody>
                {visible.map((row, i) => {
                  const id = row.id;
                  const checked = id && run?.checked[id];
                  return (
                    <tr
                      key={id ?? i}
                      class={checked ? "checked" : ""}
                      aria-current={row === active ? "step" : undefined}
                      onClick={
                        focus
                          ? e => {
                              if (!(e.target instanceof HTMLInputElement)) focus(row);
                            }
                          : undefined
                      }
                    >
                      <td class="check">
                        {!id ? (
                          <strong class="warning">Hold</strong>
                        ) : report ? (
                          checked ? (
                            <>
                              Done<small>{time(checked)}</small>
                            </>
                          ) : (
                            "Open"
                          )
                        ) : (
                          <input
                            type="checkbox"
                            aria-label={`${group.title} · ${columns[0]} ${row.cells[0].split("\n")[0]}`}
                            checked={!!checked}
                            disabled={!toggle}
                            onChange={() => toggle?.(id)}
                          />
                        )}
                      </td>
                      {!report ? (
                        <>
                          <td>
                            <button type="button" class="step-name">
                              {row.cells[0].split("\n")[0]}
                            </button>
                          </td>
                          <td class="hint">
                            {row.colour && <Swatch colour={row.colour} />}
                            {row.hint}
                            {row.issue && (
                              <span class="warning" role="img" aria-label={row.issue} title={row.issue}>
                                {" "}
                                !
                              </span>
                            )}
                          </td>
                        </>
                      ) : (
                        row.cells.map((cell, j) => (
                          <td
                            key={columns[j]}
                            data-label={columns[j]}
                            colSpan={row.cells.length === 1 ? columns.length : 1}
                          >
                            {j === 0 && row.colour && <Swatch colour={row.colour} />}
                            {cell}
                            {j === row.cells.length - 1 && row.issue && <strong class="warning">{row.issue}</strong>}
                          </td>
                        ))
                      )}
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </section>
        );
      })}
    </>
  );
}

function Swatch({colour}: {colour: string}) {
  const {colours} = wireColour(colour);
  if (!colours.length) return null;
  return (
    <span class="swatch">
      {colours.map((c, i) => (
        <i key={i} style={{background: c}} />
      ))}
    </span>
  );
}
function Job({one, choose}: {one: Bench; choose: (one: Bench) => void}) {
  const picker = useRef<HTMLDialogElement>(null);
  const views = useMemo(() => instructions(one), [one]);
  const all = views.flatMap(rows);
  const steps = tasks(all);
  const issues = all.filter(row => row.issue);
  const key = prefix + one.revision;
  const [initial] = useState(() => resume(key, steps));
  const current = useSignal(initial.run);
  const run = current.value;
  const [warning, setWarning] = useState(initial.warning);
  const [name, setName] = useState("");
  const [pending, setPending] = useState(false);
  const open = (row: Row) => !!row?.id && !run?.checked[row.id];
  const first = views.findIndex(v => rows(v).some(open));
  const [page, setPage] = useState(run ? (first < 0 ? views.length : first) : 0);
  const [selected, focus] = useState<Row>();
  const [printing, setPrinting] = useState(false);
  useEffect(() => {
    const before = () => setPrinting(true);
    const after = () => setPrinting(false);
    window.addEventListener("beforeprint", before);
    window.addEventListener("afterprint", after);
    return () => {
      window.removeEventListener("beforeprint", before);
      window.removeEventListener("afterprint", after);
    };
  }, []);
  const view = views[page];
  const remaining = steps.length - done(steps, run);
  const finished = !!run?.finished;
  const status = finished
    ? issues.length
      ? "Needs review"
      : "Completed"
    : !run
      ? "Not started"
      : remaining
        ? "Unfinished"
        : "Ready to review";
  const list = view ? rows(view) : [];
  const active = selected && list.includes(selected) ? selected : (list.find(open) ?? list[0]);
  const group = view?.groups.find(g => g.rows.includes(active));
  const go = (index: number, row?: Row) => {
    setPending(false);
    setPage(index);
    focus(row);
    document.querySelector("main")!.scrollTop = 0;
  };
  function pick(matches: (r: Row) => boolean) {
    const order = [view, ...views.filter(v => v !== view)];
    for (const v of order) {
      const candidates = rows(v).filter(matches);
      if (!candidates.length) continue;
      const row = candidates.find(open) ?? candidates[0];
      if (v !== view) go(views.indexOf(v), row);
      else {
        if (!open(row)) setPending(false);
        focus(row);
      }
      break;
    }
  }
  useLayoutEffect(() => {
    const row = document.querySelector<HTMLElement>('tr[aria-current="step"]');
    const panel = document.querySelector<HTMLElement>(".checklist");
    if (!row || !panel) return;
    const rect = row.getBoundingClientRect(),
      box = panel.getBoundingClientRect();
    const header = row.closest("section")?.querySelector("h3")?.offsetHeight ?? 0;
    // Leave the list still while the selected row is in sight. Crossing
    // the lower edge normally scrolls one row, not a whole screen.
    if (rect.top < box.top + header) panel.scrollTop += rect.top - box.top - header;
    else if (rect.bottom > box.bottom) panel.scrollTop += rect.bottom - box.bottom;
  }, [active, pending]);
  function save(next?: Run) {
    current.value = next;
    try {
      if (next) localStorage.setItem(key, JSON.stringify(next));
      else localStorage.removeItem(key);
      setWarning(undefined);
    } catch {
      setWarning(storageWarning);
    }
  }
  function toggle(id: string) {
    // Read the latest checkmarks even if several arrive in one render.
    const run = current.value;
    if (!run || run.finished) return;
    const checked = {...run.checked};
    const at = list.findIndex(row => row.id === id);
    if (checked[id]) {
      delete checked[id];
      focus(list[at]);
    } else {
      checked[id] = now();
      // Continue from the check itself, wrapping around to anything skipped.
      const unfinished = (row: Row) => !!row.id && !checked[row.id];
      const next = [...list.slice(at + 1), ...list.slice(0, at)].find(unfinished);
      if (next) {
        focus(next);
        if (document.activeElement?.matches("tbody input"))
          requestAnimationFrame(() => {
            document.querySelector<HTMLInputElement>('tr[aria-current="step"] input')?.focus({preventScroll: true});
          });
      } else {
        const index = views.findIndex(v => rows(v).some(unfinished));
        go(index < 0 ? views.length : index);
      }
    }
    save({...run, checked});
  }
  const enabled = !!run && !finished;
  const visible = pending ? list.filter(r => !r.id || open(r)) : list;
  const move = (by: number) => focus(visible[(visible.indexOf(active) + visible.length + by) % visible.length]);
  const progress = <span class="progress">{count(steps, run)} steps</span>;
  const navigation = (
    <>
      <nav class="view-tabs" aria-label="Work views">
        {[...views.map(v => v.title), "Report"].map((item, i) => (
          <button
            type="button"
            class="view-tab"
            key={item}
            aria-current={page === i ? "page" : undefined}
            aria-pressed={page === i}
            onClick={() => go(i)}
          >
            {item}
          </button>
        ))}
      </nav>
      {view && issues.length > 0 && (
        <button type="button" class="warning" onClick={() => go(views.length)}>
          {issues.length} for review
        </button>
      )}
    </>
  );
  const firstCell = active?.cells[0].split("\n") ?? [];
  const heading = active?.cavity
    ? `${group?.title} / Cavity ${active.cavity}`
    : view?.title === "Wiring"
      ? `Wire ${firstCell[0]}`
      : firstCell[0];
  const start = (
    <form
      onSubmit={e => {
        e.preventDefault();
        if (name.trim() && steps.length) save({technician: name.trim(), started: now(), checked: {}});
      }}
    >
      <input
        type="text"
        aria-label="Technician"
        placeholder="Technician name"
        required
        value={name}
        onInput={e => setName(e.currentTarget.value)}
      />
      <button type="submit" disabled={!name.trim() || !steps.length}>
        Start work
      </button>
    </form>
  );
  return (
    <>
      {warning && (
        <p role="alert" class="warning">
          {warning}
        </p>
      )}
      <div class={view ? "interactive job" : "interactive review"}>
        <div class="identity-name">
          <h1>
            {bench.length === 1 ? (
              title(one)
            ) : (
              <button type="button" aria-label="Switch assembly" onClick={() => picker.current?.showModal()}>
                {title(one)}
                <Picture name="expand" />
              </button>
            )}
          </h1>
          {bench.length > 1 && (
            <dialog ref={picker} aria-label="Assemblies">
              <div class="identity-name">
                Assemblies
                <Icon label="Close" name="clear" onClick={() => picker.current?.close()} />
              </div>
              {bench.map(item => (
                <button
                  type="button"
                  key={item.assembly}
                  aria-current={item === one ? "true" : undefined}
                  onClick={() => {
                    picker.current?.close();
                    choose(item);
                  }}
                >
                  {item.assembly}
                </button>
              ))}
            </dialog>
          )}
          {view && (
            <span class="meter" aria-live="polite">
              {count(steps, run)}
            </span>
          )}
          {view && enabled && (pending || list.some(open)) && (
            <button
              type="button"
              class="side-choice"
              aria-label="Unfinished only"
              title="Unfinished only"
              aria-pressed={pending}
              onClick={() => {
                setPending(!pending);
                if (!pending && !open(active)) focus(list.find(open));
              }}
            >
              Open only
            </button>
          )}
          <ThemeButton />
        </div>
        {view && group ? (
          <Drawing one={one} group={group} active={active} pick={pick} checked={run?.checked ?? {}}>
            {navigation}
          </Drawing>
        ) : (
          <header class="toolbar">{navigation}</header>
        )}
        {view ? (
          <>
            <div class="task">
              {group && (
                <>
                  <div class="stepbar">
                    <div class="step-title" key={heading}>
                      <b>{heading}</b>
                      {group.detail && (
                        <small>
                          {active.cavity && "Connector "}
                          {group.detail}
                        </small>
                      )}
                      {!active.cavity && !group.detail && view.groups.length > 1 && <small>{group.title}</small>}
                    </div>
                    <div class="step-actions">
                      <Icon name="back" label="Back" disabled={visible.length < 2} onClick={() => move(-1)} />
                      <Icon
                        name="back"
                        class="next"
                        label="Next"
                        disabled={visible.length < 2}
                        onClick={() => move(1)}
                      />
                      {run ? (
                        finished ? (
                          <span>{status}</span>
                        ) : (
                          <button
                            class="primary"
                            type="button"
                            disabled={!active.id}
                            onClick={() => active.id && toggle(active.id)}
                          >
                            {!active.id ? "Hold" : run.checked[active.id] ? "Undo check" : "Check & next"}
                          </button>
                        )
                      ) : (
                        start
                      )}
                    </div>
                  </div>
                  <div class="instructions" key={active.id ?? heading} aria-live="polite">
                    {active.issue && <strong class="warning">{active.issue}</strong>}
                    {active.fields ? (
                      <div class="attributes" data-view={view.title}>
                        {active.fields.map((column, i) => (
                          <dl key={i} class={view.title === "Wiring" ? (i === 0 ? "wire-spec" : "landing") : undefined}>
                            {column.map(
                              ([name, value], j) =>
                                value && (
                                  <div key={j} class={name === "From" || name === "To" ? "endpoint" : undefined}>
                                    <dt>{name}</dt>
                                    <dd>
                                      {name === "Colour" && active.colour && <Swatch colour={active.colour} />}
                                      {value}
                                    </dd>
                                  </div>
                                ),
                            )}
                          </dl>
                        ))}
                      </div>
                    ) : (
                      <div class="details">
                        {active.cells.map((value, i) => {
                          const cell = i ? value : firstCell.slice(1).join("\n");
                          return (
                            cell && (
                              <div key={i}>
                                <small>{(group.columns ?? view.columns)[i]}</small>
                                {cell}
                              </div>
                            )
                          );
                        })}
                      </div>
                    )}
                  </div>
                </>
              )}
            </div>
            <div class="checklist" key={page}>
              {!visible.length && <p>No unfinished steps in this view.</p>}
              <Tables
                view={view}
                active={active}
                run={run}
                toggle={enabled ? toggle : undefined}
                focus={focus}
                pending={pending}
              />
            </div>
          </>
        ) : (
          <div class="actions">
            {run ? (
              <button
                type="button"
                onClick={() => {
                  if (!confirm("Clear this run and its checkmarks? Download the report first if you need a copy."))
                    return;
                  save();
                  setName("");
                  go(0);
                }}
              >
                New run
              </button>
            ) : (
              start
            )}
            {first >= 0 && (
              <button
                type="button"
                onClick={() => {
                  go(first);
                  setPending(true);
                }}
              >
                Review {remaining} open
              </button>
            )}
            {run && !finished && (
              <button
                type="button"
                disabled={remaining > 0 || !steps.length}
                onClick={() => save({...run, finished: now()})}
              >
                {issues.length ? "Close for review" : "Finish work"}
              </button>
            )}
            <button type="button" class="link" onClick={() => window.print()}>
              Print report
            </button>
            <button type="button" class="link" onClick={() => download(one)}>
              Download report
            </button>
          </div>
        )}
      </div>
      {(!view || printing) && (
        <article id="record">
          <p class="eyebrow">Manufacturing report · {one.kind}</p>
          <h1>
            {title(one)} · {status}
          </h1>
          <p>
            {one.assembly} · {one.sheet} · Revision {one.revision}
          </p>
          {commit && (
            <p>
              Commit {commit.id}
              {commit.modified && " · Uncommitted changes"}
            </p>
          )}
          <p>
            Technician {run?.technician || "—"} · Started {run ? time(run.started) : "—"} · Finished{" "}
            {run?.finished ? time(run.finished) : "—"}
          </p>
          <p>
            {progress} · {remaining} open · {issues.length} for review
          </p>
          {issues.length > 0 && (
            <ul>
              {views.flatMap(v =>
                v.groups.flatMap(g =>
                  g.rows
                    .filter(r => r.issue)
                    .map((r, i) => (
                      <li key={v.title + g.title + i}>
                        {v.title} · {g.title} · {r.cells[0].split("\n")[0]} — {r.issue}
                      </li>
                    )),
                ),
              )}
            </ul>
          )}
          {views.map(v => (
            <div key={v.title}>
              <h2>{v.title}</h2>
              {v.note && <p>{v.note}</p>}
              <Tables view={v} run={run} report />
            </div>
          ))}
        </article>
      )}
    </>
  );
}

function App() {
  const [one, setOne] = useState(() => {
    try {
      return bench.find(item => item.revision === localStorage.getItem(`${prefix}selected`)) || bench[0];
    } catch {
      return bench[0];
    }
  });
  if (!one) return <p>No harnesses or cabinets in this build.</p>;
  return (
    <Job
      key={one.revision}
      one={one}
      choose={item => {
        setOne(item);
        try {
          localStorage.setItem(`${prefix}selected`, item.revision);
        } catch {
          /* Job reports storage failures. */
        }
      }}
    />
  );
}
startTheme();
render(<App />, document.querySelector("main")!);
