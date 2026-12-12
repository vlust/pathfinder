/* Comments: what the reader says about the design, and the sessions that
 * work on it.
 *
 * A comment is about one thing: what is selected (a part, a module, a net, a
 * conductor, a section of a harness, mounting hardware), the sheet that is
 * open when nothing is, or lines of a sheet picked in Source. It names that
 * thing the way the build does, so it still finds it after the sheets change.
 *
 * Lines are commented on where they are read, as on a pull request: Source
 * writes the comment under the lines and shows each one there, and this
 * module keeps it, as it keeps a comment written in the dialog.
 *
 * Only `pf watch` keeps comments: a page opened from a file, or from the
 * published site, offers none of this. From a comment the reader starts a
 * session that works on it: a T3 Code thread, where `pf watch --t3` allows
 * it, or a command copied to start any agent from a terminal. Either way the
 * session is handed the same prompt, written by the server from the comments.
 */
import {effect, signal} from "@preact/signals";
import {render} from "preact";
import {type Context, ctx as shared} from "./context.ts";
import type {Comment, CommentTarget, SessionVia} from "./design.gen.ts";
import {define, dialogById, type OpenChange} from "./dialogs.ts";
import * as PF from "./model.ts";
import {Icon} from "./pictures.tsx";
import * as PFSource from "./source.tsx";
import "./elements.ts";
import * as S from "./state.ts";
import {localName} from "./ui.ts";
import * as Workspace from "./workspace/viewer.ts";

let ctx: Context = shared;
// What the server holds is S.served; this is it as last read, to tell a
// change from the same answer again.
let fingerprint = "";
const url = (path: string) => new URL(path, location.href);
const message = (error: unknown) => String((error as Error)?.message || error);

// --- The server --------------------------------------------------------------
// What each call answers is the server's to say; a caller names it.
async function call<T = unknown>(method: string, path: string, body?: unknown): Promise<T> {
  const response = await fetch(url(path), {
    method,
    cache: "no-store",
    headers: body ? {"Content-Type": "application/json"} : {},
    body: body ? JSON.stringify(body) : undefined,
  });
  // The server answers in JSON, a refusal as `{error}`.
  const answer = await response.json().catch(() => ({}));
  if (!response.ok) throw new Error(answer.error || `HTTP ${response.status}`);
  return answer as T;
}
async function refresh() {
  let next: S.Served;
  try {
    const response = await fetch(url("comments"), {cache: "no-store"});
    // A static server, or a page opened from the site: nothing keeps comments.
    if (response.status === 404) {
      S.served.value = null;
      S.commentsOpen.value = false;
      return false;
    }
    if (!response.ok) return true;
    // What `pf watch` keeps, as it sends it; checked for its version below.
    next = await response.json();
    if (next.version !== 1 || !Array.isArray(next.comments)) return true;
  } catch (_) {
    return true; /* The server is restarting: ask again. */
  }
  const said = JSON.stringify(next);
  if (said === fingerprint) return true;
  fingerprint = said;
  S.served.value = next;
  const kept = new Set([...S.checkedComments.value].filter(id => open().some(one => one.id === id)));
  if (kept.size !== S.checkedComments.value.size) S.checkedComments.value = kept;
  ctx.redetail();
  if (ctx.view === "source") ctx.redraw();
  return true;
}
const available = () => !!S.served.value;
const comments = () => S.served.value?.comments || [];
// A comment still waiting on someone: not yet given to a session, or
// given and not yet said to be dealt with.
const open = () => comments().filter(one => one.state !== "resolved");
const t3 = () => !!S.served.value?.sessions?.t3;

// --- What a comment is about -------------------------------------------------
// The sheet a module's contents are written in, where the build kept it.
const sheetOf = (path: string | null | undefined) => {
  const type = path ? ctx.merged.instances.get(path)?.type : undefined;
  return type ? ctx.sources[type]?.file : undefined;
};
function instance(path: string, own: boolean): CommentTarget {
  // A module that is the open sheet is written in its own sheet; anything
  // selected on a sheet is written in the sheet of the module it is in.
  const sheet = own ? sheetOf(path) : sheetOf(ctx.merged.instances.get(path)?.parent);
  return {kind: "instance", path, ...(sheet ? {sheet} : {})};
}
// What is selected, or the open sheet when nothing is.
function anchor(): CommentTarget {
  const selected = ctx.selected;
  switch (selected.kind) {
    case "none":
      return instance(ctx.scope, true);
    case "instances":
      return instance(selected.id, false);
    case "nets":
      return {kind: "net", id: selected.id, label: ctx.netLabel(selected.id)};
    case "connections":
      return {kind: "connection", id: selected.id, label: PF.connectionLabel(ctx.merged, selected.id)};
    case "section":
      return {kind: "section", harness: selected.scope, id: selected.id};
    case "mounting": {
      // The panel selects mounting hardware with the words it is named by.
      return {kind: "mounting", scope: selected.scope, id: selected.id, what: selected.what};
    }
    default:
      return instance(ctx.selectionPath() || ctx.scope, false);
  }
}
/** Lines of the sheet the module at `scope` was built from, with their text. */
function lines(scope: string, file: string, text: string, from: number, to: number): CommentTarget {
  const quote = text
    .replace(/\n$/, "")
    .split("\n")
    .slice(from - 1, to)
    .join("\n");
  return {kind: "lines", scope, file, from, to, quote};
}
/** What a comment is about, in words. */
function label(on: CommentTarget): string {
  switch (on.kind) {
    case "instance":
      return on.path;
    case "net":
    case "connection":
      return on.label;
    case "section":
      return `${localName(on.harness)} section ${on.id}`;
    case "mounting":
      return on.what;
    case "lines":
      return on.from === on.to ? `${on.file}:${on.from}` : `${on.file}:${on.from}-${on.to}`;
  }
}
// Two comments are about the same thing when they name it the same way.
function key(on: CommentTarget) {
  switch (on.kind) {
    case "lines":
      return `lines|${on.file}|${on.from}|${on.to}`;
    case "instance":
      return `instance|${on.path}`;
    case "section":
      return `section|${on.harness}|${on.id}`;
    case "mounting":
      return `mounting|${on.scope}|${on.id}`;
    default:
      return `${on.kind}|${on.id}`;
  }
}
// Whether what a comment names is in the build shown: a thing removed
// since cannot be shown, and the comment says so.
function present(on: CommentTarget) {
  const idx = ctx.merged;
  switch (on.kind) {
    case "instance":
      return idx.instances.has(on.path);
    case "net":
      return idx.nets.has(on.id);
    case "connection":
      return idx.connections.has(on.id);
    case "section":
      return idx.instances.has(on.harness);
    case "mounting":
      return idx.instances.has(on.scope);
    case "lines":
      return idx.instances.has(on.scope) && !!ctx.sources[on.file];
  }
}
// Show the thing a comment is about, where it is drawn.
function reveal(on: CommentTarget) {
  const idx = ctx.merged;
  if (!present(on)) return;
  if (on.kind === "instance") {
    const record = idx.instances.get(on.path)!;
    if (record.kind === "module") {
      ctx.enter(on.path);
      return;
    }
    if (record.parent && record.parent !== ctx.scope) ctx.enter(record.parent);
    ctx.pick("instances", on.path);
  } else if (on.kind === "net" || on.kind === "connection") {
    const owner = (on.kind === "net" ? idx.nets : idx.connections).get(on.id)?.owner;
    if (owner && owner !== ctx.scope && idx.instances.has(owner)) ctx.enter(owner);
    ctx.select(on.kind === "net" ? "nets" : "connections", on.id, on.kind === "net" ? on.id : null);
  } else if (on.kind === "section") {
    if (on.harness !== ctx.scope) ctx.enter(on.harness);
    ctx.setView("layout");
    ctx.selectSection(on.harness, on.id);
  } else if (on.kind === "mounting") {
    if (on.scope !== ctx.scope) ctx.enter(on.scope);
    ctx.setView("layout");
  } else if (on.kind === "lines") {
    PFSource.show(ctx, on);
  }
}
/** The comments on lines of a sheet, for Source to mark. */
const onLines = (file: string) =>
  open().filter(
    (one): one is Comment & {on: Extract<CommentTarget, {kind: "lines"}>} =>
      one.on.kind === "lines" && one.on.file === file,
  );

// --- Writing one -------------------------------------------------------------
const saving = signal(false);
// Saving and sending are separate requests. If sending fails, retry the same
// saved comment instead of creating another copy of it.
const saved = signal<Comment | null>(null);
function compose(on: CommentTarget | null) {
  if (!S.served.value || !on || saving.value) return;
  saved.value = null;
  S.composerText.value = "";
  S.composerSaid.value = "";
  S.composing.value = on;
}
async function save(start: boolean) {
  const on = S.composing.value;
  if (!on || saving.value) return;
  const text = S.composerText.value.trim();
  if (!text) {
    S.composerSaid.value = "Write something first.";
    return;
  }
  const host = Workspace.host();
  saving.value = true;
  S.composerSaid.value = "";
  let sent = false;
  try {
    if (!saved.value) saved.value = await call<Comment>("POST", "comments", {text, on});
    if (start) {
      await session("t3", [saved.value.id]);
      sent = true;
    }
    S.composing.value = null;
    if (start && !host) S.commentsOpen.value = true;
  } catch (error) {
    S.composerSaid.value = (saved.value ? "Saved, but sending failed. " : "") + message(error);
  } finally {
    if (saved.value) {
      host?.commentsChanged(Workspace.designOf(location), sent);
      await refresh();
    }
    saving.value = false;
  }
}
// The composer: what the comment is about, the comment, and what can be
// done with it. Ctrl+Enter saves: with T3 Code it also starts the thread,
// the one gesture from a comment to a session working on it. Cancel closes
// it, as Escape does.
function Composer() {
  const workspace = !!Workspace.host();
  const on = S.composing.value,
    about = on ? label(on) : "";
  return (
    <>
      <div class="trace-head" id="composer-head">
        Comment on{" "}
        <span id="composer-on" title={about}>
          {about}
        </span>
      </div>
      <ui-textarea
        onvaluechange={event => {
          S.composerText.value = event.detail.value;
        }}
      >
        <textarea
          id="composer-text"
          readOnly={saving.value || !!saved.value}
          rows={6}
          aria-label="Comment"
          placeholder="What should change, or what do you want to know?"
          value={S.composerText.value}
          onInput={event => {
            S.composerText.value = event.currentTarget.value;
          }}
          onKeyDown={event => {
            if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) {
              event.preventDefault();
              save(t3());
            }
          }}
        />
      </ui-textarea>
      <div class="comments-foot">
        <span id="composer-status" role="status">
          {S.composerSaid.value}
        </span>
        <pf-dialog-close>
          <button id="composer-cancel" type="button">
            Cancel
          </button>
        </pf-dialog-close>
        <button
          id="composer-save"
          disabled={saving.value}
          hidden={!!saved.value}
          type="button"
          data-agent-confirm="Saves this comment where pf watch keeps the design's comments"
          onClick={() => save(false)}
        >
          {workspace && t3() ? "Save for later" : "Save"}
        </button>
        <button
          id="composer-start"
          disabled={saving.value}
          class="primary"
          type="button"
          title={
            workspace
              ? "Send to this design’s chat (Ctrl+Enter)"
              : "Save, and start a T3 Code thread on it (Ctrl+Enter)"
          }
          data-agent-confirm="Saves this comment and sends it to T3 Code"
          hidden={!t3()}
          onClick={() => save(true)}
        >
          {saving.value ? "Saving…" : saved.value ? "Retry send" : workspace ? "Send" : "Save and start in T3"}
        </button>
      </div>
    </>
  );
}

/** Keep a comment written elsewhere, as Source does under its lines, and
 * start a T3 Code thread on it where `start` says so. */
async function post(on: CommentTarget, text: string, start: boolean) {
  const comment = await call<Comment>("POST", "comments", {text, on});
  if (start) await session("t3", [comment.id]);
  await refresh();
  return comment;
}

// --- Sessions ----------------------------------------------------------------
async function session(via: SessionVia, ids: number[]) {
  // The server's answer: a thread started, or a command to run.
  const answer = await call<{thread?: string; link?: string | null; command?: string}>("POST", "comments/sessions", {
    comments: ids,
    via,
  });
  if (via === "command") {
    const command = answer.command || "";
    let copied = true;
    try {
      await navigator.clipboard.writeText(command);
    } catch (_) {
      copied = false; /* The command is shown to copy by hand. */
    }
    S.lastSession.value = {via, command, copied};
  } else S.lastSession.value = {via, thread: answer.thread || "", link: answer.link};
  const left = new Set(S.checkedComments.value);
  for (const id of ids) left.delete(id);
  S.checkedComments.value = left;
  return answer;
}
// The comments a session button starts on: those checked, or else every
// open one not yet given to a session.
const chosen = () =>
  S.checkedComments.value.size
    ? [...S.checkedComments.value]
    : comments()
        .filter(one => one.state === "open")
        .map(one => one.id);
async function startChosen(via: SessionVia) {
  const ids = chosen();
  if (!ids.length) return;
  try {
    await session(via, ids);
    await refresh();
  } catch (error) {
    S.lastSession.value = {via: "error", error: message(error)};
  }
}

// --- Showing them ------------------------------------------------------------
/** What can be done with a comment: follow its thread, or start one, and
 * resolve or delete it. */
function CommentActions({comment}: {comment: Comment}) {
  if (Workspace.host())
    return (
      <button type="button" class="comment-action" onClick={toggle}>
        Open session
      </button>
    );
  const t3 = S.served.value?.sessions?.t3;
  const thread = comment.session?.via === "t3" ? comment.session : null;
  const resolved = comment.state === "resolved";
  return (
    <div class="comment-actions">
      {thread ? (
        <a
          class="comment-thread"
          href={thread.link || undefined}
          target={thread.link ? "_blank" : undefined}
          rel={thread.link ? "noopener noreferrer" : undefined}
          title={thread.thread}
        >
          T3 thread
        </a>
      ) : comment.session?.via === "command" ? (
        <span class="comment-thread">Command copied</span>
      ) : null}
      {!resolved && t3 && !thread ? (
        <button
          class="comment-action"
          type="button"
          data-agent-confirm="Starts a T3 Code thread working on this comment"
          onClick={async () => {
            try {
              await session("t3", [comment.id]);
            } catch (error) {
              S.lastSession.value = {via: "error", error: message(error)};
            }
            await refresh();
          }}
        >
          Start in T3
        </button>
      ) : null}
      <button
        class="comment-action"
        type="button"
        data-agent-confirm={resolved ? "Opens this comment again" : "Marks this comment resolved"}
        onClick={async () => {
          await call("POST", `comments/${comment.id}`, {
            state: resolved ? (comment.session ? "sent" : "open") : "resolved",
          });
          await refresh();
        }}
      >
        {resolved ? "Reopen" : "Resolve"}
      </button>
      <button
        class="comment-action"
        type="button"
        data-agent-confirm="Deletes this comment for good"
        onClick={async () => {
          await call("DELETE", `comments/${comment.id}`);
          await refresh();
        }}
      >
        Delete
      </button>
    </div>
  );
}
// One comment in the list: chosen or not for a session, what it is about,
// shown where it is drawn, its state, its text and what can be done with it.
function CommentRow({comment}: {comment: Comment}) {
  const checked = S.checkedComments.value,
    here = present(comment.on),
    about = label(comment.on);
  return (
    <li class="comment" data-comment={String(comment.id)} data-state={comment.state}>
      <input
        type="checkbox"
        checked={checked.has(comment.id)}
        disabled={comment.state === "resolved"}
        aria-label={`Choose comment ${comment.id}`}
        onChange={event => {
          const next = new Set(S.checkedComments.value);
          if (event.currentTarget.checked) next.add(comment.id);
          else next.delete(comment.id);
          S.checkedComments.value = next;
        }}
      />
      <button
        class="link comment-on"
        type="button"
        disabled={!here}
        title={here ? `Show ${about}` : "Not in this build"}
        onClick={() => reveal(comment.on)}
      >
        {about}
      </button>
      <span class="comment-state">{comment.state}</span>
      <p class="comment-text">{comment.text}</p>
      <CommentActions comment={comment} />
    </li>
  );
}
// What the session the list started last left to do or to follow.
function SessionStatus() {
  const last = S.lastSession.value;
  return (
    <div id="comments-status" role="status" hidden={!last}>
      {last?.via === "error" ? (
        <span class="comments-error">{last.error}</span>
      ) : last?.via === "t3" ? (
        <a
          href={last.link || undefined}
          target={last.link ? "_blank" : undefined}
          rel={last.link ? "noopener noreferrer" : undefined}
        >
          Started T3 thread {last.thread}
        </a>
      ) : last?.via === "command" ? (
        <>
          <span>{last.copied ? "Copied. Paste it in a terminal:" : "Copy this into a terminal:"}</span>
          <code class="comments-command">{last.command}</code>
        </>
      ) : null}
    </div>
  );
}
// The list, newest first: the open comments, or every one; and the two ways
// to start a session on those chosen.
function CommentsList() {
  const showAll = S.showResolved.value,
    sessions = S.served.value?.sessions;
  const shown = comments()
    .filter(one => showAll || one.state !== "resolved")
    .slice()
    .reverse();
  const n = chosen().length,
    what = S.checkedComments.value.size ? `${n} chosen` : `${n} open`;
  return (
    <>
      <div class="trace-head">
        <span id="comments-name">Comments</span>
        <button id="comments-filter" type="button" onClick={() => (S.showResolved.value = !showAll)}>
          {showAll ? "Open only" : "Show resolved"}
        </button>
        <pf-dialog-close>
          <button id="comments-close" type="button">
            Close
          </button>
        </pf-dialog-close>
      </div>
      <ul id="comments-list">
        {shown.map(comment => (
          <CommentRow key={comment.id} comment={comment} />
        ))}
        {shown.length ? null : <li class="comment-empty">{showAll ? "No comments yet." : "No open comments."}</li>}
      </ul>
      <SessionStatus />
      <div class="comments-foot">
        <button
          id="comments-t3"
          type="button"
          data-agent-confirm="Starts a T3 Code thread working on the chosen comments"
          hidden={!sessions?.t3}
          disabled={!n}
          title={
            sessions?.t3 === "worktree"
              ? "A new thread, in a new worktree"
              : "A new thread, in this folder: its edits rebuild here"
          }
          onClick={() => startChosen("t3")}
        >
          Start in T3 Code ({what})
        </button>
        <button
          id="comments-copy"
          type="button"
          data-agent-confirm="Copies a command that starts an agent on the chosen comments"
          disabled={!n}
          title={`A command that starts ${sessions?.agent || "an agent"} on these comments, from any terminal`}
          onClick={() => startChosen("command")}
        >
          Copy command ({what})
        </button>
      </div>
    </>
  );
}
/** Open the list, or put it away. A workspace keeps every design's
 * comments in its threads, beside the design, and opens those instead. */
function toggle() {
  const workspace = Workspace.host();
  if (workspace) {
    workspace.openThreads(Workspace.designOf(location));
    return;
  }
  if (S.commentsOpen.value) {
    S.commentsOpen.value = false;
    return;
  }
  S.lastSession.value = null;
  S.commentsOpen.value = true;
}

/** The sidebar's head offers a comment on what it shows. */
function CommentAction() {
  if (!S.served.value) return null;
  const on = anchor(),
    n = open().filter(one => key(one.on) === key(on)).length;
  const said = n ? ` (${n} open)` : "";
  return (
    <Icon
      name="comment"
      label={`Comment on ${label(on)}${said} (C)`}
      class="identity-comment"
      count={n ? String(n) : undefined}
      data-comments={String(n)}
      onClick={() => compose(anchor())}
    />
  );
}

function start(context: Context) {
  ctx = context;
  define();
  const list = dialogById("comments"),
    composer = dialogById("comment-composer");
  render(<CommentsList />, list);
  render(<Composer />, composer);
  // Each dialog is open while its signal says so. Escape, Close or Cancel
  // ask to close it, and the signal says so back; opening, the composer
  // puts the cursor in its text.
  effect(() => {
    list.open = S.commentsOpen.value && !!S.served.value;
  });
  effect(() => {
    composer.open = !!S.composing.value;
  });
  list.addEventListener("openchange", event => {
    S.commentsOpen.value = (event as OpenChange).detail.value;
  });
  composer.addEventListener("openchange", event => {
    if (!(event as OpenChange).detail.value) S.composing.value = null;
  });
  document.addEventListener("keydown", event => {
    // C comments on what is selected, or, under them, on the lines
    // picked in Source.
    if (
      event.key !== "c" ||
      event.ctrlKey ||
      event.metaKey ||
      event.altKey ||
      !S.served.value ||
      (event.target as Element | null)?.matches?.("input,select,textarea") ||
      composer.open
    )
      return;
    event.preventDefault();
    if (!(ctx.view === "source" && PFSource.comment(ctx))) compose(anchor());
  });
  if (location.protocol !== "http:" && location.protocol !== "https:") return;
  const poll = async () => {
    if (await refresh()) setTimeout(poll, 2000);
  };
  poll();
}

export {
  start,
  available,
  compose,
  post,
  CommentActions,
  t3,
  CommentAction,
  lines,
  label,
  onLines,
  open as stillOpen,
  toggle,
  reveal,
};
