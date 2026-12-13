/* The bars around the drawing: the toolbar above it, which asks what the
 * scope is drawn as, and the bottom bar below, which says what state the
 * reader is in. Both read the state and set it only through actions.
 */
import {useRef} from "preact/hooks";
import {ThemeButton} from "./theme.tsx";
import * as Workspace from "./workspace/viewer.ts";
import * as Actions from "./actions.ts";
import * as Canvas from "./canvas.ts";
import * as PFComments from "./comments.tsx";
import * as Controls from "./controls.ts";
import {ctx, offered} from "./context.ts";
import * as PF from "./model.ts";
import * as S from "./state.ts";
import * as PFSource from "./source.tsx";
import {Icon, Picture, type PictureName} from "./pictures.tsx";
import {domainLabel} from "./ui.ts";
// The SDK elements the bars are made of are defined before they render.
import "./elements.ts";
import type {ValueChangeEvent} from "./elements.ts";

// --- Toolbar -----------------------------------------------------------------
// Every view is always there, in the same place: one this scope has
// nothing for, a part with no layout, is greyed out and says why.
export const WHY: Partial<Record<S.View, string>> = {
  layout: "Nothing here is laid out: no cabinet, harness or board",
  scene: "The build made no 3D scene of this",
  source: "This build kept no source for this sheet",
};

// The view and the domain are each one choice, made as toggles: one is
// always pressed, the arrow keys move between them, and an agent reads and
// sets them as the reader does.
function ViewChoices() {
  const view = S.view.value;
  return (
    <ui-toggle-group
      id="view-choices"
      class="view-tabs"
      aria-label="View"
      deselectable="false"
      value={view === "source" ? [] : [view]}
      onvaluechange={event => chosen(event, S.isView, Actions.setView)}
    >
      {(Object.entries(S.VIEWS) as [S.View, string][]).map(([name, label]) => {
        if (name === "source") return null;
        const disabled = !offered(name);
        return (
          <ui-toggle key={name} value={name} disabled={disabled}>
            <button
              class="view-tab"
              type="button"
              data-view-choice={name}
              data-label={label}
              title={disabled ? WHY[name] || `${label} is not offered here` : undefined}
            >
              {label}
            </button>
          </ui-toggle>
        );
      })}
    </ui-toggle-group>
  );
}
/** The one value a choice of one was changed to, as an action. */
function chosen<T extends string>(
  event: ValueChangeEvent<string[]>,
  is: (one: unknown) => one is T,
  set: (one: T) => void,
) {
  const [one] = event.detail.value;
  if (is(one)) set(one);
}
const isDomain = (one: unknown): one is S.Domain => (PF.DOMAINS as readonly unknown[]).includes(one);

// The same choice drives the schematic and the inspector beside every view.
function DomainChoices() {
  const has = S.scopeDomains.value,
    shown = S.shownDomain.value;
  return (
    <ui-toggle-group
      id="domain-choices"
      class="switch"
      aria-label="Domain"
      deselectable="false"
      value={[shown]}
      onvaluechange={event => chosen(event, isDomain, Actions.setDomain)}
    >
      {PF.DOMAINS.map(one => {
        const label = domainLabel(one),
          disabled = has.length > 0 && !has.includes(one);
        return (
          <ui-toggle key={one} value={one} disabled={disabled}>
            <button
              class="toolbar-choice"
              type="button"
              data-domain-choice={one}
              data-label={label}
              title={disabled ? `Nothing here is ${label.toLowerCase()}` : `${label} schematic and component details`}
            >
              {label}
            </button>
          </ui-toggle>
        );
      })}
    </ui-toggle-group>
  );
}

// Collapse and expand all keep their places beside zoom; each can be
// pressed while it would change what the sheet draws.
function Frames() {
  const schematic = S.view.value === "schematic";
  const modules = schematic ? Actions.sheetModules() : [];
  return (
    <span id="frames" class={schematic ? "tools" : "tools idle"}>
      <ui-toolbar-button>
        <Icon
          id="collapse-all"
          name="collapse"
          label="Collapse all"
          title="Close every module drawn open on this sheet"
          disabled={!modules.some((one: {path: string}) => ctx.drawnOpen(one.path))}
          onClick={() => Actions.drawAll(false)}
        />
      </ui-toolbar-button>
      <ui-toolbar-button>
        <Icon
          id="expand-all"
          name="expand"
          label="Expand a level"
          title="Open the next level of modules on this sheet in place"
          disabled={!schematic || !Actions.closedLevels().length}
          onClick={() => Actions.drawAll(true)}
        />
      </ui-toolbar-button>
    </span>
  );
}

// In 3D the same three buttons move the camera.
function Zoom() {
  return (
    <span id="zoom" class={S.REPORTS.has(S.view.value) ? "tools idle" : "tools"}>
      <ui-toolbar-button>
        <Icon id="zoom-out" name="zoomOut" label="Zoom out" onClick={() => Canvas.zoomBy(1 / 1.25)} />
      </ui-toolbar-button>
      <ui-toolbar-button>
        <Icon id="zoom-in" name="zoomIn" label="Zoom in" onClick={() => Canvas.zoomBy(1.25)} />
      </ui-toolbar-button>
      <ui-toolbar-button>
        <Icon id="fit" name="fit" label="Fit" title="Fit the sheet to the view" onClick={Canvas.fit} />
      </ui-toolbar-button>
    </span>
  );
}

/** The toolbar's controls. The region they are drawn in is the toolbar
 * itself (index.html), one stop for Tab with the arrow keys along it. */
export function Toolbar() {
  return (
    <>
      <ViewChoices />
      <ui-toolbar-button id="source-tool">
        <Icon
          name="code"
          label="Source"
          data-view-choice="source"
          aria-pressed={S.view.value === "source"}
          title={S.view.value === "source" ? `Back to ${S.VIEWS[S.lastDrawing.value]}` : "View source"}
          disabled={!offered("source") && S.view.value !== "source"}
          onClick={() => PFSource.toggle(ctx)}
        />
      </ui-toolbar-button>
      <DomainChoices />
      <Frames />
      <Zoom />
    </>
  );
}

// --- Bottom bar --------------------------------------------------------------
/** The followed thing by name: a node by its net, a wire by its designator
 * and colour, a signal by its name. */
export function followedLabel() {
  const trace = S.followed.value,
    {merged} = S.indexes.value;
  if (!trace) return "";
  return trace.kind === "connections"
    ? PF.connectionLabel(merged, trace.id)
    : trace.kind === "signals"
      ? merged.signals.get(trace.id)?.name || trace.id
      : ctx.netLabel(trace.id);
}

function Followed() {
  const trace = S.followed.value;
  return (
    <span id="followed" hidden={!trace}>
      <span id="followed-name">
        {trace ? followedLabel() + (trace.snapshot === "previous" ? " (previous build)" : "") : ""}
      </span>
      <button id="trace-open" type="button" onClick={Actions.openTrace}>
        Trace
      </button>
      <button id="stop" type="button" onClick={Controls.stopFollowingThing}>
        Stop
      </button>
    </span>
  );
}

// The findings in this scope, as an editor counts its problems: a mark and
// a number, lit only when there is one to look at. A count opens Validation.
function FindingCounts() {
  const scope = S.scope.value,
    verdict = PF.verdict(PF.findings(S.indexes.value.current, scope));
  return (
    <span id="finding-counts">
      {(
        [
          ["fail", verdict.fail, "failed", "failed"],
          ["insufficient", verdict.insufficient, "insufficient", "with insufficient information"],
        ] as const
      ).map(([outcome, n, word, said]) => (
        <button
          key={outcome}
          id={`count-${outcome}`}
          class={`count ${outcome}`}
          type="button"
          data-count={String(n)}
          aria-label={`${n} ${word}`}
          title={`${n} ${said} in ${scope}: show them in Validation`}
          onClick={() => Actions.setView("validation")}
        >
          <Picture name={outcome} class="outcome-mark" />
          <span>{String(n)}</span>
        </button>
      ))}
    </span>
  );
}

// The comments still open where `pf watch` keeps them; it opens the list.
function CommentsCount() {
  const served = S.served.value;
  if (!served) return <button id="comments-open" class="count" type="button" aria-controls="comments" hidden />;
  const n = served.comments.filter(one => one.state !== "resolved").length,
    said = `${n} ${n === 1 ? "comment" : "comments"}`;
  return (
    <button
      id="comments-open"
      class="count"
      type="button"
      aria-controls="comments"
      aria-label={said}
      title={`${said} open: show them`}
      data-count={String(n)}
      onClick={PFComments.toggle}
    >
      <Picture name="comment" class="status-mark" />
      <span>{String(n)}</span>
    </button>
  );
}

// Whether what is shown is the latest build of the sheets, in words: a page
// opened from a file shows the build it was written with; one served by
// `pf watch` follows the sheets as they are saved.
const UP_TO_DATE = ["Up to date", "Watching the sheets: the drawing updates when they are saved and build"] as const;
function Freshness() {
  const freshness = S.freshness.value;
  const [said, meaning] =
    {
      offline: [
        "Saved build",
        "Opened from a file: this is the build the page was written with, and it does not update",
      ],
      checking: ["Connecting", "Asking the build server for the latest build"],
      ready: UP_TO_DATE,
      unknown: UP_TO_DATE,
      building: ["Building", "The sheets changed and are building; the drawing updates when they are built"],
      failed: [
        "Build failed",
        `The last change did not build; this is the build before it${freshness.error ? `\n${freshness.error}` : ""}`,
      ],
      unavailable: ["Not watching", "The build server is not answering: this is the last build the page read"],
    }[freshness.state] || UP_TO_DATE;
  const icon: PictureName =
    (
      {
        offline: "saved",
        checking: "building",
        building: "building",
        failed: "fail",
        unavailable: "unavailable",
      } as const
    )[freshness.state as "offline"] || "ready";
  return (
    <span id="freshness" role="status" aria-label={said} title={meaning} data-state={freshness.state}>
      <Picture name={icon} class="status-mark" />
      {freshness.state === "ready" || freshness.state === "unknown" ? null : said}
    </span>
  );
}

function AboutPathfinder() {
  const dialog = useRef<HTMLDialogElement>(null);
  return (
    <div class="pf-about">
      <button
        type="button"
        aria-label="About Pathfinder"
        aria-haspopup="dialog"
        title="About Pathfinder"
        onClick={() => dialog.current?.showModal()}
      >
        <svg viewBox="8 8 48 52" width="14" height="14" aria-hidden="true">
          <circle cx="37" cy="26" r="13" fill="none" stroke="currentColor" stroke-width="9" />
          <circle cx="18" cy="50" r="6.5" fill="currentColor" />
        </svg>
        <span>Pathfinder</span>
      </button>
      <dialog ref={dialog} aria-labelledby="pf-about-title" onKeyDown={event => event.stopPropagation()}>
        <form method="dialog">
          <h2 id="pf-about-title">Pathfinder</h2>
          <button type="submit">Close</button>
        </form>
        <p>Code-first engineering for electrical and fluidic systems.</p>
        <p>
          Created by{" "}
          <a href="https://github.com/vlust" target="_blank" rel="noreferrer">
            Viktor Lust
          </a>
        </p>
        <nav aria-label="Pathfinder links">
          <a href="https://vlust.github.io/pathfinder/" target="_blank" rel="noreferrer">
            Project website
          </a>
          <a href="https://github.com/vlust/pathfinder" target="_blank" rel="noreferrer">
            Source on GitHub
          </a>
        </nav>
      </dialog>
    </div>
  );
}

export function BottomBar() {
  return (
    <>
      <Followed />
      <FindingCounts />
      <CommentsCount />
      <Freshness />
      <AboutPathfinder />
      {!Workspace.host() && <ThemeButton />}
    </>
  );
}
