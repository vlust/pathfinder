/* The page around the drawing: the toolbar above it, the bottom bar
 * below, the trace beside it, the theme and the sidebar's width.
 */
import {h, render} from "preact";
import {BottomBar, Toolbar} from "./bars.tsx";
import * as Edges from "./edges.ts";
import * as S from "./state.ts";
import {startTheme} from "./theme.tsx";
import * as Trace from "./trace.tsx";
import * as PFUI from "./ui.ts";

const {$} = PFUI;

export function start() {
  Edges.define();
  startTheme();
  render(h(Toolbar, null), document.querySelector<HTMLElement>('[data-region="toolbar"]')!);
  render(h(BottomBar, null), document.querySelector<HTMLElement>('[data-region="bottom"]')!);
  Trace.start();
  // The sidebar's width: its left edge is dragged. At its narrowest a
  // Connections table still fits, its values wrapping; at its widest the
  // drawing keeps the room its pane's least width gives it.
  Edges.sizedBy({pane: $("sidebar-pane"), state: S.sidebarWidth, property: "--sidebar-width", key: "pf-sidebar-width"});
}
