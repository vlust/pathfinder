/* The trace, the only place what is followed is listed: a drawing of only
 * what is on it, or a table, every port on the followed node as a port
 * table, a port's name selecting its part. The drawing is shown first;
 * which one is shown after that is the reader's, and kept as the theme is.
 */
import {effect} from "@preact/signals";
import {render} from "preact";
import * as Actions from "./actions.ts";
import {followedLabel} from "./bars.tsx";
import {ctx} from "./context.ts";
import type {Instance} from "./design.gen.ts";
import * as PFInspector from "./inspector.ts";
import * as PF from "./model.ts";
import {Icon} from "./pictures.tsx";
import * as PFSchematic from "./schematic.ts";
import * as S from "./state.ts";
import {$, framed} from "./ui.ts";

let framing: ReturnType<typeof framed>;
let traceTicket = 0;
function traceModule() {
  const selected = S.selected.value;
  if (selected.kind !== "instances") return null;
  const record = S.indexes.value.merged.instances.get(selected.id);
  if (!record) return null;
  const openable = (one: Instance) => one.kind === "module" && !PF.fromLibrary(one);
  return openable(record) ? record.path : record.parent || null;
}
function openFromTrace() {
  const target = traceModule(),
    selected = S.selected.value;
  if (!target || target === S.scope.value || selected.kind !== "instances") return;
  Actions.enter(target);
  // A part stays selected in its module; a module opened is the sheet.
  if (selected.id !== target) ctx.select("instances", selected.id);
}
// The trace's head: what it is of, drawing or table, and what can be done
// with what is selected on it.
function TraceHead() {
  const shows = S.traceShows.value;
  // What is selected on the trace opens in the main view: a module as
  // itself, anything else as the module it stands in.
  const target = traceModule(),
    label = target
      ? `Open ${target} in the drawing`
      : "Select a part or a module on the trace to open it in the drawing";
  return (
    <>
      <span id="trace-name">{S.followed.value && S.traceOpen.value ? followedLabel() : ""}</span>
      <span id="trace-shows" role="tablist" aria-label="Show the trace as">
        {(["drawing", "table"] as const).map(one => (
          <button
            key={one}
            class="picture-tab"
            type="button"
            role="tab"
            data-shows={one}
            aria-selected={shows === one ? "true" : "false"}
            onClick={() => Actions.showTraceAs(one)}
          >
            {one === "drawing" ? "Drawing" : "Table"}
          </button>
        ))}
      </span>
      <Icon
        id="trace-fit"
        name="fit"
        label="Fit"
        title="Fit the trace to the view"
        hidden={shows !== "drawing"}
        onClick={() => framing.fit()}
      />
      <Icon
        id="trace-enter"
        name="enter"
        label={label}
        disabled={!target || target === S.scope.value}
        onClick={openFromTrace}
      />
      <button id="trace-close" type="button" onClick={Actions.closeTrace}>
        Close
      </button>
    </>
  );
}

function renderTrace() {
  const dialog = $("trace") as HTMLDialogElement,
    trace = S.followed.value,
    shows = S.traceShows.value;
  if (!trace || !S.traceOpen.value) {
    dialog.close();
    return;
  }
  if (!dialog.open) dialog.show();
  dialog.dataset.shows = shows;
  $("trace-table").hidden = shows !== "table";
  $("trace-drawing").hidden = shows !== "drawing";
  if (shows === "table") $("trace-table").replaceChildren(PFInspector.traceTable(ctx, [...trace.ports]));
  else drawTrace(trace);
}
// The trace as a drawing: only the hardware on it, each part with only
// its pins on the trace, inside a frame for every module it stands in, so
// a node is seen crossing the assemblies it passes through. It is laid
// out and drawn as a sheet is, and clicked as one: a part is selected, a
// port follows its node, a wire is followed alone. Nothing in it stands
// back, since everything in it is on the trace. The same trace redrawn
// keeps its framing; another opens whole.
async function drawTrace(trace: S.Trace) {
  const ticket = ++traceTicket,
    {merged: idx, current, old, changes} = S.indexes.value,
    canvas = $("trace-canvas");
  const projection = PF.projectTrace(idx, {ports: trace.ports, connections: trace.connections});
  const key = `${trace.kind}|${trace.id}|${trace.snapshot}`;
  const quiet = {
    nets: new Set(),
    ports: new Set(),
    connections: new Set(),
    instances: new Set(),
    followed: null,
    kind: "nets",
    snapshot: "current",
  };
  await PFSchematic.render(
    {
      merged: idx,
      current,
      old,
      changes,
      scope: projection.scope,
      domain: projection.domain,
      domains: new Set([projection.domain]),
      selected: S.selected.value,
      highlight: quiet,
      mark: ctx.mark,
      stateOf: ctx.stateOf,
      edgeState: ctx.edgeState,
      canvas,
      netLabel: (id: string) => PF.netName(idx, id, projection.scope),
      projection: () => projection,
      pick: ctx.pick,
      select: ctx.select,
      stale: (one: number) => one !== traceTicket,
      setLayout(size: {width: number; height: number}) {
        framing.show(key, [0, 0, size.width, size.height]);
      },
      finish() {
        canvas.setAttribute("aria-label", `Trace of ${followedLabel()}`);
        canvas.dataset.render = String(ticket);
      },
    },
    ticket,
  );
}

export function start() {
  // The trace keeps the reader's choice of drawing or table.
  try {
    if (localStorage.getItem("pf-trace") === "table") S.traceShows.value = "table";
  } catch (_) {
    /* Storage is optional. */
  }
  effect(() => {
    const shows = S.traceShows.value;
    try {
      localStorage.setItem("pf-trace", shows);
    } catch (_) {
      /* Storage is optional. */
    }
  });
  framing = framed($("trace-drawing"));
  render(<TraceHead />, $("trace").querySelector<HTMLElement>(".trace-head")!);
  // The trace is drawn from the same state as the sheet, so whatever
  // redraws one redraws the other while it is open.
  effect(() => {
    void [S.indexes.value, S.selected.value, S.scope.value, S.opened.value, S.shownDomain.value];
    renderTrace();
  });
  $("trace").addEventListener("close", Actions.closeTrace);
}
