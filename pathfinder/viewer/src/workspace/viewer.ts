/* What the workspace and a viewer in one of its frames say to each other.
 *
 * Both pages are served by `pf develop` from one origin, so each calls the
 * other directly: the workspace drives a viewer through `pfViewer` on the
 * frame's window, and a viewer tells the workspace through `pfWorkspace`
 * on its parent's. A viewer opened on its own (`pf watch`, a file) finds
 * no parent that has one, and does what it always did.
 */
import type {CommentTarget} from "../design.gen.ts";

/** A viewer, as the workspace drives it. */
export interface Viewer {
  /** The path of the design's root instance. */
  root(): string;
  /** Show a record where it is drawn and select it: `instances`, `ports`,
   * `nets` or `connections`, by its id. */
  select(kind: string, id: string): void;
  /** Show what a comment is about. */
  reveal(on: CommentTarget): void;
  /** Open a module's sheet. */
  enter(path: string): void;
  view(name: "schematic" | "layout" | "scene" | "bom" | "source" | "validation"): void;
  /** Where an instance is written: the sheet, by the label the build
   * keeps it under, and the line. */
  writtenAt(path: string): {file: string; line: number} | null;
  /** The instance a line of a sheet writes, by the sheet's label: the
   * first module built from that sheet that holds it. */
  instanceAt(file: string, line: number): string | null;
  /** The instances a change touches, and every module above them. */
  affected(): string[];
}

/** The workspace, as a viewer in it tells it things. */
export interface Host {
  /** A popup saved a comment without opening or resizing the conversation. */
  commentsChanged(design: string, sent: boolean): void;
  /** The reader asked for the comments: show the threads. */
  openThreads(design: string): void;
}

/** The workspace this page is shown in, if it is shown in one. */
export function host(): Host | null {
  try {
    if (window.parent === window) return null;
    return (window.parent as Window & {pfWorkspace?: Host}).pfWorkspace ?? null;
  } catch (_) {
    return null; /* Another origin's frame: not a workspace. */
  }
}

/** The design a viewer is, by the path the workspace serves it under. */
export function designOf(location: Location): string {
  return decodeURIComponent(location.pathname.split("/")[2] || "");
}

/** The top bar owns the theme in a workspace, including frames that load
 * after a switch or have no access to local storage. */
export function followTheme(apply: (theme: "dark" | "light") => void) {
  if (!host()) return false;
  const sync = () => apply(window.parent.document.documentElement.dataset.theme === "light" ? "light" : "dark");
  window.addEventListener("pf-theme", sync);
  sync();
  return true;
}
