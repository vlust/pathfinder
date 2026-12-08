/* The viewer's tab lists: the sidebar's tabs over the tab's panel, the
 * picture's views, a part's faces, and the trace's Drawing / Table. Each
 * is the UI SDK's tabs under the viewer's
 * own element names, its value the reader's choice in the state: a tab is
 * pressed or reached with the arrow keys, and its list says which is
 * selected to a screen reader.
 */
import {tabs} from "@ui-sdk/core/tabs";
import {createParts, wrappedButton} from "@ui-sdk/web";
import type {HTMLAttributes} from "preact";

/** Defines the tab lists' elements, before anything draws one: Preact sets
 * a list's value as the element's own property. */
export function define() {
  if (customElements.get("pf-tabs")) return;
  createParts(tabs, {
    root: {tag: "pf-tabs", display: "block", api: ["select", "focus"]},
    list: {tag: "pf-tab-list", display: "block"},
    // A wrapper of no role around the tab's own button, so the list still
    // sees its tabs as its children.
    tab: {tag: "pf-tab", display: "contents", target: wrappedButton, render: el => el.setAttribute("role", "none")},
    panel: {tag: "pf-tab-panel", display: "block"},
  });
}

/** What a list says when the reader chooses another tab. */
export type TabChange = CustomEvent<{value: string}>;
declare module "preact" {
  namespace JSX {
    interface IntrinsicElements {
      "pf-tabs": HTMLAttributes<HTMLElement> & {
        value?: string;
        orientation?: "horizontal" | "vertical";
        onvaluechange?: (event: TabChange) => void;
      };
      "pf-tab-list": HTMLAttributes<HTMLElement>;
      "pf-tab": HTMLAttributes<HTMLElement> & {value: string};
      "pf-tab-panel": HTMLAttributes<HTMLElement> & {value: string};
    }
  }
}
