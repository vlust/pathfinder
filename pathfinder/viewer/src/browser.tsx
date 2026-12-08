/* The browser: the design's modules as an outline, dropped from the
 * breadcrumb. It holds modules and nothing else, a part is found in the
 * drawing or by the search at its head, and choosing a module opens its
 * sheet. A module that is an assembly says its kind at the row's end.
 */
import {effect} from "@preact/signals";
import {render} from "preact";
import {useLayoutEffect} from "preact/hooks";
import * as Actions from "./actions.ts";
import {ctx} from "./context.ts";
import type {Instance} from "./design.gen.ts";
import * as PF from "./model.ts";
import * as PFSchematic from "./schematic.ts";
import * as S from "./state.ts";
import {$, localName, STATES} from "./ui.ts";

function Badge({kind, id}: {kind: string; id: string}) {
  const state = ctx.mark(kind, id);
  return <span class={`diff-mark ${state}`}>{state ? `${STATES[state]} ${state}` : ""}</span>;
}

// A module's sheet, shown beside the tree while its row is pointed at, as
// the drawing would draw it opened: what is inside is seen before going
// in. It is drawn after a short rest, so sweeping past rows draws nothing.
const PREVIEW_MS = 350;
let previewTimer: ReturnType<typeof setTimeout> | undefined,
  previewTicket = 0;
function showPreview(path: string, row: HTMLElement) {
  clearTimeout(previewTimer);
  previewTimer = setTimeout(() => drawPreview(path, row), PREVIEW_MS);
}
function hidePreview() {
  clearTimeout(previewTimer);
  previewTicket++;
  $("tree-preview").hidden = true;
}
async function drawPreview(path: string, row: HTMLElement) {
  const ticket = ++previewTicket,
    {merged: idx, current, old} = S.indexes.value,
    card = $("tree-preview"),
    canvas = $("tree-preview-canvas");
  const has = PF.instanceDomains(idx, path);
  if (!has.length || !row.isConnected) return;
  const shown = has.includes(S.shownDomain.value) ? S.shownDomain.value : has[0];
  card.querySelector(".tree-preview-head")!.textContent = localName(path);
  canvas.replaceChildren();
  canvas.removeAttribute("viewBox");
  const at = row.getBoundingClientRect(),
    tree = $("browser").getBoundingClientRect();
  Object.assign(card.style, {
    left: `${tree.right + 8}px`,
    top: `${Math.max(8, Math.min(at.top - 8, innerHeight - 316))}px`,
  });
  card.hidden = false;
  const quiet = {
    nets: new Set<string>(),
    ports: new Set<string>(),
    connections: new Set<string>(),
    instances: new Set<string>(),
    followed: null,
    kind: "nets",
    snapshot: "current",
  };
  await PFSchematic.render(
    {
      merged: idx,
      current,
      old,
      scope: path,
      domain: shown,
      domains: new Set([shown]),
      selected: S.NOTHING,
      highlight: quiet,
      mark: ctx.mark,
      stateOf: ctx.stateOf,
      edgeState: ctx.edgeState,
      netLabel: (id: string) => PF.netName(idx, id, path),
      canvas,
      projection: () => PF.projectSchematic(idx, path, shown, S.opened.value),
      pick() {},
      select() {},
      toggleFrame() {},
      finish() {},
      // Drawn small, a line keeps at least a pixel on screen.
      setLayout(size: {width: number; height: number}) {
        canvas.setAttribute("viewBox", `0 0 ${size.width} ${size.height}`);
        const scale = Math.min(canvas.clientWidth / size.width, canvas.clientHeight / size.height) || 1;
        canvas.style.setProperty("--hairline", `${Math.max(1, 1 / scale)}px`);
      },
      stale: (one: number) => one !== previewTicket,
    },
    ticket,
  );
}

// --- The tree ----------------------------------------------------------------
function Tree() {
  const {merged} = S.indexes.value,
    scope = S.scope.value,
    expanded = S.expanded.value;
  const children = new Map<string | null, Instance[]>();
  for (const i of merged.design.instances) {
    if (i.kind !== "module") continue;
    const parent = i.parent ?? null;
    if (!children.has(parent)) children.set(parent, []);
    children.get(parent)!.push(i);
  }
  function branch(instance: Instance) {
    const path = instance.path,
      assembly = PF.aspects(instance).assembly;
    // A module from a library is a leaf: it has no sheet of its own to
    // open, and nothing under it in the browser.
    const leaf = PF.fromLibrary(instance);
    const descendants = leaf ? [] : children.get(path) || [];
    const isExpanded = expanded.has(path),
      choose = leaf ? `${path}, from a library` : `Open ${path}`,
      toggle = `${isExpanded ? "Collapse" : "Expand"} ${path}`;
    return (
      <li key={path}>
        <div
          class="tree-row"
          data-path={path}
          onPointerEnter={leaf ? undefined : event => showPreview(path, event.currentTarget)}
          onPointerLeave={leaf ? undefined : hidePreview}
        >
          {descendants.length ? (
            <button
              class="tree-toggle"
              type="button"
              data-tree-path={path}
              data-tree-action="toggle"
              data-toggle={path}
              aria-label={toggle}
              title={toggle}
              aria-expanded={isExpanded ? "true" : "false"}
              onClick={() => Actions.toggleExpanded(path)}
            >
              {isExpanded ? "▾" : "▸"}
            </button>
          ) : (
            <span class="tree-spacer" />
          )}
          <button
            class={`tree-select ${assembly ? "assembly" : ""} ${ctx.mark("instances", path)}`}
            type="button"
            data-tree-path={path}
            data-tree-action="select"
            data-instance={path}
            aria-label={choose}
            title={choose}
            disabled={leaf}
            // The open sheet is the one row the browser marks: where the
            // drawing is.
            aria-current={path === scope ? "location" : undefined}
            onClick={() => {
              closeBrowser();
              Actions.enter(path);
            }}
          >
            <span class="tree-name">{localName(path)}</span>
            <Badge kind="instances" id={path} />
            {assembly?.kind ? <span class="tree-kind">{assembly.kind}</span> : null}
          </button>
        </div>
        {descendants.length ? <ul hidden={!isExpanded}>{descendants.map(branch)}</ul> : null}
      </li>
    );
  }
  return <>{(children.get(null) || []).map(branch)}</>;
}

// --- The breadcrumb ----------------------------------------------------------
// Where the breadcrumb is too long for its room, its end, the sheet that
// is open, is what stays in view.
export const keepCrumbEnd = () => {
  $("crumbs").scrollLeft = $("crumbs").scrollWidth;
};

function Breadcrumb() {
  const {merged} = S.indexes.value,
    scope = S.scope.value;
  const crumb: {path: string}[] = [];
  let at = merged.instances.get(scope);
  while (at) {
    crumb.unshift(at);
    at = at.parent ? merged.instances.get(at.parent) : undefined;
  }
  useLayoutEffect(keepCrumbEnd);
  return (
    <button
      id="scope-button"
      type="button"
      aria-haspopup="dialog"
      aria-expanded={S.browsing.value ? "true" : "false"}
      aria-controls="browser"
      title={`${scope}: browse the design's modules`}
      onClick={() => {
        if (hovered) {
          hovered = false;
          return;
        }
        S.browsing.value ? closeBrowser() : openBrowser();
      }}
    >
      <svg viewBox="0 0 16 16" aria-hidden="true">
        <path d="M2.5 3.5h4M2.5 8h4M2.5 12.5h4M9.5 3.5h4M11 8h2.5M11 12.5h2.5M9.5 3.5v9" />
      </svg>
      <span id="crumbs">
        {crumb.map((i, n) => [
          n ? <span class="crumb-gap">›</span> : null,
          <span class="crumb" aria-current={i.path === scope ? "location" : undefined}>
            {localName(i.path)}
          </span>,
        ])}
      </span>
    </button>
  );
}

// --- The search --------------------------------------------------------------
function Results() {
  const {merged} = S.indexes.value;
  const matches = PF.search(merged, S.searchText.value) as {kind: S.SelectionKind & PF.Kind; id: string}[];
  return (
    <>
      {matches.slice(0, 100).map(({kind, id}) => {
        const record = merged[kind].get(id) as {parent?: string | null; owner?: string | null};
        const name =
          kind === "instances"
            ? localName(id)
            : kind === "connections"
              ? PF.connectionName(merged, id)
              : PF.netName(merged, id);
        return (
          <li key={`${kind} ${id}`}>
            <button
              class="search-result"
              type="button"
              data-result-id={id}
              data-result-kind={kind}
              title={id}
              onClick={() => {
                closeBrowser();
                ctx.pick(kind, id);
              }}
            >
              <span class="result-name">{name}</span>
              <span class="result-context">{(kind === "instances" ? record.parent : record.owner) || ""}</span>
              <Badge kind={kind} id={id} />
            </button>
          </li>
        );
      })}
    </>
  );
}

function Browser() {
  const searching = !!S.searchText.value.trim();
  return (
    <>
      <input
        id="search"
        type="search"
        placeholder="Search parts, nets, wires"
        aria-label="Search"
        value={S.searchText.value}
        onInput={event => {
          hovered = false;
          S.searchText.value = event.currentTarget.value;
        }}
      />
      <ul id="results">{searching ? <Results /> : null}</ul>
      <div id="tree-scroll" hidden={searching} onScroll={hidePreview}>
        <ul id="instances" aria-label="Modules">
          <Tree />
        </ul>
      </div>
    </>
  );
}

// --- Opening and closing -----------------------------------------------------
// Opening the browser shows where the drawing is: the branches above the
// open sheet are expanded, and its row is in view. The search at its head
// takes the keys at once.
let hovered = false,
  leaving: ReturnType<typeof setTimeout> | undefined;
export function openBrowser() {
  S.searchText.value = "";
  Actions.expandTo(S.scope.value);
  const anchor = $("breadcrumb").getBoundingClientRect();
  Object.assign($("browser").style, {left: `${Math.max(8, anchor.left)}px`, top: `${anchor.bottom + 6}px`});
  S.browsing.value = true;
  // The tree is drawn by the time the microtasks queued before this one
  // have run.
  queueMicrotask(() => {
    $("instances").querySelector("[aria-current=location]")?.scrollIntoView({block: "nearest"});
    $("search").focus({preventScroll: true});
  });
}
export function closeBrowser() {
  hovered = false;
  clearTimeout(leaving);
  if (!S.browsing.value) return;
  hidePreview();
  S.browsing.value = false;
}
export const browserOpen = () => S.browsing.value;

export function start() {
  render(<Breadcrumb />, $("breadcrumb"));
  render(<Browser />, $("browser"));
  effect(() => {
    $("browser").hidden = !S.browsing.value;
  });
  // A tree drawn again drops the sheet it previewed.
  effect(() => {
    void [S.indexes.value, S.scope.value, S.expanded.value];
    hidePreview();
  });
  // Pointing at the breadcrumb opens the browser, and it goes again when the
  // pointer leaves both, unless a search is under way; a press keeps it open
  // until a second press, Escape, or a press elsewhere.
  const stay = () => clearTimeout(leaving);
  const leave = () => {
    stay();
    if (hovered)
      leaving = setTimeout(() => {
        if (hovered && !S.searchText.value.trim()) {
          hovered = false;
          closeBrowser();
        }
      }, 250);
  };
  $("breadcrumb").addEventListener("pointerenter", event => {
    stay();
    if (event.pointerType === "mouse" && !S.browsing.value) {
      openBrowser();
      hovered = true;
    }
  });
  for (const id of ["breadcrumb", "browser"]) $(id).addEventListener("pointerleave", leave);
  $("browser").addEventListener("pointerenter", stay);
  // A press anywhere else puts it away.
  document.addEventListener(
    "pointerdown",
    event => {
      if (
        S.browsing.value &&
        !$("browser").contains(event.target as Node) &&
        !$("breadcrumb").contains(event.target as Node)
      )
        closeBrowser();
    },
    true,
  );
  window.addEventListener("resize", () => {
    keepCrumbEnd();
    closeBrowser();
  });
}
