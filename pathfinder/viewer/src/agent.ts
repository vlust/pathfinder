/* The agent bridge: an agent reads the viewer and works it as the reader
 * does, through the same controls (controls.ts), named as the build names
 * things.
 *
 * Reading and moving about are free: the view, the domain, the scope, the
 * selection, what is followed, its trace, the fit and the marks. A write
 * (saving a comment, starting a session) carries `data-agent-confirm`, and
 * the reader is asked first, in a dialog that says what the agent wants;
 * the dialog is out of the agent's sight (`data-agent-hidden`), so only
 * the reader answers it.
 *
 * Served by `pf watch`, the page relays the bridge to an agent outside it:
 * it offers the tools, takes one call at a time from the server and posts
 * back what it did, and sends the reader's own changes, gathered, so the
 * agent knows what moved under it. A server without the relay answers the
 * offer with 404 or with anything but JSON, and the page never asks again;
 * only a server that does not answer yet is asked again.
 */
import {createConfirm, type UiAlertDialogElement} from "@ui-sdk/web/alert-dialog";
import {agentTools, createAgent, type ObservedChange} from "@ui-sdk/web/agent";

type Agent = ReturnType<typeof createAgent>;
let agent: Agent | null = null;

// --- Asking the reader -------------------------------------------------------
// The question is the SDK's alert dialog (index.html), so it stands above a
// modal the agent is working in (the composer) and takes the reader's
// press there; it is out of the agent's sight (`data-agent-hidden`), so
// only the reader answers it.
const asking = createConfirm<{said: string}>();
let asks: UiAlertDialogElement<{said: string}> | null = null;
/** Asks the reader whether the agent may do what `said` says; no answer
 * before `signal` aborts is a no. */
function ask(said: string, signal: AbortSignal): Promise<boolean> {
  if (!asks) {
    asks = document.getElementById("agent-asks") as UiAlertDialogElement<{said: string}>;
    asks.controller = asking.controller;
    asks.addEventListener("payloadchange", event => {
      document.querySelector("#agent-ask .agent-ask-text")!.textContent = event.detail.value?.said ?? "";
    });
  }
  const shown = asks;
  const abandon = () => {
    shown.open = false;
  };
  signal.addEventListener("abort", abandon, {once: true});
  return asking({said}).finally(() => signal.removeEventListener("abort", abandon));
}

/** The bridge, made once, after the controls are on the page. */
export function bridge(): Agent {
  agent ??= createAgent({allow: (step, {signal}) => (step.confirm ? ask(step.confirm, signal) : true)});
  return agent;
}

// --- The relay -----------------------------------------------------------------
const url = (path: string) => new URL(path, location.href);
const pause = (ms: number) => new Promise(resolve => setTimeout(resolve, ms));
const RETRY_MS = 2000;
const GATHER_MS = 300;
const post = (path: string, body: unknown) =>
  fetch(url(path), {method: "POST", headers: {"Content-Type": "application/json"}, body: JSON.stringify(body)});

/** One call the server hands the page: a tool and what it is given. */
interface Call {
  id: string;
  tool: "snapshot" | "act" | "query";
  input?: unknown;
}
async function run(agent: Agent, call: Call): Promise<unknown> {
  switch (call.tool) {
    case "snapshot":
      return agent.snapshot();
    case "act":
      return agent.act(call.input as Parameters<Agent["act"]>[0]);
    case "query":
      return agent.query((call.input ?? {}) as Parameters<Agent["query"]>[0]);
    default:
      return {error: `No tool "${(call as {tool: unknown}).tool}": the tools are snapshot, act and query.`};
  }
}

/** The reader's changes, gathered for a moment and sent as one. */
function sendChanges(agent: Agent) {
  let gathered: ObservedChange[] = [],
    timer: ReturnType<typeof setTimeout> | undefined;
  agent.subscribe(change => {
    if (change.source === "agent") return;
    gathered.push(change);
    clearTimeout(timer);
    timer = setTimeout(() => {
      const changes = gathered.map(({ref, component, label, row, key, value, previous, reason, source}) => ({
        ref,
        component,
        label,
        row,
        key,
        value,
        previous,
        reason,
        source,
      }));
      gathered = [];
      post("agent/changes", {changes}).catch(() => {
        /* The server is restarting; the agent reads the page again anyway. */
      });
    }, GATHER_MS);
  });
}

/** Relays the bridge where `pf watch` serves the page. */
export async function relay() {
  if (location.protocol !== "http:" && location.protocol !== "https:") return;
  const agent = bridge();
  for (;;) {
    try {
      const offered = await post("agent/tools", {tools: agentTools});
      // Only a relay answers the offer with JSON. A 404, or a server that
      // answers anything with the page (a static host, the site), has none.
      if (!offered.ok || !offered.headers.get("Content-Type")?.includes("json")) return;
      break;
    } catch (_) {
      /* Not answering yet: offer again. */
    }
    await pause(RETRY_MS);
  }
  sendChanges(agent);
  for (;;) {
    let call: Call;
    try {
      const next = await fetch(url("agent/next"), {cache: "no-store"});
      if (next.status === 204) continue;
      if (next.status === 404) return;
      if (!next.ok) throw new Error(`HTTP ${next.status}`);
      call = (await next.json()) as Call;
    } catch (_) {
      await pause(RETRY_MS);
      continue;
    }
    const output = await run(agent, call).catch((error: unknown) => ({
      error: error instanceof Error ? error.message : String(error),
    }));
    try {
      await post(`agent/result/${encodeURIComponent(call.id)}`, output);
    } catch (_) {
      await pause(RETRY_MS);
    }
  }
}
