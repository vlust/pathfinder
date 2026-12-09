/* The page's resizable edges: the sidebar's left edge, between the drawing
 * and the sidebar, and the upper edge of the sidebar's picture, between its
 * tabs and the picture. Each is the separator of a group of panes, the UI
 * SDK's resizable under the viewer's own element names: it is dragged, moved
 * with the arrow keys, and says where it stands to a screen reader.
 *
 * The group lays out its panes in shares of the group; the reader's lengths
 * are pixels, so the sidebar keeps its width when the window grows, and a
 * reload keeps it in any window. So a length is the one thing set: a custom
 * property on the document, set from storage before the first paint, which
 * the stylesheet sizes the pane by. The group's layout follows the panes as
 * they are laid out, and a change to it (a drag, a key, the agent) is read
 * back as a length.
 */
import {effect, type Signal} from "@preact/signals";
import {resizable} from "@ui-sdk/core/resizable";
import {createParts} from "@ui-sdk/web";

/** Defines the group, its panes and its edges; the page's groups are
 * elements of the page, so they are defined before anything reads them. */
export function define() {
  if (customElements.get("pf-split")) return;
  createParts(resizable, {
    root: {tag: "pf-split", display: "block"},
    // A pane keeps the id it is written with: the edge names it, and the
    // page finds a zone by it.
    panel: {tag: "pf-split-pane", display: "block", kinds: {id: "string"}},
    handle: {tag: "pf-split-edge", display: "block"},
  });
}

// A group, whose layout is its panes' shares in percent, in order.
interface Group extends HTMLElement {
  layout?: number[];
}
type LayoutChange = CustomEvent<{value: number[]; reason: string}>;

/** A pane whose length is the reader's. */
export interface Length {
  /** The pane, a child of its group. */
  pane: HTMLElement;
  /** The length in px, null for the stylesheet's own. */
  state: Signal<number | null>;
  /** The custom property on the document the stylesheet sizes the pane by. */
  property: string;
  /** Where the length is kept between reloads. */
  key: string;
}
/** Sizes `pane` by the reader's length, and its group's edge by the pane. */
export function sizedBy({pane, state, property, key}: Length) {
  const group = pane.parentElement as Group;
  const vertical = group.getAttribute("orientation") === "vertical";
  const panes = () => [...group.children].filter((one): one is HTMLElement => one.localName === "pf-split-pane");
  const lengths = () => panes().map(one => one.getBoundingClientRect()[vertical ? "height" : "width"]);
  const sum = (all: number[]) => all.reduce((a, b) => a + b, 0);
  // A pane's least length, in px as the page writes it.
  const least = (one: HTMLElement) => Number.parseFloat(one.getAttribute("min-size") ?? "") || 0;
  // The layout is the panes' shares as they are laid out, given to the group
  // each time one changes size, so a drag starts where the edge is. A length
  // kept from a larger window, which leaves another pane less than its
  // least, is brought inside this one; what is kept stays as it was.
  let shares: number[] = [];
  const follow = () => {
    const all = lengths(),
      space = sum(all),
      at = panes().indexOf(pane);
    if (!space) return;
    const short = sum(panes().map((one, other) => (other === at ? 0 : Math.max(0, least(one) - all[other]))));
    if (short >= 1) {
      const fits = Math.max(least(pane), Math.floor(all[at] - short));
      document.documentElement.style.setProperty(property, `${fits}px`);
      return;
    }
    const next = all.map(one => (one / space) * 100);
    if (next.length === shares.length && next.every((one, other) => Math.abs(one - shares[other]) < 1e-6)) return;
    group.layout = shares = next;
  };
  const watch = new ResizeObserver(follow);
  for (const one of panes()) watch.observe(one);
  // A change the reader or the agent makes is a length. The group refits its
  // shares itself when it is resized, measured as the sum of its panes; the
  // fit above is the one a window makes, so that change is not one.
  group.addEventListener("layoutchange", event => {
    const {value, reason} = (event as LayoutChange).detail;
    const at = panes().indexOf(pane);
    if (reason === "resize" || value[at] === undefined) return;
    state.value = Math.round((value[at] * sum(lengths())) / 100);
  });
  effect(() => {
    const length = state.value;
    if (length === null) return;
    document.documentElement.style.setProperty(property, `${length}px`);
    try {
      localStorage.setItem(key, String(length));
    } catch (_) {
      /* Storage is optional. */
    }
  });
}
