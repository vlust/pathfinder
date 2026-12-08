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
// @ts-nocheck
import * as PF from "./model.ts";
import * as PFUI from "./ui.ts";
import * as PFSource from "./source.ts";
const {$, el, button, localName} = PFUI;
let ctx = null;
// What the server holds: every comment, and which sessions it can start.
// Null where nothing keeps comments.
let served = null,
  fingerprint = "";
let composing = null,
  showAll = false;
const checked = new Set();
const url = path => new URL(path, location.href);

// --- The server --------------------------------------------------------------
async function call(method, path, body) {
  const response = await fetch(url(path), {
    method,
    cache: "no-store",
    headers: body ? {"Content-Type": "application/json"} : {},
    body: body ? JSON.stringify(body) : undefined,
  });
  const answer = await response.json().catch(() => ({}));
  if (!response.ok) throw new Error(answer.error || `HTTP ${response.status}`);
  return answer;
}
async function refresh() {
  let next;
  try {
    const response = await fetch(url("comments"), {cache: "no-store"});
    // A static server, or a page opened from the site: nothing keeps comments.
    if (response.status === 404) {
      served = null;
      render();
      return false;
    }
    if (!response.ok) return true;
    next = await response.json();
    if (next.version !== 1 || !Array.isArray(next.comments)) return true;
  } catch (_) {
    return true; /* The server is restarting: ask again. */
  }
  const changed = JSON.stringify(next) !== fingerprint;
  served = next;
  fingerprint = JSON.stringify(next);
  for (const id of [...checked]) if (!open().some(one => one.id === id)) checked.delete(id);
  if (changed) {
    render();
    ctx.redetail();
    if (ctx.view === "source") ctx.redraw();
  }
  return true;
}
const available = () => !!served;
const comments = () => served?.comments || [];
// A comment still waiting on someone: not yet given to a session, or
// given and not yet said to be dealt with.
const open = () => comments().filter(one => one.state !== "resolved");

// --- What a comment is about -------------------------------------------------
// The sheet a module's contents are written in, where the build kept it.
const sheetOf = path => ctx.sources[ctx.merged.instances.get(path)?.type]?.file;
function instance(path, own) {
  // A module that is the open sheet is written in its own sheet; anything
  // selected on a sheet is written in the sheet of the module it is in.
  const sheet = own ? sheetOf(path) : sheetOf(ctx.merged.instances.get(path)?.parent);
  return {kind: "instance", path, ...(sheet ? {sheet} : {})};
}
// What is selected, or the open sheet when nothing is.
function anchor() {
  const selected = ctx.selected,
    idx = ctx.merged;
  switch (selected.kind) {
    case "none":
      return instance(ctx.scope, true);
    case "instances":
      return instance(selected.id, false);
    case "nets":
      return {kind: "net", id: selected.id, label: ctx.netLabel(selected.id)};
    case "connections":
      return {kind: "connection", id: selected.id, label: PF.connectionLabel(idx, selected.id)};
    case "section":
      return {kind: "section", harness: selected.scope, id: selected.id};
    case "mounting":
      return {kind: "mounting", scope: selected.scope, id: selected.id, what: selected.what};
    default:
      return instance(ctx.selectionPath() || ctx.scope, false);
  }
}
// Lines of the sheet the module at `scope` was built from, with their text.
function lines(scope, file, text, from, to) {
  const quote = text
    .replace(/\n$/, "")
    .split("\n")
    .slice(from - 1, to)
    .join("\n");
  return {kind: "lines", scope, file, from, to, quote};
}
function label(on) {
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
    default:
      return on.kind;
  }
}
// Two comments are about the same thing when they name it the same way.
const key = on =>
  on.kind === "lines"
    ? `lines|${on.file}|${on.from}|${on.to}`
    : on.kind === "instance"
      ? `instance|${on.path}`
      : on.kind === "section"
        ? `section|${on.harness}|${on.id}`
        : on.kind === "mounting"
          ? `mounting|${on.scope}|${on.id}`
          : `${on.kind}|${on.id}`;
// Whether what a comment names is in the build shown: a thing removed
// since cannot be shown, and the comment says so.
function present(on) {
  const idx = ctx.merged;
  switch (on.kind) {
    case "instance":
      return idx.instances.has(on.path);
    case "net":
      return idx.nets.has(on.id);
    case "connection":
      return idx.connections.has(on.id);
    case "section":
    case "mounting":
      return idx.instances.has(on.kind === "section" ? on.harness : on.scope);
    case "lines":
      return idx.instances.has(on.scope) && !!ctx.sources[on.file];
    default:
      return false;
  }
}
// Show the thing a comment is about, where it is drawn.
function reveal(on) {
  const idx = ctx.merged;
  if (!present(on)) return;
  if (on.kind === "instance") {
    const record = idx.instances.get(on.path);
    if (record.kind === "module" && !PF.fromLibrary(record)) {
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
// The comments on lines of a sheet, for Source to mark.
const onLines = file => open().filter(one => one.on.kind === "lines" && one.on.file === file);

// --- Writing one -------------------------------------------------------------
function compose(on) {
  if (!served || !on) return;
  composing = on;
  $("composer-on").textContent = label(on);
  $("composer-on").title = label(on);
  $("composer-text").value = "";
  $("composer-status").textContent = "";
  $("composer-start").hidden = !served.sessions?.t3;
  $("comment-composer").showModal();
  $("composer-text").focus();
}
async function save(start) {
  const text = $("composer-text").value.trim();
  if (!text) {
    $("composer-status").textContent = "Write something first.";
    return;
  }
  try {
    const comment = await call("POST", "comments", {text, on: composing});
    if (start) await session("t3", [comment.id]);
    $("comment-composer").close();
    await refresh();
    // The thread just started is linked from the list, where it is kept.
    if (start) {
      renderList();
      if (!$("comments").open) $("comments").show();
    }
  } catch (error) {
    $("composer-status").textContent = String(error.message || error);
  }
}

// Keep a comment written elsewhere, as Source does under its lines, and
// start a T3 Code thread on it where `start` says so.
async function post(on, text, start) {
  const comment = await call("POST", "comments", {text, on});
  if (start) await session("t3", [comment.id]);
  await refresh();
  return comment;
}
const t3 = () => !!served?.sessions?.t3;

// --- Sessions ----------------------------------------------------------------
let lastSession = null;
async function session(via, ids) {
  const answer = await call("POST", "comments/sessions", {comments: ids, via});
  lastSession = {via, ...answer};
  if (via === "command") {
    try {
      await navigator.clipboard.writeText(answer.command);
      lastSession.copied = true;
    } catch (_) {
      lastSession.copied = false; /* The command is shown to copy by hand. */
    }
  }
  for (const id of ids) checked.delete(id);
  return answer;
}
// The comments a session button starts on: those checked, or else every
// open one not yet given to a session.
const chosen = () =>
  checked.size
    ? [...checked]
    : comments()
        .filter(one => one.state === "open")
        .map(one => one.id);
async function startChosen(via) {
  const ids = chosen();
  if (!ids.length) return;
  try {
    await session(via, ids);
    await refresh();
  } catch (error) {
    lastSession = {error: String(error.message || error)};
    render();
  }
}

// --- Showing them ------------------------------------------------------------
// The bottom bar counts the comments still open, and opens the list.
function renderCount() {
  const count = $("comments-open");
  count.hidden = !served;
  if (!served) return;
  const n = open().length,
    said = `${n} ${n === 1 ? "comment" : "comments"}`;
  count.replaceChildren(PFUI.picture("comment", "status-mark"), PFUI.el("span", String(n)));
  count.setAttribute("aria-label", said);
  count.title = `${said} open: show them`;
  count.dataset.count = String(n);
}
function renderList() {
  const panel = $("comments");
  if (!served) {
    if (panel.open) panel.close();
    return;
  }
  $("comments-filter").textContent = showAll ? "Open only" : "Show resolved";
  const shown = comments()
    .filter(one => showAll || one.state !== "resolved")
    .slice()
    .reverse();
  const list = $("comments-list");
  list.replaceChildren(
    ...shown.map(comment => {
      const row = el("li", undefined, "comment");
      row.dataset.comment = String(comment.id);
      row.dataset.state = comment.state;
      const pick = el("input");
      pick.type = "checkbox";
      pick.checked = checked.has(comment.id);
      pick.disabled = comment.state === "resolved";
      pick.setAttribute("aria-label", `Choose comment ${comment.id}`);
      pick.addEventListener("change", () => {
        if (pick.checked) checked.add(comment.id);
        else checked.delete(comment.id);
        renderFoot();
      });
      const here = present(comment.on);
      const on = button(label(comment.on), () => reveal(comment.on), "link comment-on");
      on.disabled = !here;
      on.title = here ? `Show ${label(comment.on)}` : "Not in this build";
      const state = el("span", comment.state, "comment-state");
      const text = el("p", comment.text, "comment-text");
      row.append(pick, on, state, text, actions(comment));
      return row;
    }),
  );
  if (!shown.length) list.appendChild(el("li", showAll ? "No comments yet." : "No open comments.", "comment-empty"));
  renderFoot();
}
// What can be done with a comment: follow its thread, or start one, and
// resolve or delete it.
function actions(comment) {
  const t3 = served?.sessions?.t3;
  const actions = el("div", undefined, "comment-actions");
  const thread = comment.session?.via === "t3" ? comment.session : null;
  if (thread) {
    const link = el("a", "T3 thread", "comment-thread");
    if (thread.link) {
      link.href = thread.link;
      link.target = "_blank";
      link.rel = "noopener noreferrer";
    }
    link.title = thread.thread;
    actions.appendChild(link);
  } else if (comment.session?.via === "command") actions.appendChild(el("span", "Command copied", "comment-thread"));
  if (comment.state !== "resolved" && t3 && !thread)
    actions.appendChild(
      button(
        "Start in T3",
        async () => {
          try {
            await session("t3", [comment.id]);
          } catch (error) {
            lastSession = {error: String(error.message || error)};
          }
          await refresh();
          render();
        },
        "comment-action",
      ),
    );
  actions.append(
    button(
      comment.state === "resolved" ? "Reopen" : "Resolve",
      async () => {
        await call("POST", `comments/${comment.id}`, {
          state: comment.state === "resolved" ? (comment.session ? "sent" : "open") : "resolved",
        });
        await refresh();
      },
      "comment-action",
    ),
    button(
      "Delete",
      async () => {
        await call("DELETE", `comments/${comment.id}`);
        await refresh();
      },
      "comment-action",
    ),
  );
  return actions;
}
function renderFoot() {
  const n = chosen().length,
    t3 = served?.sessions?.t3;
  const what = checked.size ? `${n} chosen` : `${n} open`;
  $("comments-t3").hidden = !t3;
  $("comments-t3").textContent = `Start in T3 Code (${what})`;
  $("comments-t3").title =
    t3 === "worktree" ? "A new thread, in a new worktree" : "A new thread, in this folder: its edits rebuild here";
  $("comments-copy").textContent = `Copy command (${what})`;
  $("comments-copy").title =
    `A command that starts ${served?.sessions?.agent || "an agent"} on these comments, from any terminal`;
  for (const id of ["comments-t3", "comments-copy"]) $(id).disabled = !n;
  const status = $("comments-status");
  status.replaceChildren();
  if (lastSession?.error) status.appendChild(el("span", lastSession.error, "comments-error"));
  else if (lastSession?.via === "t3") {
    const link = el("a", `Started T3 thread ${lastSession.thread}`);
    if (lastSession.link) {
      link.href = lastSession.link;
      link.target = "_blank";
      link.rel = "noopener noreferrer";
    }
    status.appendChild(link);
  } else if (lastSession?.via === "command") {
    status.append(
      el("span", lastSession.copied ? "Copied. Paste it in a terminal:" : "Copy this into a terminal:"),
      el("code", lastSession.command, "comments-command"),
    );
  }
  status.hidden = !status.childNodes.length;
}
function render() {
  renderCount();
  if ($("comments").open) renderList();
}
function toggle() {
  if ($("comments").open) {
    $("comments").close();
    return;
  }
  lastSession = null;
  renderList();
  $("comments").show();
}

// The sidebar's head offers a comment on what it shows.
function identity() {
  const head = $("identity").querySelector('[data-line="name"] .identity-actions');
  if (!served || !head) return;
  const on = anchor(),
    n = open().filter(one => key(one.on) === key(on)).length;
  const said = n ? ` (${n} open)` : "";
  const control = PFUI.icon(
    "comment",
    `Comment on ${label(on)}${said} (C)`,
    () => compose(anchor()),
    "identity-comment",
    n ? String(n) : undefined,
  );
  control.dataset.comments = String(n);
  head.appendChild(control);
}

function start(context) {
  ctx = context;
  $("composer-save").addEventListener("click", () => save(false));
  $("composer-start").addEventListener("click", () => save(true));
  $("composer-cancel").addEventListener("click", () => $("comment-composer").close());
  $("composer-text").addEventListener("keydown", event => {
    // Ctrl+Enter saves: with T3 Code it also starts the thread, the one
    // gesture from a comment to a session working on it.
    if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) {
      event.preventDefault();
      save(!!served?.sessions?.t3);
    }
  });
  $("comments-open").addEventListener("click", toggle);
  $("comments-close").addEventListener("click", () => $("comments").close());
  $("comments-filter").addEventListener("click", () => {
    showAll = !showAll;
    renderList();
  });
  $("comments-t3").addEventListener("click", () => startChosen("t3"));
  $("comments-copy").addEventListener("click", () => startChosen("command"));
  document.addEventListener("keydown", event => {
    // C comments on what is selected, or, under them, on the lines
    // picked in Source.
    if (
      event.key !== "c" ||
      event.ctrlKey ||
      event.metaKey ||
      event.altKey ||
      !served ||
      event.target.matches?.("input,select,textarea") ||
      $("comment-composer").open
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

export {start, available, compose, post, actions, t3, identity, lines, label, onLines};
