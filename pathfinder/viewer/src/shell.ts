/* The page around the drawing: the toolbar above it, the bottom bar
 * below, the trace beside it, the theme and the sidebar's width.
 */
import {effect} from "@preact/signals";
import {h, render} from "preact";
import {BottomBar, Toolbar} from "./bars.tsx";
import * as Edges from "./edges.ts";
import * as S from "./state.ts";
import * as Workspace from "./workspace/viewer.ts";
import * as Trace from "./trace.tsx";
import * as PFUI from "./ui.ts";

const {$} = PFUI;

export function start() {
  Edges.define();
  // The theme is the page's, kept where the reader left it.
  S.theme.value = document.documentElement.dataset.theme === "light" ? "light" : "dark";
  const embedded = Workspace.followTheme(theme => {
    S.theme.value = theme;
  });
  effect(() => {
    document.documentElement.dataset.theme = S.theme.value;
    if (embedded) return;
    try {
      localStorage.setItem("pf-theme", S.theme.value);
    } catch (_) {
      /* Storage is optional. */
    }
  });
  render(h(Toolbar, null), document.querySelector<HTMLElement>('[data-region="toolbar"]')!);
  render(h(BottomBar, null), document.querySelector<HTMLElement>('[data-region="bottom"]')!);
  Trace.start();
  // The sidebar's width: its left edge is dragged. At its narrowest a
  // Connections table still fits, its values wrapping; at its widest the
  // drawing keeps the room its pane's least width gives it.
  Edges.sizedBy({pane: $("sidebar-pane"), state: S.sidebarWidth, property: "--sidebar-width", key: "pf-sidebar-width"});
}
