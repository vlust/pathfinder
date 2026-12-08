/* Marks: things set out to be seen together, by an agent pointing at them
 * or by the reader. A mark is its own look, apart from the selection and
 * from what is followed, and stays until it is cleared: by the reader,
 * from the corner of the drawing that counts the marks, or by the agent.
 */
import {effect} from "@preact/signals";
import {render} from "preact";
import * as Controls from "./controls.ts";
import {Icon, Picture} from "./pictures.tsx";
import * as S from "./state.ts";
import {$} from "./ui.ts";

// The attributes a drawing names what it draws by: one build id each, or a
// space-separated list of them.
const ONE = ["data-instance", "data-placed", "data-port-id", "data-port", "data-net-id", "data-conductor", "data-wire"];
const MANY = ["data-connections", "data-nets"];
const SELECTOR = [...ONE, ...MANY].map(name => `[${name}]`).join(",");

/** Marks what `root` draws of the marked things. */
export function applyMarks(root: Element) {
  const marked = S.marked.value;
  for (const old of root.querySelectorAll("[data-marked]")) old.removeAttribute("data-marked");
  if (!marked.size) return;
  for (const node of root.querySelectorAll(SELECTOR)) {
    const ids = [
      ...ONE.map(name => node.getAttribute(name)),
      ...MANY.flatMap(name => (node.getAttribute(name) || "").split(" ")),
    ];
    if (ids.some(id => id && marked.has(id))) node.setAttribute("data-marked", "");
  }
}

// The drawing's corner: the mark, how many things carry it, and the control
// that clears them.
function MarkCount() {
  const n = S.marked.value.size;
  return (
    <>
      <Picture name="mark" class="status-mark" />
      <span>{String(n)}</span>
      <Icon
        name="clear"
        label={`Clear the ${n === 1 ? "mark" : `${n} marks`}`}
        class="marks-clear"
        onClick={Controls.clearMarking}
      />
    </>
  );
}

export function start() {
  render(<MarkCount />, $("marks"));
  effect(() => {
    $("marks").hidden = !S.marked.value.size;
  });
}
