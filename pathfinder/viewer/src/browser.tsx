/* The browser: the design's modules as an outline, dropped from the
 * breadcrumb. It holds modules and nothing else, a part is found in the
 * drawing or by the search at its head, and choosing a module opens its
 * sheet. A module that is an assembly says its kind at the row's end.
 */
import {batch, computed, effect} from "@preact/signals";
import {command} from "@ui-sdk/core/command";
import {popover} from "@ui-sdk/core/popover";
import {tree} from "@ui-sdk/core/tree";
import {createParts, wrappedButton, wrappedChild} from "@ui-sdk/web";
import {type HTMLAttributes, render} from "preact";
import {useLayoutEffect} from "preact/hooks";
import * as Actions from "./actions.ts";
import * as Controls from "./controls.ts";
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
// The modules as a tree: arrow keys move along the rows, Right and Left
// open and close a branch, typing a name goes to it, and Enter or a press
// on a module's name opens its sheet. The branches open are the reader's
// (`S.expanded`); the row selected is the open sheet.
const expandedList = computed(() => [...S.expanded.value]);
function onExpandedChange(event: CustomEvent<{value: string[]}>) {
  const next = new Set(event.detail.value),
    now = S.expanded.value;
  if (next.size === now.size && [...next].every(path => now.has(path))) return;
  for (const path of new Set([...next, ...now]))
    if (next.has(path) !== now.has(path)) Actions.toggleExpanded(path, next.has(path));
}
// The row selected follows the sheet that is open, and nothing else.
function onTreeValueChange(event: CustomEvent<{value: string | null}>) {
  if (event.detail.value !== S.scope.value) event.preventDefault();
}
function onTreeAction(event: CustomEvent<{value: string}>) {
  closeBrowser();
  Controls.enterScope(event.detail.value, event);
}
// A toggle is a button: Space and Enter on it press it, and open or close
// its branch, rather than choose its row as the tree would.
function ownKeys(event: KeyboardEvent) {
  if (event.key === " " || event.key === "Enter") event.stopPropagation();
}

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
  // Functions first. Keep each physical assembly available as a second
  // way in, with its nested assemblies under it.
  const rank = (one: Instance) => (PF.aspects(one)["pf.function"] ? 0 : PF.aspects(one)["pf.location"] ? 2 : 1);
  for (const list of children.values()) list.sort((a, b) => rank(a) - rank(b));
  function branch(instance: Instance) {
    const path = instance.path,
      assembly = PF.aspects(instance).assembly,
      byFunction = PF.aspects(instance)["pf.function"],
      prefix = byFunction ? "=" : PF.aspects(instance)["pf.location"] ? "+" : "";
    const descendants = children.get(path) || [];
    const isExpanded = expanded.has(path),
      choose = `Open ${path}`,
      toggle = `${isExpanded ? "Collapse" : "Expand"} ${path}`;
    return (
      <pf-tree-item key={path} value={path} label={localName(path)}>
        <div
          class="tree-row"
          data-path={path}
          onPointerEnter={event => showPreview(path, event.currentTarget)}
          onPointerLeave={hidePreview}
        >
          {descendants.length ? (
            <pf-tree-toggle>
              <button
                class="tree-toggle"
                type="button"
                tabIndex={-1}
                data-tree-path={path}
                data-tree-action="toggle"
                data-toggle={path}
                aria-label={toggle}
                title={toggle}
                aria-expanded={isExpanded ? "true" : "false"}
                onKeyDown={ownKeys}
              >
                {isExpanded ? "▾" : "▸"}
              </button>
            </pf-tree-toggle>
          ) : (
            <span class="tree-spacer" />
          )}
          <pf-tree-label>
            <button
              class={`tree-select ${assembly ? "assembly" : ""} ${ctx.mark("instances", path)}`}
              type="button"
              tabIndex={-1}
              data-tree-path={path}
              data-tree-action="select"
              data-instance={path}
              aria-label={choose}
              title={choose}
              // The open sheet is the one row the browser marks: where the
              // drawing is.
              aria-current={path === scope ? "location" : undefined}
            >
              <span class="tree-name">
                {prefix}
                {localName(path)}
              </span>
              <Badge kind="instances" id={path} />
              {byFunction ? <span class="tree-kind">function</span> : null}
              {assembly?.kind ? <span class="tree-kind">{assembly.kind}</span> : null}
            </button>
          </pf-tree-label>
        </div>
        {descendants.length ? <pf-tree-group>{descendants.map(branch)}</pf-tree-group> : null}
      </pf-tree-item>
    );
  }
  return (
    <pf-tree
      id="instances"
      aria-label="Modules"
      activation="manual"
      expand-on-press="false"
      expanded={expandedList.value}
      value={scope}
      onexpandedchange={onExpandedChange}
      onvaluechange={onTreeValueChange}
      onaction={onTreeAction}
    >
      {(children.get(null) || []).map(branch)}
    </pf-tree>
  );
}

// --- The breadcrumb ----------------------------------------------------------
// Where the breadcrumb is too long for its room, its end, the sheet that
// is open, is what stays in view.
export const keepCrumbEnd = () => {
  $("crumbs").scrollLeft = $("crumbs").scrollWidth;
};

/** A press on a module above the open one opens it, and only that: the
 * browser stays as it was. */
function upTo(event: MouseEvent, path: string) {
  event.preventDefault();
  event.stopPropagation();
  closeBrowser();
  Controls.enterScope(path, event);
}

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
      onClick={pressed}
    >
      <svg viewBox="0 0 16 16" aria-hidden="true">
        <path d="M2.5 3.5h4M2.5 8h4M2.5 12.5h4M9.5 3.5h4M11 8h2.5M11 12.5h2.5M9.5 3.5v9" />
      </svg>
      <span id="crumbs">
        {crumb.map((i, n) => [
          n ? <span class="crumb-gap">›</span> : null,
          i.path === scope ? (
            <span class="crumb" aria-current="location">
              {localName(i.path)}
            </span>
          ) : (
            // biome-ignore lint/a11y: a module above inside the breadcrumb's button; the keyboard goes up with Alt+Left, or by the browser's tree
            <span
              class="crumb"
              data-crumb={i.path}
              title={`Open ${i.path}`}
              onClick={event => upTo(event, i.path)}
              onPointerDown={event => event.stopPropagation()}
            >
              {localName(i.path)}
            </span>
          ),
        ])}
      </span>
    </button>
  );
}

// --- The search --------------------------------------------------------------
// A search field over the things it finds, as a command list: typing lists
// them in place of the tree, the arrow keys move along them while the keys
// stay in the field, and Enter or a press picks one. What matches is the
// model's to say (`PF.search`), so the list keeps what it is given.
const resultValue = (kind: string, id: string) => JSON.stringify([kind, id]);
function onResult(event: CustomEvent<{value: string}>) {
  const [kind, id] = JSON.parse(event.detail.value) as [S.SelectionKind & PF.Kind, string];
  closeBrowser();
  ctx.pick(kind, id);
}
function onQueryChange(event: CustomEvent<{value: string; reason: string}>) {
  // Escape puts the browser away, from its search too, rather than only
  // clearing what was typed.
  if (event.detail.reason === "escape-key") return event.preventDefault();
  S.searchText.value = event.detail.value;
}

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
          <pf-search-result key={`${kind} ${id}`} value={resultValue(kind, id)}>
            <button
              class="search-result"
              type="button"
              tabIndex={-1}
              data-result-id={id}
              data-result-kind={kind}
              title={id}
            >
              <span class="result-name">{name}</span>
              <span class="result-context">{(kind === "instances" ? record.parent : record.owner) || ""}</span>
              <Badge kind={kind} id={id} />
            </button>
          </pf-search-result>
        );
      })}
    </>
  );
}

function Browser() {
  const searching = !!S.searchText.value.trim();
  return (
    <pf-search query={S.searchText.value} onquerychange={onQueryChange} onaction={onResult}>
      <pf-search-input>
        <input id="search" placeholder="Search parts, nets, wires" aria-label="Search" />
      </pf-search-input>
      <pf-search-results id="results">{searching ? <Results /> : null}</pf-search-results>
      <div id="tree-scroll" hidden={searching} onScroll={hidePreview}>
        <Tree />
      </div>
    </pf-search>
  );
}

// --- Opening and closing -----------------------------------------------------
// The browser is a popover under the breadcrumb: pointing at the breadcrumb
// opens it and leaving both puts it away again, unless a search is under
// way; a press keeps it open until a second press, Escape, or a press
// elsewhere. Opening it shows where the drawing is: the branches above the
// open sheet are expanded, and its row is in view. Opened by a press, the
// search at its head takes the keys at once.
function onOpenChange(event: CustomEvent<{value: boolean; reason: string; event?: Event}>) {
  const {value, reason} = event.detail;
  if (!value && reason === "trigger-hover" && S.searchText.value.trim()) return event.preventDefault();
  // The Escape that puts the browser away does nothing else: what is
  // followed stays followed.
  if (reason === "escape-key") event.detail.event?.stopPropagation();
  value ? openBrowser() : closeBrowser();
}

// A press on the breadcrumb while pointing opened the browser keeps it
// open, and gives the search the keys as a press that opened it would.
function pressed() {
  if (S.browsing.value) queueMicrotask(() => S.browsing.value && $("search").focus({preventScroll: true}));
}

// The popover's content is the page's own `#browser`, beside the
// workspace, and names this root with its `for`.
function Popover() {
  // The scope is a control an agent reads and sets: every module with a
  // sheet of its own is one it can enter.
  const items = S.indexes.value.merged.design.instances
    .filter(one => one.kind === "module")
    .map(one => ({value: one.path, label: one.path}));
  return (
    <pf-scope
      aria-label="Scope"
      value={S.scope.value}
      items={items}
      onvaluechange={event => Actions.enter(event.detail.value)}
    >
      <pf-browser
        id="browser-popover"
        open={S.browsing.value}
        open-on-hover
        delay={0}
        close-delay={250}
        onopenchange={onOpenChange}
      >
        <pf-browser-trigger>
          <Breadcrumb />
        </pf-browser-trigger>
      </pf-browser>
    </pf-scope>
  );
}

export function openBrowser() {
  if (S.browsing.value) return;
  batch(() => {
    S.searchText.value = "";
    Actions.expandTo(S.scope.value);
    S.browsing.value = true;
  });
  requestAnimationFrame(() =>
    $("instances").querySelector("[aria-current=location]")?.scrollIntoView({block: "nearest"}),
  );
}
export function closeBrowser() {
  if (!S.browsing.value) return;
  hidePreview();
  S.browsing.value = false;
}

/** The browser's elements: the popover, its search and its tree, made from
 * UI SDK primitives under the viewer's own names. Defined before anything
 * renders them, so the properties written on them are theirs. */
export function define() {
  createParts(popover, {
    root: {
      tag: "pf-browser",
      defaults: {dismissible: true},
      state: {open: {get: api => api.isOpen(), set: (api, open: boolean) => api.setOpen(!!open)}},
    },
    trigger: {tag: "pf-browser-trigger", target: wrappedButton, display: "contents"},
    content: {tag: "pf-browser-content"},
  });
  createParts(command, {
    root: {
      tag: "pf-search",
      display: "block",
      defaults: {autoHighlight: true, loop: true},
      options: () => ({filter: false}),
      state: {query: {get: api => api.getQuery(), set: (api, query: string) => api.setQuery(query ?? "")}},
    },
    input: {tag: "pf-search-input", target: wrappedChild("input"), display: "contents"},
    list: {tag: "pf-search-results", display: "block"},
    item: {tag: "pf-search-result", target: wrappedButton, display: "contents"},
  });
  createParts(tree, {
    root: {
      tag: "pf-tree",
      display: "block",
      defaults: {focusableWhenDisabled: true},
      state: {
        value: {get: api => api.getValue(), set: (api, value: string | null) => api.setValue(value ?? null)},
        expanded: {get: api => api.getExpanded(), set: (api, value: string[]) => api.setExpanded(value ?? [])},
      },
    },
    // An item's own group makes it a branch.
    item: {
      tag: "pf-tree-item",
      display: "block",
      context: el => (el.querySelector(":scope > pf-tree-group") ? {branch: true} : {}),
    },
    label: {tag: "pf-tree-label", target: wrappedButton, display: "contents"},
    indicator: {tag: "pf-tree-toggle", target: wrappedButton, display: "contents"},
    group: {tag: "pf-tree-group", display: "block"},
  });
}

export function start() {
  define();
  render(<Popover />, $("breadcrumb"));
  render(<Browser />, $("browser"));
  // A tree drawn again drops the sheet it previewed.
  effect(() => {
    void [S.indexes.value, S.scope.value, S.expanded.value];
    hidePreview();
  });
  window.addEventListener("resize", () => {
    keepCrumbEnd();
    closeBrowser();
  });
}

// The browser's elements, as the JSX above writes them.
type On<T> = (event: CustomEvent<T>) => void;
declare module "preact" {
  namespace JSX {
    interface IntrinsicElements {
      "pf-browser": HTMLAttributes<HTMLElement> & {
        open?: boolean;
        "open-on-hover"?: boolean;
        delay?: number;
        "close-delay"?: number;
        onopenchange?: On<{value: boolean; reason: string; event?: Event}>;
      };
      "pf-browser-trigger": HTMLAttributes<HTMLElement>;
      "pf-search": HTMLAttributes<HTMLElement> & {
        query?: string;
        onquerychange?: On<{value: string; reason: string}>;
        onaction?: On<{value: string}>;
      };
      "pf-search-input": HTMLAttributes<HTMLElement>;
      "pf-search-results": HTMLAttributes<HTMLElement>;
      "pf-search-result": HTMLAttributes<HTMLElement> & {value: string};
      "pf-tree": HTMLAttributes<HTMLElement> & {
        activation?: "automatic" | "manual";
        "expand-on-press"?: "false";
        expanded?: string[];
        value?: string | null;
        onexpandedchange?: On<{value: string[]}>;
        onvaluechange?: On<{value: string | null}>;
        onaction?: On<{value: string}>;
      };
      "pf-tree-item": HTMLAttributes<HTMLElement> & {value: string; label?: string; disabled?: boolean};
      "pf-tree-toggle": HTMLAttributes<HTMLElement>;
      "pf-tree-label": HTMLAttributes<HTMLElement>;
      "pf-tree-group": HTMLAttributes<HTMLElement>;
    }
  }
}
