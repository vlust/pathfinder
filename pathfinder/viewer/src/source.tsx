/* The Source view: the sheet the open module was written in, as it was read.
 *
 * A module's type is the file it was made from, and the build keeps the text
 * of each of the project's sheets beside the design. This view shows the one
 * for the scope, numbered by line, so what the drawing shows can be read
 * against what was written. It is a reading view: nothing here edits a file.
 *
 * A sheet is two files, its schematic and its layout sheet; where the scope
 * has both, the head names the two and the one shown is pressed. A layout
 * sheet runs in its schematic's scope, so a name it reads from there leads
 * to the schematic's line, and a line of it that names a part ends in that
 * part's name, as a line that makes one does.
 *
 * A name leads to where it is defined: Ctrl-click (Cmd-click on a Mac) on
 * it opens that file at that line, a library's or the standard library's
 * too, which the build kept for this; a load's path and a module's sheet
 * lead to their file. Back, or Alt+Left, returns the way it came.
 *
 * The two are linked both ways. The build keeps which lines of a sheet make
 * each instance: a line that makes one ends in its name, which shows it in
 * the drawing, and a part selected, or Ctrl-clicked anywhere it is drawn,
 * opens its sheet here at those lines. A part selected offers the lines of
 * the layout sheet that name it too, and every line about it is marked.
 *
 * Where `pf watch` serves the page and knows the reader's editor, Alt-click
 * on a line opens the file there, at that line and column.
 *
 * Where `pf watch` keeps comments, lines are commented on as on a pull
 * request: hovering a line offers a + beside its number, which opens a
 * comment under it, or, dragged over more lines, under all of them. A click
 * on a number picks a line and a shift-click the lines up to it, which C
 * comments on. Each comment is shown under the lines it is about, with what
 * can be done with it, and those lines are marked.
 */
import {render as draw, type VNode} from "preact";
import * as Workspace from "./workspace/viewer.ts";
import * as PFComments from "./comments.tsx";
import {type Context, ctx as context, offered} from "./context.ts";
import type {Comment, Instance, Sheet} from "./design.gen.ts";
import {Icon, Picture} from "./pictures.tsx";
import * as S from "./state.ts";
import {sheetOf as author} from "./model.ts";
import {$} from "./ui.ts";

/** What Source reads of the page it is drawn in: the viewer's state, or
 * the library explorer's one type at a time. The explorer has views of its
 * own (a symbol), and no drawing to go back to. */
export type SourceContext = Pick<Context, "scope" | "sources" | "redraw" | "finish"> &
  Partial<Pick<Context, "setView" | "lastDrawing" | "selected">> &
  Reads & {view: string};
/** Of the build, Source reads only which type each instance is, and it
 * picks only instances. */
interface Reads {
  readonly merged: {readonly instances: ReadonlyMap<string, Pick<Instance, "type" | "aspects">>};
  pick(kind: "instances", id: string): void;
  reportState(scope: string, view: "source"): S.SourceState;
}

const KEYWORDS = new Set([
  "and",
  "break",
  "continue",
  "def",
  "elif",
  "else",
  "for",
  "if",
  "in",
  "lambda",
  "load",
  "not",
  "or",
  "pass",
  "return",
  "while",
]);
const CONSTANTS = new Set(["None", "True", "False"]);
/** What a run of a line's text is, as it is coloured. */
export type TokenKind =
  | "string"
  | "comment"
  | "number"
  | "keyword"
  | "constant"
  | "call"
  | "name"
  | "space"
  | "punctuation";
export interface Run {
  kind: TokenKind;
  text: string;
}
/** One line of Starlark as runs of text and the kind of token each is. A
 * string that opens with three quotes runs on over lines, so the state
 * between lines is the quote it is inside, if any. */
function tokens(line: string, open: string | null = null): {runs: Run[]; open: string | null} {
  const out: Run[] = [];
  let at = 0;
  const push = (kind: TokenKind, text: string) => {
    if (text) out.push({kind, text});
  };
  if (open) {
    const end = line.indexOf(open);
    if (end < 0) return {runs: [{kind: "string", text: line}], open};
    push("string", line.slice(0, end + 3));
    at = end + 3;
    open = null;
  }
  while (at < line.length) {
    const rest = line.slice(at);
    let match: RegExpMatchArray | null;
    if (rest[0] === "#") {
      push("comment", rest);
      break;
    }
    if ((match = rest.match(/^("""|''')/))) {
      const end = rest.indexOf(match[1], 3);
      if (end < 0) {
        push("string", rest);
        open = match[1];
        break;
      }
      push("string", rest.slice(0, end + 3));
      at += end + 3;
      continue;
    }
    if ((match = rest.match(/^"(?:[^"\\]|\\.)*"?|^'(?:[^'\\]|\\.)*'?/))) {
      push("string", match[0]);
      at += match[0].length;
      continue;
    }
    if ((match = rest.match(/^\d[\d_.]*(?:e[+-]?\d+)?/i))) {
      push("number", match[0]);
      at += match[0].length;
      continue;
    }
    if ((match = rest.match(/^[A-Za-z_]\w*/))) {
      const word = match[0],
        next = rest.slice(word.length).match(/^\s*\(/);
      push(KEYWORDS.has(word) ? "keyword" : CONSTANTS.has(word) ? "constant" : next ? "call" : "name", word);
      at += word.length;
      continue;
    }
    if ((match = rest.match(/^\s+/))) {
      push("space", match[0]);
      at += match[0].length;
      continue;
    }
    push("punctuation", rest[0]);
    at += 1;
  }
  return {runs: out, open};
}
// A sheet's lines and their runs, read once for each sheet kept.
const read = new WeakMap<Sheet, {text: string; runs: Run[]}[]>();
function tokenized(sheet: Sheet) {
  let lines = read.get(sheet);
  if (!lines) {
    let open: string | null = null;
    lines = sheet.text
      .replace(/\n$/, "")
      .split("\n")
      .map(text => {
        const one = tokens(text, open);
        open = one.open;
        return {text, runs: one.runs};
      });
    read.set(sheet, lines);
  }
  return lines;
}

// The sheet of a module, where the build kept one.
function sheetOf(ctx: Pick<Context, "scope" | "sources"> & Reads, path = ctx.scope): Sheet | null {
  const type = ctx.merged.instances.get(path)?.type;
  return type ? ctx.sources[type] || null : null;
}
const available = (ctx: Pick<Context, "scope" | "sources"> & Reads, path: string) => !!sheetOf(ctx, path);
// The layout sheet beside a schematic, where the build kept one.
const layoutOf = (ctx: Pick<Context, "sources">, sheet: Sheet | null | undefined): Sheet | null =>
  (sheet?.layout && ctx.sources[sheet.layout]) || null;
// The parts of the module each line of its layout sheet names: those
// whose name there leads to the lines of the schematic that make them,
// after any it makes itself, by line.
function namedBy(sheet: Sheet, layout: Sheet): Map<number, string[]> {
  const out = new Map<number, string[]>();
  const add = (line: number, name: string) => {
    const here = out.get(line) || [];
    if (!here.includes(name)) out.set(line, [...here, name]);
  };
  for (const one of layout.writes || []) add(one.from, one.name);
  for (const [line, , , file, at] of layout.names || []) {
    if (file !== sheet.file) continue;
    for (const one of sheet.writes || []) if (at >= one.from && at <= one.to) add(line, one.name);
  }
  return out;
}
const stateOf = (ctx: Pick<SourceContext, "scope" | "reportState">) => ctx.reportState(ctx.scope, "source");
// A toolbar visit starts on the file for the visible drawing. A direct
// jump from a part or comment still opens the exact file and line it names.
export function toggle(ctx: Context) {
  if (ctx.view === "source") {
    ctx.setView(offered(ctx.lastDrawing) ? ctx.lastDrawing : "schematic");
    return;
  }
  const own = sheetOf(ctx);
  if (!own) return;
  const file = ctx.view === "layout" && layoutOf(ctx, own) ? own.layout : null;
  const state = stateOf(ctx);
  if (state.file !== file) Object.assign(state, {file, lines: null, back: [], top: 0, left: 0});
  ctx.setView("source");
}
// The file shown: one a name led to, or else the open module's sheet.
function shown(ctx: SourceContext) {
  const file = stateOf(ctx).file;
  return (file && ctx.sources[file]) || sheetOf(ctx);
}
/** A name that leads somewhere: the columns it spans on its line, and the
 * file and the place there it is defined. */
interface Lead {
  from: number;
  to: number;
  file: string;
  line: number;
  column: number;
}
// Follow a name to where it is defined, remembering where it was read.
function follow(ctx: SourceContext, to: Lead) {
  const state = stateOf(ctx),
    own = sheetOf(ctx);
  state.back.push({file: state.file, lines: state.lines, top: $("report").scrollTop});
  state.file = to.file === own?.file ? null : to.file;
  state.lines = {from: to.line, to: to.line, anchor: to.line, column: to.column};
  state.reveal = true;
  ctx.redraw();
}
function back(ctx: SourceContext) {
  const state = stateOf(ctx),
    was = state.back.pop();
  if (!was) return;
  Object.assign(state, {file: was.file, lines: was.lines, top: was.top, reveal: false});
  ctx.redraw();
}
// The editor `pf watch` opens a file in, where it knows one.
let editor: {name: string} | null = null;
// Ctrl held marks the names that lead somewhere, as an editor does, and
// Alt+Left goes back.
let currentCtx: SourceContext | null = null;
const holding = (event: KeyboardEvent) => $("report").toggleAttribute("data-following", event.ctrlKey || event.metaKey);
// The page the + is being dragged on, to comment on the lines when let go.
let dragCtx: SourceContext | null = null;
function start(ctx: Pick<SourceContext, "view" | "redraw">) {
  document.addEventListener("pointerup", () => {
    const drag = S.sourceDrag.value;
    if (!drag || !dragCtx) return;
    S.sourceDrag.value = null;
    writeUnder(dragCtx, drag.file, Math.min(drag.from, drag.to), Math.max(drag.from, drag.to));
  });
  document.addEventListener("keydown", event => {
    holding(event);
    if (
      event.key === "ArrowLeft" &&
      event.altKey &&
      currentCtx?.view === "source" &&
      !(event.target as Element | null)?.matches?.("input,select,textarea")
    ) {
      event.preventDefault();
      back(currentCtx);
    }
  });
  document.addEventListener("keyup", holding);
  window.addEventListener("blur", () => $("report").removeAttribute("data-following"));
  if (!location.protocol.startsWith("http")) return;
  fetch("editor", {cache: "no-store"})
    .then(r => (r.ok ? r.json() : null))
    .then((found: {name: string} | null) => {
      editor = found;
      if (editor && ctx.view === "source") ctx.redraw();
    })
    .catch(() => {});
}
// Each time the view is drawn: what Source said before is of a view gone.
let draws = 0;
async function openInEditor(file: string, line: number, column: number) {
  const at = draws;
  let said: string;
  try {
    const response = await fetch("editor", {
      method: "POST",
      headers: {"Content-Type": "application/json"},
      body: JSON.stringify({file, line, column}),
    });
    said = response.ok ? `Opened ${file}:${line} in ${editor?.name}` : (await response.json()).error;
  } catch (error) {
    said = (error as Error).message;
  }
  if (at === draws) S.sourceSaid.value = said;
}
// The column, from 1, of the character under a point in a line's code.
function columnAt(body: HTMLElement, event: MouseEvent) {
  const caret = document.caretPositionFromPoint?.(event.clientX, event.clientY);
  const range = document.createRange();
  range.setStart(body, 0);
  if (caret) range.setEnd(caret.offsetNode, caret.offset);
  else {
    const at = document.caretRangeFromPoint?.(event.clientX, event.clientY);
    if (!at || !body.contains(at.startContainer)) return 1;
    range.setEnd(at.startContainer, at.startOffset);
  }
  return range.toString().length + 1;
}
// A comment being written under lines: open the box under them, keeping
// what is typed in it across redraws.
function writeUnder(ctx: SourceContext, file: string, from: number, to: number) {
  const state = stateOf(ctx);
  state.lines = {from, to, anchor: from};
  const sheet = shown(ctx);
  if (Workspace.host() && sheet) {
    PFComments.compose(PFComments.lines(ctx.scope, file, sheet.text, from, to));
    ctx.redraw();
    return;
  }
  state.composing = {file, from, to, draft: state.composing?.draft || "", focus: true};
  ctx.redraw();
}
/** C comments on the selected lines. */
function comment(ctx: SourceContext) {
  const picked = stateOf(ctx).lines,
    sheet = shown(ctx);
  if (!picked || !sheet) return false;
  writeUnder(ctx, sheet.file, picked.from, picked.to);
  return true;
}
// The + dragged over lines picks them as it goes, and opens the box under
// them where it is let go.
function dragTo(row: HTMLElement | null | undefined) {
  const drag = S.sourceDrag.value;
  if (!drag || !row?.dataset.line) return;
  const to = Number(row.dataset.line);
  if (to !== drag.to) S.sourceDrag.value = {...drag, to};
}
const span = (from: number, to: number) => (from === to ? `line ${from}` : `lines ${from}-${to}`);

/** Everything the sheet is drawn from, read from the page once a draw. */
interface Drawn {
  ctx: SourceContext;
  sheet: Sheet;
  state: S.SourceState;
  /** The file Back returns to, where a name was followed here. */
  backTo: string | null;
  commenting: boolean;
  /** What is said about each line a comment is about. */
  said: Map<number, string[]>;
  /** The comments under the last line each is about. */
  under: Map<number, Comment[]>;
  /** The names on each line that lead somewhere. */
  leads: Map<number, Lead[]>;
  /** The instances each line starts to make, by the line they start on; in
   * a layout sheet, those each line makes or names. */
  writes: Map<number, string[]>;
  /** The schematic and its layout sheet, where the scope has both and one
   * of them is shown. */
  pair: [Sheet, Sheet] | null;
  /** Whether a line is about the part selected in the open module. */
  about: (n: number) => boolean;
  composing: NonNullable<S.SourceState["composing"]> | null;
}

// The head: the file, how long it is, and what can be done from here.
function SourceHead({ctx, sheet, state, backTo, pair}: Drawn) {
  const picked = state.lines,
    n = tokenized(sheet).length;
  return (
    <div class="report-controls source-head">
      {backTo === null ? null : (
        <Icon name="back" label={`Back to ${backTo} (Alt+Left)`} class="source-back" onClick={() => back(ctx)} />
      )}
      {pair ? (
        // The schematic and its layout sheet side by side, the one shown pressed.
        pair.map((one, n) => (
          <button
            key={one.file}
            type="button"
            class={one === sheet ? "source-file" : "source-tab"}
            aria-pressed={one === sheet}
            onClick={() => {
              if (one === sheet) return;
              Object.assign(state, {file: n === 0 ? null : one.file, lines: null, top: 0, left: 0});
              ctx.redraw();
            }}
          >
            {one.file}
          </button>
        ))
      ) : (
        <span class="source-file">{sheet.file}</span>
      )}
      <span class="source-count">{`${n} ${n === 1 ? "line" : "lines"}`}</span>
      {editor ? (
        <Icon
          name="editor"
          label={`Open ${sheet.file} at line ${picked?.from || 1} in ${editor.name} (Alt-click a line)`}
          class="source-editor"
          onClick={() => openInEditor(sheet.file, picked?.from || 1, 1)}
        />
      ) : null}
      <span class="source-status">{S.sourceSaid.value}</span>
    </div>
  );
}

// One line: the + that comments on it, its number, and its code, each name
// that leads somewhere marked, ending in what it makes.
function SourceLine({drawn, n, picked}: {drawn: Drawn; n: number; picked: boolean}) {
  const {ctx, sheet, state, commenting} = drawn,
    {text, runs} = tokenized(sheet)[n - 1],
    said = drawn.said.get(n),
    here = drawn.leads.get(n) || [],
    made = drawn.writes.get(n) || [];
  let column = 0;
  return (
    // biome-ignore lint/a11y: the sheet is an ARIA table of lines and threads, laid out by the stylesheet as rows of a flow of text
    <div
      class={`source-line${picked ? " picked" : ""}${drawn.about(n) ? " about" : ""}${said ? " commented" : ""}`}
      role="row"
      data-line={String(n)}
    >
      {commenting ? (
        // The + beside the number: a comment on this line, or, dragged, on
        // the lines it is dragged over.
        <button
          class="icon source-add"
          type="button"
          aria-label={`Comment on line ${n} (drag for more)`}
          title={`Comment on line ${n} (drag for more)`}
          onClick={event => {
            if (event.detail === 0) writeUnder(ctx, sheet.file, n, n);
          }}
          onPointerDown={event => {
            if (event.button !== 0) return;
            event.preventDefault();
            dragCtx = ctx;
            S.sourceDrag.value = {file: sheet.file, from: n, to: n};
          }}
        >
          <Picture name="plus" />
        </button>
      ) : null}
      <span
        class={commenting ? "source-number pickable" : "source-number"}
        aria-hidden="true"
        title={said?.join("\n\n")}
        onClick={
          commenting
            ? event => {
                const from = event.shiftKey && state.lines ? state.lines.anchor : n;
                state.lines = {from: Math.min(from, n), to: Math.max(from, n), anchor: from};
                ctx.redraw();
              }
            : undefined
        }
      >
        {String(n)}
      </span>
      {/* biome-ignore lint/a11y/useKeyWithClickEvents: Alt-click opens the editor; the keyboard has the head's editor button */}
      <code
        onClick={
          editor
            ? event => {
                if (!event.altKey || event.ctrlKey || event.metaKey) return;
                event.preventDefault();
                openInEditor(sheet.file, n, Math.min(columnAt(event.currentTarget, event), text.length + 1));
              }
            : undefined
        }
      >
        {runs.map(run => {
          const at = column,
            to = here.find(one => one.from === at && one.to === at + run.text.length);
          column += run.text.length;
          if (to)
            return (
              // biome-ignore lint/a11y: Ctrl-click follows a name as in an editor; Back and the keyboard read on
              <span
                class={`source-name ${run.kind === "name" ? "" : `tok-${run.kind}`}`}
                title={`${to.file}:${to.line} (Ctrl-click)`}
                data-to={`${to.file}:${to.line}`}
                onClick={event => {
                  if (!event.ctrlKey && !event.metaKey) return;
                  event.preventDefault();
                  follow(ctx, to);
                }}
              >
                {run.text}
              </span>
            );
          return run.kind === "space" || run.kind === "punctuation" || run.kind === "name" ? (
            run.text
          ) : (
            <span class={`tok-${run.kind}`}>{run.text}</span>
          );
        })}
        {made.length ? (
          // A loop makes several on one line: the first few are named, and
          // the count says how many more.
          <span class="source-writes">
            {made.slice(0, 4).map(name => {
              const path =
                [...ctx.merged.instances].find(
                  ([id, part]) => part.aspects?.["pf.sheet"] === ctx.scope && id.endsWith(`/${name}`),
                )?.[0] ?? `${ctx.scope}/${name}`;
              return (
                <button
                  class="link source-instance"
                  type="button"
                  data-instance={path}
                  title={`Show ${name} in the drawing`}
                  onClick={() => showInDrawing(ctx, path)}
                >
                  {name}
                </button>
              );
            })}
            {made.length > 4 ? <span class="source-more">{`+${made.length - 4}`}</span> : null}
          </span>
        ) : null}
      </code>
    </div>
  );
}

// A comment shown under the lines it is about, as on a pull request.
function Thread({comment}: {comment: Comment}) {
  const on = comment.on.kind === "lines" ? comment.on : null;
  return (
    // biome-ignore lint/a11y: the sheet is an ARIA table of lines and threads, laid out by the stylesheet as rows of a flow of text
    <div class="source-thread" role="row" data-comment={String(comment.id)} data-state={comment.state}>
      {/* biome-ignore lint/a11y/useSemanticElements: a cell of the sheet's ARIA table of div rows */}
      <div class="source-card" role="cell">
        <div class="source-thread-head">
          <span>{on && (on.from === on.to ? `Line ${on.from}` : `Lines ${on.from}-${on.to}`)}</span>
          <span class="comment-state">{comment.state}</span>
        </div>
        <p class="comment-text">{comment.text}</p>
        <PFComments.CommentActions comment={comment} />
      </div>
    </div>
  );
}

// The box a comment is written in, under the lines it is about. Ctrl+Enter
// keeps it, and with T3 Code starts a thread on it; Esc puts it away.
function Writer({drawn}: {drawn: Drawn}) {
  const {ctx, sheet, state} = drawn,
    composing = drawn.composing!,
    {from, to} = composing,
    lines = span(from, to),
    t3 = PFComments.t3();
  const close = () => {
    state.composing = null;
    ctx.redraw();
  };
  const save = async (start: boolean) => {
    const said = composing.draft.trim();
    if (!said) {
      S.writerSaid.value = "Write something first.";
      return;
    }
    S.writerSaid.value = start ? "Starting…" : "Saving…";
    try {
      await PFComments.post(PFComments.lines(ctx.scope, sheet.file, sheet.text, from, to), said, start);
      state.composing = null;
      state.lines = null;
      ctx.redraw();
    } catch (error) {
      S.writerSaid.value = String((error as Error)?.message || error);
    }
  };
  return (
    // biome-ignore lint/a11y: the sheet is an ARIA table of lines and threads, laid out by the stylesheet as rows of a flow of text
    <div class="source-thread writing" role="row">
      {/* biome-ignore lint/a11y/useSemanticElements: a cell of the sheet's ARIA table of div rows */}
      <div class="source-card" role="cell">
        <div class="source-thread-head">{`Comment on ${lines}`}</div>
        <textarea
          class="source-write"
          rows={4}
          placeholder="What should change, or what do you want to know?"
          aria-label={`Comment on ${lines}`}
          value={composing.draft}
          onInput={event => {
            composing.draft = event.currentTarget.value;
          }}
          onKeyDown={event => {
            if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) {
              event.preventDefault();
              save(t3);
            }
            if (event.key === "Escape") {
              event.preventDefault();
              event.stopPropagation();
              close();
            }
          }}
        />
        <div class="source-write-foot">
          <span class="source-write-status" role="status">
            {S.writerSaid.value}
          </span>
          <button class="comment-action" type="button" onClick={close}>
            Cancel
          </button>
          <button class="comment-action" type="button" onClick={() => save(false)}>
            Comment
          </button>
          {t3 ? (
            <button
              class="comment-action primary"
              type="button"
              title="Keep it, and start a T3 Code thread on it (Ctrl+Enter)"
              onClick={() => save(true)}
            >
              Comment and start in T3
            </button>
          ) : null}
        </div>
      </div>
    </div>
  );
}

// The sheet line by line, each comment under its lines and the box being
// written in under its own. A + being dragged picks the lines it passes.
function SourceLines(drawn: Drawn) {
  const {sheet, state} = drawn,
    drag = S.sourceDrag.value;
  const picked = drag ? {from: Math.min(drag.from, drag.to), to: Math.max(drag.from, drag.to)} : state.lines;
  const rows: VNode[] = [];
  for (let n = 1; n <= tokenized(sheet).length; n++) {
    rows.push(
      <SourceLine key={`line-${n}`} drawn={drawn} n={n} picked={!!picked && n >= picked.from && n <= picked.to} />,
    );
    for (const one of drawn.under.get(n) || []) rows.push(<Thread key={`comment-${one.id}`} comment={one} />);
    if (drawn.composing?.to === n) rows.push(<Writer key="writing" drawn={drawn} />);
  }
  return (
    // biome-ignore lint/a11y: the sheet is an ARIA table of lines and threads, laid out by the stylesheet as rows of a flow of text
    <div
      class="source"
      role="table"
      aria-label={sheet.file}
      onPointerOver={event => dragTo((event.target as Element).closest?.<HTMLElement>(".source-line"))}
    >
      {rows}
    </div>
  );
}

// The node the view last drew first in the report: while it is still there,
// the view is drawn again over what it drew; once another view has drawn
// there, it starts afresh.
let drawnFirst: ChildNode | null = null;
function render(ctx: SourceContext, ticket: number) {
  currentCtx = ctx;
  draws++;
  S.sourceSaid.value = "";
  S.writerSaid.value = "";
  const host = $("report"),
    own = sheetOf(ctx),
    sheet = shown(ctx);
  host.setAttribute("aria-label", `Source of ${ctx.scope}`);
  if (!drawnFirst || host.firstChild !== drawnFirst) {
    draw(null, host);
    host.replaceChildren();
  }
  if (!sheet) {
    draw(<p class="report-empty">This build kept no source for this sheet.</p>, host);
    drawnFirst = host.firstChild;
    ctx.finish(ticket, {provider: "source", availability: "missing"});
    return;
  }
  const state = stateOf(ctx),
    picked = state.lines,
    commenting = PFComments.available();
  const was = state.back.at(-1);
  const writes = new Map<number, string[]>();
  for (const one of sheet === own ? sheet.writes || [] : [])
    writes.set(one.from, [...(writes.get(one.from) || []), one.name]);
  const layout = layoutOf(ctx, own);
  if (own && layout && sheet === layout) for (const [line, names] of namedBy(own, layout)) writes.set(line, names);
  // The part selected in the open module, whose lines are marked.
  const chosen = ctx.selected;
  const selected =
    chosen?.kind === "instances" &&
    (chosen.id.startsWith(`${ctx.scope}/`) || ctx.merged.instances.get(chosen.id)?.aspects?.["pf.sheet"] === ctx.scope)
      ? chosen.id.split("/").at(-1)
      : null;
  const about = (n: number) => {
    if (!selected) return false;
    if (sheet === own) return (own.writes || []).some(one => one.name === selected && n >= one.from && n <= one.to);
    return !!writes.get(n)?.includes(selected);
  };
  const leads = new Map<number, Lead[]>();
  for (const [line, from, to, file, at, column] of sheet.names || [])
    leads.set(line, [...(leads.get(line) || []), {from, to, file, line: at, column}]);
  const said = new Map<number, string[]>(),
    under = new Map<number, Comment[]>();
  for (const one of commenting ? PFComments.onLines(sheet.file) : []) {
    for (let n = one.on.from; n <= one.on.to; n++) said.set(n, [...(said.get(n) || []), one.text]);
    under.set(one.on.to, [...(under.get(one.on.to) || []), one]);
  }
  const drawn: Drawn = {
    ctx,
    sheet,
    state,
    backTo: was ? (was.file && ctx.sources[was.file]?.file) || own?.file || "" : null,
    commenting,
    said,
    under,
    leads,
    writes,
    pair: own && layout && (sheet === own || sheet === layout) ? [own, layout] : null,
    about,
    composing: commenting && state.composing?.file === sheet.file ? state.composing : null,
  };
  draw(
    <>
      <SourceHead {...drawn} />
      <SourceLines {...drawn} />
    </>,
    host,
  );
  drawnFirst = host.firstChild;
  host.scrollTo(state.left, state.top);
  // A comment, a part or a name followed brings its lines into view.
  if (state.reveal && picked) {
    state.reveal = false;
    host.querySelector(`.source [data-line="${picked.from}"]`)?.scrollIntoView({block: "center"});
  }
  // Focus goes to the box where it was just opened.
  const composing = drawn.composing;
  if (composing?.focus)
    requestAnimationFrame(() => {
      const text = host.querySelector<HTMLTextAreaElement>(".source-write");
      if (!text || !composing.focus) return;
      text.focus();
      text.closest(".source-thread")?.scrollIntoView({block: "nearest"});
      composing.focus = false;
    });
  ctx.finish(ticket, {
    provider: "source",
    availability: "ready",
    file: sheet.file,
    lines: String(tokenized(sheet).length),
  });
}

/** Where an instance is written: the lines of the sheet of the module it
 * is in that make it. */
function writtenAt(ctx: Context, path: string) {
  const record = ctx.merged.instances.get(path);
  const scope = author(record);
  if (!scope) return null;
  const sheet = sheetOf(ctx, scope),
    name = path.split("/").at(-1);
  for (const one of [sheet, layoutOf(ctx, sheet)]) {
    const at = one?.writes?.find(written => written.name === name);
    if (one && at) return {scope, file: one.file, from: at.from, to: at.to};
  }
  return null;
}
/** Where an instance its schematic makes is built: the first line of the
 * layout sheet of the module it is in that names it. */
function builtAt(ctx: Context, path: string) {
  const record = ctx.merged.instances.get(path);
  if (!record?.parent) return null;
  const sheet = sheetOf(ctx, record.parent),
    layout = layoutOf(ctx, sheet),
    name = path.slice(record.parent.length + 1);
  if (!sheet || !layout || layout.writes?.some(one => one.name === name)) return null;
  const lines = [...namedBy(sheet, layout)].filter(([, names]) => names.includes(name)).map(([line]) => line);
  if (!lines.length) return null;
  const first = Math.min(...lines);
  return {scope: record.parent, file: layout.file, from: first, to: first};
}
/** Open lines of `at.file`, or of the sheet of the module at `at.scope`,
 * picked and in view, with the module open and `path` still selected
 * where one is given. */
function show(
  ctx: Context,
  at: {scope: string; file?: string | null; from: number; to: number},
  path: string | null = null,
) {
  if (at.scope !== ctx.scope) ctx.enter(at.scope);
  // Selected first: the sheet is drawn once more, last, to bring the lines
  // into view, and no redraw after it puts back where it was scrolled.
  if (path) ctx.select("instances", path);
  const own = sheetOf(ctx, at.scope);
  Object.assign(ctx.reportState(at.scope, "source"), {
    lines: {from: at.from, to: at.to, anchor: at.from},
    file: at.file && at.file !== own?.file && ctx.sources[at.file] ? at.file : null,
    back: [],
    reveal: true,
  });
  if (ctx.view !== "source") ctx.setView("source");
  else ctx.redraw();
}
// Back to the drawing last shown, with the instance selected.
function showInDrawing(ctx: SourceContext, path: string) {
  if (!ctx.setView || !ctx.lastDrawing) return;
  ctx.setView(ctx.lastDrawing);
  ctx.pick("instances", path);
}
/** The sidebar's head opens where what it names is written: the instance
 * selected, or with nothing selected the open module, which looks the same
 * from inside as selected from its parent. */
function SourceAction() {
  const ctx = context;
  const path = ctx.selected.kind === "instances" ? ctx.selected.id : ctx.selected.kind === "none" ? ctx.scope : null;
  const at = path && writtenAt(ctx, path);
  if (!path || !at) return null;
  const built = builtAt(ctx, path);
  return (
    <>
      <Icon
        name="code"
        label={`Where it is written: ${at.file}:${at.from} (Ctrl-click it in a drawing)`}
        class="identity-source"
        onClick={() => show(ctx, at, path)}
      />
      {built ? (
        <Icon
          name="layout"
          label={`Where it is built: ${built.file}:${built.from}`}
          class="identity-layout"
          onClick={() => show(ctx, built, path)}
        />
      ) : null}
    </>
  );
}
/** The lines picked in the sheet open now, as what a comment is about. */
function pickedOn(ctx: SourceContext) {
  const sheet = shown(ctx),
    picked = stateOf(ctx).lines;
  return sheet && picked ? PFComments.lines(ctx.scope, sheet.file, sheet.text, picked.from, picked.to) : null;
}

export {start, render, available, tokens, pickedOn as picked, comment, writtenAt, builtAt, show, SourceAction};
