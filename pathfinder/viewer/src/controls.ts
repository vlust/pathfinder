/* The viewer's own controls as UI SDK primitives: what the reader (or an
 * agent) chooses that no SDK component is, each a component the agent
 * bridge can read and act on. (The view and the domain are the SDK's own
 * toggle groups, in the toolbar.)
 *
 * Each control holds a piece of the state in signals as its controlled
 * value: the scope, and the drawing's selection,
 * what it follows and what is marked. A change, whoever makes it, goes
 * through the control's API, so it is reported with its source (a mouse,
 * a key, an agent) and then set by an action; the value comes back to the
 * control from the signal. The routes at the end are what the page's own
 * buttons and drawings call, so a reader's change is reported as an
 * agent's is.
 */
import {createChange, definePrimitive} from "@ui-sdk/core";
import {createParts} from "@ui-sdk/web";
import type {HTMLAttributes} from "preact";
import {effect} from "@preact/signals";
import * as Actions from "./actions.ts";
import type * as PF from "./model.ts";
import * as S from "./state.ts";

/** What a control's change event carries: the value asked for, and who
 * asked (a mouse, a key, an agent). */
export type ChangeEvent<T> = CustomEvent<{value: T; source?: string; reason?: string}>;
type ElementProps = HTMLAttributes<HTMLElement>;
declare module "preact" {
  namespace JSX {
    interface IntrinsicElements {
      "pf-scope": ElementProps & {value?: string; items?: Item[]; onvaluechange?: (event: ChangeEvent<string>) => void};
    }
  }
}

/** One choice a control offers, as the agent reads it. */
export interface Item {
  value: string;
  label: string;
  disabled?: boolean;
}
type Details = {source?: string};
type ValueChange<T> = (value: T, details: Details) => void;

// --- A choice of one ---------------------------------------------------------
interface ChoiceOptions {
  value?: string;
  items?: Item[];
  onValueChange?: ValueChange<string>;
}
/** A control whose value is always one of its items: the scope, one
 * module of the build. `noun` names an item in a refusal. */
function choice(name: string, noun: string) {
  return definePrimitive({
    name,
    options: {value: "string", items: "value", onValueChange: "callback"},
    controlled: ["value"],
    state: (options: ChoiceOptions) => ({value: options.value ?? "", items: options.items ?? []}),
    sync: options => (options.value === undefined ? {} : {value: options.value}),
    api: context => {
      const change = createChange(context);
      context.onOptions(options => context.store.set({items: options.items ?? []}));
      return {
        items: () => context.store.get().items,
        setValue(value: string, event?: Event) {
          const {items} = context.store.get();
          const item = items.find(one => one.value === value);
          if (!item)
            throw new Error(
              items.length > 10
                ? `No ${noun} "${value}" here.`
                : `No ${noun} "${value}". The ${noun}s: ${items.map(one => one.value).join(", ")}.`,
            );
          if (item.disabled) throw new Error(`${item.label} is not offered here.`);
          return change("value", value, {reason: event ? "item-press" : "imperative", event});
        },
      };
    },
    slots: slot => ({root: slot({role: "group"})}),
    agent: {actions: ["setValue"], closed: true, items: api => api.items()},
  });
}
export const scopeChoice = choice("scope", "module");

// --- The drawing -------------------------------------------------------------
interface DrawingOptions {
  selected?: string;
  followed?: string;
  marked?: string[];
  onSelectedChange?: ValueChange<string>;
  onFollowedChange?: ValueChange<string>;
  onMarkedChange?: ValueChange<string[]>;
}
/** What a build id names, the way the build names its records. */
export function kindOf(merged: PF.Index, id: string): PF.Kind | null {
  for (const kind of ["instances", "connections", "nets", "ports", "nodes"] as const)
    if (merged[kind].has(id)) return kind;
  return null;
}
const unknown = (id: string) =>
  new Error(
    `Nothing in this build is "${id}": name a part or module by its path, a net, port or connection by its id.`,
  );

/** The drawing: what is selected in it, what it follows (a net, or a
 * connection alone), and what is marked to be seen together. */
export const drawing = definePrimitive({
  name: "drawing",
  options: {
    selected: "string",
    followed: "string",
    marked: "list",
    onSelectedChange: "callback",
    onFollowedChange: "callback",
    onMarkedChange: "callback",
  },
  controlled: ["selected", "followed", "marked"],
  state: (options: DrawingOptions) => ({
    selected: options.selected ?? "",
    followed: options.followed ?? "",
    marked: options.marked ?? ([] as string[]),
  }),
  sync: options => ({
    ...(options.selected === undefined ? {} : {selected: options.selected}),
    ...(options.followed === undefined ? {} : {followed: options.followed}),
    ...(options.marked === undefined ? {} : {marked: options.marked}),
  }),
  api: context => {
    const change = createChange(context);
    const merged = () => S.indexes.value.merged;
    return {
      /** Selects a part, module, net, port or connection by its build id. */
      select(id: string) {
        if (!kindOf(merged(), id)) throw unknown(id);
        return change("selected", id, {reason: "imperative"});
      },
      clearSelection: () => change("selected", "", {reason: "imperative"}),
      /** Follows one net or connection. Open Trace to expand the node. */
      follow(id: string) {
        const kind = kindOf(merged(), id);
        if (kind !== "nets" && kind !== "connections") throw new Error(`"${id}" is not a net or a connection.`);
        return change("followed", id, {reason: "imperative"});
      },
      stopFollowing: () => change("followed", "", {reason: "imperative"}),
      /** Opens the trace of what is followed. */
      openTrace() {
        if (!S.followed.value) throw new Error("Nothing is followed: follow a net or a connection first.");
        Actions.openTrace();
      },
      closeTrace: () => Actions.closeTrace(),
      /** Fits the whole drawing in view. */
      fit: () => fitDrawing(),
      /** Marks parts, nets, ports and connections, by build id, to be seen
       * together; marking again replaces the marks. */
      mark(ids: string[] | string) {
        const list = (Array.isArray(ids) ? ids : [ids]).map(String);
        const missing = list.filter(id => !kindOf(merged(), id));
        if (missing.length) throw unknown(missing[0]);
        return change("marked", list, {reason: "imperative"});
      },
      clearMarks: () => change("marked", [], {reason: "imperative"}),
    };
  },
  slots: slot => ({root: slot({role: "region"})}),
  agent: {
    actions: [
      "select",
      "clearSelection",
      "follow",
      "stopFollowing",
      "openTrace",
      "closeTrace",
      "fit",
      "mark",
      "clearMarks",
    ],
  },
});

// The drawing's fit, installed by the canvas (which owns the framing).
let fitDrawing = () => {};
export function onFit(fit: () => void) {
  fitDrawing = fit;
}

// --- The elements --------------------------------------------------------------
type ChoiceApi = {setValue(value: string, event?: Event): boolean};
type DrawingApi = {
  select(id: string): boolean;
  follow(id: string): boolean;
  stopFollowing(): boolean;
  mark(ids: string[]): boolean;
  clearMarks(): boolean;
};
export type ChoiceElement = HTMLElement & {api: ChoiceApi; value: string; items: Item[]};
export type DrawingElement = HTMLElement & {api: DrawingApi; selected: string; followed: string; marked: string[]};

let defined = false;
/** Registers the controls' elements: `pf-scope` and `pf-drawing`. */
export function define() {
  if (defined) return;
  defined = true;
  // The scope wraps the breadcrumb's button. It keeps a box of its own: the
  // agent's snapshot leaves out a root that is `display: contents`.
  createParts(scopeChoice, {root: {tag: "pf-scope", api: ["setValue", "items"], display: "block"}});
  createParts(drawing, {
    root: {tag: "pf-drawing", api: ["select", "follow", "stopFollowing", "mark", "clearMarks"]},
  });
}

// --- Routes ------------------------------------------------------------------------
// What the page's own controls call. Each goes through its element, so the
// change is reported; where the element is not on the page (yet), or the
// value is already the one asked for, the action runs directly.
const element = <T extends HTMLElement>(tag: string) => document.querySelector(tag) as T | null;
function through(tag: string, value: string, event: Event | undefined, otherwise: () => void) {
  const control = element<ChoiceElement>(tag);
  if (!control?.api || control.value === value || !control.api.setValue(value, event)) otherwise();
}
export const enterScope = (path: string, event?: Event) => through("pf-scope", path, event, () => Actions.enter(path));

// A selection made on the page says more than its id: which record kind, and
// the net a port was picked on. It waits here while the change goes round.
let picking: {kind: S.SelectionKind; id: string; net: string | null; pick: boolean} | null = null;
/** Selects (or, with `pick`, picks) a thing the reader clicked. */
export function selectThing(kind: S.SelectionKind, id: string, net: string | null = null, pick = false) {
  const control = element<DrawingElement>("pf-drawing");
  const direct = () => (pick ? Actions.pick(kind, id) : Actions.select(kind, id, net));
  if (!control?.api || !isRecordKind(kind) || control.selected === id) return direct();
  picking = {kind, id, net, pick};
  try {
    if (!control.api.select(id)) direct();
  } finally {
    picking = null;
  }
}
const isRecordKind = (kind: S.SelectionKind): kind is PF.Kind & S.SelectionKind =>
  kind === "instances" || kind === "nets" || kind === "connections" || kind === "ports" || kind === "nodes";

/** What the drawing's changes do: each is an action. */
export function applySelected(id: string) {
  if (!id) return Actions.clearSelection();
  const asked = picking?.id === id ? picking : null;
  const kind = asked?.kind ?? kindOf(S.indexes.value.merged, id);
  if (!kind) return;
  if (asked?.pick) Actions.pick(kind, id);
  else Actions.select(kind, id, asked?.net ?? null);
}
export function applyFollowed(id: string) {
  if (!id) return Actions.stopFollowing();
  const kind = kindOf(S.indexes.value.merged, id);
  if (kind === "connections") Actions.followConnection(id);
  else Actions.followNet(id);
}
export const applyMarked = (ids: readonly string[]) => (ids.length ? Actions.markItems(ids) : Actions.clearMarks());

/** Stops following, from the bottom bar's Stop or Esc. */
export function stopFollowingThing() {
  const control = element<DrawingElement>("pf-drawing");
  if (!control?.api || !control.followed || !control.api.stopFollowing()) Actions.stopFollowing();
}
/** Clears the marks, from the drawing's corner. */
export function clearMarking() {
  const control = element<DrawingElement>("pf-drawing");
  if (!control?.api || !control.marked.length || !control.api.clearMarks()) Actions.clearMarks();
}

/** The drawing's element follows the state, and its changes are actions. */
export function bindDrawing() {
  const control = element<DrawingElement>("pf-drawing");
  if (!control) return;
  effect(() => {
    const one = S.selected.value;
    control.selected = one.kind === "none" ? "" : isRecordKind(one.kind) ? one.id : `${one.kind}:${one.id}`;
    control.followed = S.followed.value?.id ?? "";
    control.marked = [...S.marked.value];
  });
  control.addEventListener("selectedchange", event => applySelected((event as ChangeEvent<string>).detail.value));
  control.addEventListener("followedchange", event => applyFollowed((event as ChangeEvent<string>).detail.value));
  control.addEventListener("markedchange", event => applyMarked((event as ChangeEvent<string[]>).detail.value));
}
