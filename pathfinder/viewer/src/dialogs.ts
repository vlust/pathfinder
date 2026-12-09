/* The viewer's dialogs and tab lists, as elements of its own made from the
 * UI SDK's primitives: the trace, the list of comments and the composer
 * are each a `<pf-dialog>` (and the trace's Drawing / Table the tab list
 * of tabs.ts).
 *
 * A dialog is its own content: the element that holds its id is the one
 * that opens, carries `role=dialog` and is read for `open`. Its `open` is
 * a property only, so it is always set, true or false, from the state
 * that owns it; Escape, a Close part or an agent asks through `openchange`,
 * and the state answers by setting it again. A tab list's `value` is set
 * the same way and asks through `valuechange`.
 *
 * The SDK writes each part's role, ids and ARIA state, and brings the
 * keys: Escape closes a dialog, Tab stays in a modal one, the arrow keys,
 * Home and End move between tabs.
 */
import {dialog} from "@ui-sdk/core/dialog";
import {createParts, wrappedButton} from "@ui-sdk/web";
import type {HTMLAttributes} from "preact";
import * as Tabs from "./tabs.ts";

/** A `<pf-dialog>` as the viewer drives it. */
export interface DialogElement extends HTMLElement {
  open: boolean;
}
/** What a dialog asks for: to open (true) or to close (false), and why. */
export type OpenChange = CustomEvent<{value: boolean; reason: string}>;
/** What a tab list asks for: the tab to select, and why. */
export type ValueChange = CustomEvent<{value: string; reason: string}>;

declare module "preact" {
  namespace JSX {
    interface IntrinsicElements {
      "pf-dialog-close": HTMLAttributes<HTMLElement>;
    }
  }
}

let defined = false;
/** Define the elements, once, before anything renders one: an element
 * Preact sets a property on before it is defined keeps that property as
 * its own, over the element's. */
export function define() {
  if (defined) return;
  defined = true;
  createParts(dialog, {
    // The dialog fills its content slot itself, so the box that opens is
    // the element the page names, and an agent finds it with a box.
    root: {
      tag: "pf-dialog",
      self: "content",
      display: "block",
      kinds: {open: "value"},
      api: ["isOpen", "setOpen", "close", "focus"],
    },
    close: {tag: "pf-dialog-close", target: wrappedButton, display: "contents"},
  });
  // The trace's Drawing / Table is a tab list as the sidebar's are.
  Tabs.define();
}

/** The dialog with this id. */
export const dialogById = (id: string) => document.getElementById(id) as DialogElement;
