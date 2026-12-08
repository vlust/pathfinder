/* Talking to `pf develop`: reading the project as it changes, and what the
 * person does that the server carries out (commit, discard, ask, reply).
 */
import type {CommentTarget} from "../design.gen.ts";
import * as S from "./state.ts";

const message = (error: unknown) => String((error as Error)?.message || error);

/** A call to the server; a refusal comes back as `{error}`. */
export async function call<T = unknown>(method: string, path: string, body?: unknown): Promise<T> {
  const response = await fetch(path, {
    method,
    cache: "no-store",
    headers: body ? {"Content-Type": "application/json"} : {},
    body: body ? JSON.stringify(body) : undefined,
  });
  const answer = await response.json().catch(() => ({}));
  if (!response.ok) throw new Error(answer.error || `HTTP ${response.status}`);
  return answer as T;
}

// --- Reading -------------------------------------------------------------------
let revision = -1;
/** Read the project's state, and what moved with it. */
export async function poll() {
  try {
    const next = await call<S.Summary>("GET", "/workspace/state");
    S.reachable.value = true;
    const moved = next.revision !== revision;
    revision = next.revision;
    if (moved) {
      S.summary.value = next;
      settle(next);
      await Promise.all([readChanges(), readThreads()]);
    }
  } catch (_) {
    S.reachable.value = false;
  }
}

/** Choose a design and a library where none is chosen, or the one chosen
 * has gone from the manifest. */
function settle(summary: S.Summary) {
  if (!summary.designs.some(one => one.name === S.design.value)) S.design.value = summary.designs[0]?.name ?? null;
  if (!summary.libraries.some(one => one.name === S.library.value))
    S.library.value = summary.libraries[0]?.name ?? null;
}

export async function readChanges() {
  try {
    S.changes.value = await call<S.Changes>("GET", "/workspace/changes");
  } catch (_) {
    /* Read again with the next revision. */
  }
}

export async function readThreads() {
  try {
    S.threads.value = await call<S.Threads>("GET", "/workspace/threads");
  } catch (_) {
    /* Read again with the next revision. */
  }
}

/** One thread and its messages, as T3 has it now. */
export const readThread = (thread: string) => call<S.Shown>("GET", `/workspace/threads/${encodeURIComponent(thread)}`);

// --- Doing ----------------------------------------------------------------------
/** The design in front of the person: an agent's `pf mcp` reaches it. */
export function focus(design: string) {
  call("POST", "/workspace/focus", {design}).catch(() => {
    /* The relay follows the next choice. */
  });
}

export async function chooseBase(reference: string) {
  try {
    await call("POST", "/workspace/base", {reference});
    S.said.value = null;
  } catch (error) {
    S.said.value = {text: message(error), error: true};
  }
}

export async function commit() {
  const files = (S.changes.value?.files ?? []).map(one => one.path).filter(path => !S.leftOut.value.has(path));
  try {
    const done = await call<{commit: string}>("POST", "/workspace/commit", {
      message: S.commitMessage.value,
      files,
    });
    S.commitMessage.value = "";
    S.leftOut.value = new Set();
    S.said.value = {text: `Committed ${done.commit.slice(0, 7)}`};
    await poll();
  } catch (error) {
    S.said.value = {text: message(error), error: true};
  }
}

export async function discard(file: string) {
  try {
    await call("POST", "/workspace/discard", {file});
    await poll();
  } catch (error) {
    S.said.value = {text: message(error), error: true};
  }
}

/** Write a comment about `on` in `design` and give it to a new session
 * at once: a question becomes a thread. */
export async function ask(design: string, on: CommentTarget, text: string) {
  const via = S.threads.value?.sessions.t3 ? "t3" : "command";
  const answer = await call<{comment: number; session: {thread?: string; command?: string}}>("POST", "/workspace/ask", {
    design,
    on,
    text,
    via,
  });
  if (answer.session.command) await copy(answer.session.command);
  await readThreads();
  S.threadsOpen.value = true;
  S.conversation.value = answer.session.thread ?? `${design}#${answer.comment}`;
  return answer;
}

/** Start one thread per design on the comments chosen. */
export async function startChosen() {
  const byDesign = new Map<string, number[]>();
  for (const key of S.chosen.value) {
    const [design, id] = key.split("#");
    byDesign.set(design, [...(byDesign.get(design) ?? []), Number(id)]);
  }
  const via = S.threads.value?.sessions.t3 ? "t3" : "command";
  let last: string | null = null;
  for (const [design, comments] of byDesign) {
    const answer = await call<{session: {thread?: string; command?: string}}>("POST", "/workspace/start", {
      design,
      comments,
      via,
    });
    if (answer.session.command) await copy(answer.session.command);
    last = answer.session.thread ?? `${design}#${comments[0]}`;
  }
  S.chosen.value = new Set();
  await readThreads();
  if (last) S.conversation.value = last;
}

export async function reply(thread: string, text: string) {
  await call("POST", `/workspace/threads/${encodeURIComponent(thread)}`, {text});
}

export async function resolve(comments: S.WorkspaceComment[], resolved = true) {
  for (const one of comments)
    await call("POST", `/workspace/comments/${encodeURIComponent(one.design)}/${one.id}`, {
      state: resolved ? "resolved" : one.session ? "sent" : "open",
    });
  await readThreads();
}

async function copy(text: string) {
  try {
    await navigator.clipboard.writeText(text);
  } catch (_) {
    /* Shown to copy by hand. */
  }
}
