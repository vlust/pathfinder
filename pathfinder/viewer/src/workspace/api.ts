/* Talking to `pf develop`: reading the project as it changes, and what the
 * person does that the server carries out (create, ask, reply).
 */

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
  if (!response.ok) {
    const failure = await response.json().catch(() => null);
    throw new Error(failure?.error || `HTTP ${response.status}`);
  }
  return response.json();
}

// --- Reading -------------------------------------------------------------------
let revision = -1;
let generation = 0;
/** Read the project's state, and what moved with it. */
export async function poll() {
  try {
    const before = generation;
    const next = await call<S.Summary>("GET", "/workspace/state");
    if (before !== generation) return;
    const moved = !S.reachable.value || next.revision !== revision;
    S.reachable.value = true;

    revision = next.revision;
    if (moved) {
      S.summary.value = next;
      settle(next);
      await readChanges();
    }
    if (moved || !S.threads.value) await readThreads();
  } catch (_) {
    S.reachable.value = false;
  }
}

/** Choose a design and a library where none is chosen, or the one chosen
 * has gone from the manifest. */
function settle(summary: S.Summary) {
  if (!summary.designs.some(one => one.name === S.design.value)) S.design.value = summary.designs[0]?.name ?? null;
  if (!summary.loadingLibraries && !summary.libraries.some(one => one.name === S.library.value))
    S.library.value = summary.libraries[0]?.name ?? null;
}

export async function readChanges() {
  try {
    S.changes.value = await call<S.Changes>("GET", "/workspace/changes");
  } catch (_) {
    /* Read again with the next revision. */
  }
}

let reading = 0;
export async function readThreads() {
  const request = ++reading;
  try {
    const next = await call<S.Threads>("GET", "/workspace/threads");
    if (request === reading) S.threads.value = next;
  } catch (_) {
    /* Read again with the next revision. */
  }
}

/** One thread and its messages, as T3 has it now. */
const threadPath = (name: string, thread: string) =>
  `/workspace/threads/${encodeURIComponent(thread)}/${encodeURIComponent(name)}`;
export const readThread = (name: string, thread: string) => call<S.Shown>("GET", threadPath(name, thread));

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

export async function create(name: string) {
  const next = await call<S.Summary>("POST", "/workspace/designs", {name});
  generation++;
  S.summary.value = next;
}

export const approvalText = (current: S.DesignSummary) =>
  `Approved. Commit only the reviewed changes for design ${current.name} (${current.root}), including its manifest entry if new. Leave unrelated edits and staged changes untouched. Do not push.`;

export async function send(name: string, action: "send" | "save" | "approve" | number = "send") {
  if (name !== S.design.value) return;
  const draft = S.forDesign(name);
  if (draft.busy.value) return;
  const thread = S.summary.value?.sessions.t3 && S.session.value?.thread;
  const text = draft.text.value.trim();
  const target = draft.target.value;
  const current = S.current.value;
  if (!current) return;
  draft.busy.value = true;
  draft.error.value = "";
  try {
    if (action === "approve" || (action === "send" && thread && !target)) {
      if (!thread) return;
      const approval = action === "approve" || /^lgtm[.!]?$/i.test(text);
      const reply = approval ? approvalText(current) : text;
      await call("POST", threadPath(name, thread), {text: reply});
      if (action === "send") draft.text.value = "";
    } else {
      let id: number;
      if (typeof action === "number") id = action;
      else {
        const on = target?.on ?? {
          kind: "instance",
          path: current.instance ?? "plant",
          sheet: current.root.split("/").at(-1),
        };
        const comment = await call<{id: number}>("POST", `/designs/${encodeURIComponent(name)}/comments`, {on, text});
        id = comment.id;
        draft.text.value = "";
        if (draft.target.value === target) draft.target.value = null;
      }
      if (action !== "save") {
        const via = S.summary.value?.sessions.t3 ? "t3" : "command";
        const answer = await call<{session: {command?: string}}>("POST", "/workspace/start", {
          design: name,
          comments: [id],
          via,
        });
        draft.command.value = answer.session.command ?? "";
      }
    }
    draft.refresh.value++;
  } catch (error) {
    draft.error.value = message(error);
  } finally {
    await readThreads();
    draft.busy.value = false;
  }
}

export async function resolve(one: S.WorkspaceComment) {
  const draft = S.forDesign(one.design);
  try {
    await call("POST", `/workspace/comments/${encodeURIComponent(one.design)}/${one.id}`, {
      state: one.state === "resolved" ? (one.session ? "sent" : "open") : "resolved",
    });
    await readThreads();
  } catch (error) {
    draft.error.value = message(error);
  }
}
