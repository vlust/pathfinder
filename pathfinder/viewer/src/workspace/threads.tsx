/* One conversation per design. A viewer comment is a message with a
 * clickable reference to a part or a range of source lines. */
import {useEffect, useRef, useState} from "preact/hooks";
import * as Api from "./api.ts";
import {GitReview} from "./changes.tsx";
import {whenReady} from "./frames.tsx";
import {Icon} from "./icons.tsx";
import {Markdown} from "./markdown.tsx";
import * as S from "./state.ts";

const STATUS: Record<string, string> = {
  running: "Working",
  starting: "Starting",
  completed: "Ready",
  idle: "Ready",
  waiting: "Waiting",
  error: "Failed",
  failed: "Failed",
  interrupted: "Stopped",
};

function Comment({one}: {one: S.WorkspaceComment}) {
  const draft = S.forDesign(one.design);
  return (
    <div class="message user comment" data-state={one.state}>
      <div class="comment-head">
        <button
          class="about"
          type="button"
          title={`Show ${one.label}`}
          onClick={() => {
            S.showDrawing();
            whenReady(`design:${one.design}`, view => view.reveal(one.on));
          }}
        >
          {one.label}
        </button>
        {one.state === "open" && !one.session && (
          <button class="link" type="button" disabled={draft.busy.value} onClick={() => Api.send(one.design, one.id)}>
            {S.summary.value?.sessions.t3 ? "Send" : "Get command"}
          </button>
        )}
        <button type="button" class="link" onClick={() => Api.resolve(one)}>
          {one.state === "resolved" ? "Reopen" : "Resolve"}
        </button>
      </div>
      <p class="comment-text">{one.text}</p>
    </div>
  );
}

// Replace generated prompts in place, keeping replies between their questions.
// Older sessions have no comment IDs in their opening prompt.
function Transcript({messages, thread}: {messages: S.Message[]; thread: string}) {
  const comments = S.comments.value.filter(one => one.session?.thread === thread);
  const known = new Map(comments.map(one => [one.id, one]));
  const approval = S.current.value && Api.approvalText(S.current.value);
  const rows = messages.map((message, index) => {
    if (message.role === "user" && /^(A comment|Comments) from the Pathfinder viewer/.test(message.text)) {
      const ids = message.text.match(/^Pathfinder comments \[([\d,]+)\]$/m)?.[1];
      if (!ids) return null;
      return ids.split(",").map(id => {
        const one = known.get(Number(id));
        if (!one) return null;
        known.delete(one.id);
        return <Comment key={one.id} one={one} />;
      });
    }
    return (
      <div class={`message ${message.role}`} key={index}>
        {message.role === "assistant" ? (
          <Markdown text={message.text} />
        ) : (
          <p class="comment-text">
            {approval && (message.text === approval || message.text === approval.replace(/^Approved/, "LGTM"))
              ? "Approved · Commit requested"
              : message.text}
          </p>
        )}
      </div>
    );
  });
  return (
    <>
      {[...known.values()].reverse().map(one => (
        <Comment key={one.id} one={one} />
      ))}
      {rows}
    </>
  );
}

export function Session({design}: {design: S.DesignSummary}) {
  const name = design.name;
  const draft = S.forDesign(name);
  const target = draft.target.value;
  const sessions = S.summary.value?.sessions;
  const thread = sessions?.t3 ? S.session.value?.thread : undefined;
  const [shown, setShown] = useState<S.Shown | null>(null);
  const [error, setError] = useState("");
  const refresh = draft.refresh.value;
  const log = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!thread) return;
    let stop = false;
    let timer: ReturnType<typeof setTimeout>;
    async function read(id: string) {
      try {
        const result = await Api.readThread(name, id);
        if (!stop) {
          setShown(result);
          setError("");
        }
      } catch (failure) {
        if (!stop) setError((failure as Error).message);
      }
      if (!stop) timer = setTimeout(() => read(id), 2500);
    }
    read(thread);
    return () => {
      stop = true;
      clearTimeout(timer);
    };
  }, [name, thread, refresh]);
  const active = shown?.thread.id === thread ? shown : null;
  const messages = active?.messages ?? [];
  const status = active?.thread.status;
  const link = active?.thread.link ?? S.session.value?.link;
  const notes = S.comments.value.filter(one => !thread || one.session?.thread !== thread);
  const waiting = notes.filter(one => one.state === "open" && !one.session);
  const past = notes.filter(one => !!one.session || one.state === "resolved");
  useEffect(() => {
    if (log.current) log.current.scrollTop = log.current.scrollHeight;
  }, [messages.length, waiting.length, refresh]);
  const canSend = !!draft.text.value.trim() && !draft.busy.value;
  return (
    <aside id="design-chat" class="session" aria-label="Design chat">
      <header class="session-head">
        <strong>{name}</strong>
        {status && (
          <span class="thread-status">
            <span class="thread-mark" data-status={status} />
            {STATUS[status] ?? status}
          </span>
        )}
        {link && (
          <a
            class="icon-link"
            href={link}
            target="_blank"
            rel="noopener noreferrer"
            aria-label="Open in T3 Code"
            title="Open in T3 Code"
          >
            <Icon name="external" size={15} />
          </a>
        )}
        <button
          class="icon"
          type="button"
          aria-label="Close chat"
          onClick={() => {
            S.threadsOpen.value = false;
          }}
        >
          <Icon name="close" size={16} />
        </button>
      </header>
      <GitReview design={design} />
      <div class="messages" ref={log}>
        {past.length > 0 && (
          <details>
            <summary>Earlier comments · {past.length}</summary>
            {past.map(one => (
              <Comment key={one.id} one={one} />
            ))}
          </details>
        )}
        {thread ? (
          <Transcript messages={messages} thread={thread} />
        ) : (
          <div class="start">
            <Icon name="threads" size={24} />
            <h2>{sessions?.t3 ? "Start a session" : "Work from a terminal"}</h2>
            <p>
              Describe what to build or select a part and press <kbd>C</kbd> to ask about it.
            </p>
            {!sessions?.t3 && <p>Run the generated command in a terminal to start {sessions?.agent}.</p>}
          </div>
        )}
        {sessions?.t3 === "worktree" && <p>Separate worktree selected. Its edits won’t appear in this drawing.</p>}
        {waiting.length > 0 && (
          <section>
            <h3>Unsent · {waiting.length}</h3>
            {waiting.map(one => (
              <Comment key={one.id} one={one} />
            ))}
          </section>
        )}
        {error && (
          <p role="alert" class="error">
            {error}
          </p>
        )}
        {draft.command.value && (
          <label>
            Run in a terminal
            <textarea readOnly rows={4} value={draft.command.value} onFocus={e => e.currentTarget.select()} />
          </label>
        )}
      </div>
      <footer class="reply">
        {draft.error.value && (
          <p class="error" role="alert">
            {draft.error.value}
          </p>
        )}
        {target && (
          <div class="target">
            <span>{target.label}</span>
            <button
              type="button"
              class="icon"
              aria-label="Remove reference"
              onClick={() => {
                draft.target.value = null;
              }}
            >
              <Icon name="close" size={14} />
            </button>
          </div>
        )}
        <textarea
          rows={3}
          aria-label="Message"
          value={draft.text.value}
          disabled={draft.busy.value}
          placeholder={target || thread ? "Ask a question or request a change…" : "What do you want to build?"}
          onInput={e => {
            draft.text.value = e.currentTarget.value;
          }}
          onKeyDown={e => {
            if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
              e.preventDefault();
              if (canSend) Api.send(name);
            }
          }}
        />
        <div class="reply-foot">
          {target && (
            <button type="button" class="link" disabled={!canSend} onClick={() => Api.send(name, "save")}>
              Save for later
            </button>
          )}
          <span class="spacer" />
          <button type="button" class="primary" title="Ctrl + Enter" disabled={!canSend} onClick={() => Api.send(name)}>
            {draft.busy.value ? "Sending…" : !sessions?.t3 ? "Get command" : thread ? "Send" : "Start session"}
          </button>
        </div>
      </footer>
    </aside>
  );
}
