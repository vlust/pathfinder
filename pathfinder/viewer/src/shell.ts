/* The page around the drawing: the toolbar above it, the bottom bar
 * below, the trace beside it, the theme and the sidebar's width.
 */
import {effect} from "@preact/signals";
import {h, render} from "preact";
import {BottomBar, Toolbar} from "./bars.tsx";
import * as S from "./state.ts";
import * as Trace from "./trace.tsx";
import * as PFUI from "./ui.ts";

const {$} = PFUI;
const SIDEBAR_MIN = 280;

export function start() {
  // The theme is the page's, kept where the reader left it.
  S.theme.value = document.documentElement.dataset.theme === "light" ? "light" : "dark";
  effect(() => {
    document.documentElement.dataset.theme = S.theme.value;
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
  // drawing keeps the room the grid gives it.
  PFUI.sizeBy($("sidebar-edge"), {
    key: "pf-sidebar-width",
    property: "--sidebar-width",
    axis: "x",
    sign: -1,
    size: () => $("inspector").getBoundingClientRect().width,
    limits: () => [SIDEBAR_MIN, window.innerWidth - 320],
  });
}
