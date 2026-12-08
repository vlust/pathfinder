/* The frames the workspace shows its designs and libraries in.
 *
 * Each design's viewer and each library's explorer is its own page, the
 * same one `pf watch` and `pf library serve` serve, in a frame of its own.
 * A frame is made the first time it is shown and kept after, hidden, so
 * going back to a design finds it as it was left: its sheet, its selection,
 * its zoom. The Changes environment has a second frame of each design it
 * shows, which it drives to what a change is about.
 */
import {useLayoutEffect, useRef} from "preact/hooks";
import type {Viewer} from "./viewer.ts";

const made = new Map<string, HTMLIFrameElement>();

/** The frame `key` names, made on `src` if it is not made yet. */
function frame(key: string, src: string, title: string): HTMLIFrameElement {
  let one = made.get(key);
  if (!one) {
    one = document.createElement("iframe");
    one.className = "env-frame";
    one.dataset.frame = key;
    one.title = title;
    one.src = src;
    made.set(key, one);
  }
  return one;
}

/** A place frames are shown in: the one `active` names, made now if it is
 * not, the others it holds hidden. */
export function Frames({
  active,
  src,
  title,
}: {
  active: string | null;
  src: (key: string) => string;
  title: (key: string) => string;
}) {
  const host = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const place = host.current;
    if (!place) return;
    if (active) {
      const shown = frame(active, src(active), title(active));
      if (shown.parentElement !== place) place.append(shown);
    }
    for (const child of place.querySelectorAll<HTMLIFrameElement>(":scope > iframe"))
      child.hidden = child.dataset.frame !== active;
  });
  return <div class="frames" ref={host} />;
}

/** The viewer in the frame `key` names, once its page has started. */
export function viewer(key: string): Viewer | null {
  try {
    return (made.get(key)?.contentWindow as (Window & {pfViewer?: Viewer}) | null)?.pfViewer ?? null;
  } catch (_) {
    return null;
  }
}

/** Do `act` with the viewer in frame `key` as soon as it has started: now
 * if it has, else when it has. A later call for the same frame replaces
 * one still waiting. */
const waiting = new Map<string, ReturnType<typeof setInterval>>();
export function whenReady(key: string, act: (viewer: Viewer) => void) {
  clearInterval(waiting.get(key));
  waiting.delete(key);
  const now = viewer(key);
  if (now) {
    act(now);
    return;
  }
  let tries = 0;
  const timer = setInterval(() => {
    const ready = viewer(key);
    if (ready || ++tries > 300) {
      clearInterval(timer);
      waiting.delete(key);
      if (ready) setTimeout(() => act(ready), 50);
    }
  }, 100);
  waiting.set(key, timer);
}
