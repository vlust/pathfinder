/* The modules the reader went through, as the browser's own history.
 *
 * Every module entered is a page of history, so the browser's Back and
 * Forward, a mouse's back and forward buttons and Alt+Left and Alt+Right
 * go up and down the way the reader came. Each page keeps what the reader
 * had there as they left it, the view and the selection, and Back returns
 * to both. The address names the module open, after a `#`, so a reload
 * (and a link) opens that module again.
 */
import {effect} from "@preact/signals";
import * as Actions from "./actions.ts";
import * as Controls from "./controls.ts";
import * as PF from "./model.ts";
import * as S from "./state.ts";

/** A page of history: where the reader was and what they had there. */
interface Place {
  scope: string;
  view: S.View;
  selected: S.Selection;
}
const isPlace = (value: unknown): value is Place =>
  !!value && typeof value === "object" && typeof (value as Place).scope === "string";

const here = (): Place => ({scope: S.scope.value, view: S.view.value, selected: S.selected.value});
/** The address of a module: the page's own, with the module after `#`;
 * the design's root is the page alone. */
function addressOf(scope: string) {
  const url = new URL(location.href);
  url.hash = scope === S.build.value.design.root ? "" : encodeURI(scope);
  return url.href;
}
/** The module an address names, where the build has it. */
function scopeOf(hash: string): string | null {
  let path: string;
  try {
    path = decodeURI(hash.replace(/^#/, ""));
  } catch {
    return null;
  }
  return enterable(path) ? path : null;
}
function enterable(path: string) {
  const one = S.indexes.value.merged.instances.get(path);
  return !!one && (path === S.build.value.design.root || !PF.fromLibrary(one));
}

/** While a page of history is being returned to, nothing is written. */
let returning = false;
/** Return to a place: the module first, as any entering goes, then the
 * view and the selection it had, where the build still has them. */
function returnTo(place: Place) {
  if (!enterable(place.scope)) return;
  returning = true;
  try {
    Controls.enterScope(place.scope);
    if (S.isView(place.view)) Actions.setView(place.view);
    const one = place.selected;
    if (one.kind === "none" || !Actions.selectionKept(one)) return;
    if (one.kind === "section" || one.kind === "mounting") Actions.selectAspect(one);
    else Controls.selectThing(one.kind, one.id);
  } finally {
    returning = false;
  }
}

export function start() {
  // A page opened at a module's address opens that module.
  const named = scopeOf(location.hash);
  if (named && named !== S.scope.value) Controls.enterScope(named);
  history.replaceState(here(), "", addressOf(S.scope.value));
  let shown = S.scope.value;
  // A module entered is a new page; anything else changed is kept on the
  // page the reader is on, so leaving it keeps it as it was.
  effect(() => {
    const place = here();
    if (returning) {
      shown = place.scope;
      history.replaceState(place, "", addressOf(place.scope));
    } else if (place.scope !== shown) {
      shown = place.scope;
      history.pushState(place, "", addressOf(place.scope));
    } else history.replaceState(place, "", addressOf(place.scope));
  });
  window.addEventListener("popstate", event => {
    if (isPlace(event.state)) returnTo(event.state);
    else {
      // An address typed or followed: the module it names, as it stands.
      const scope = scopeOf(location.hash) ?? S.build.value.design.root;
      returnTo({scope, view: S.view.value, selected: S.NOTHING});
    }
  });
}
