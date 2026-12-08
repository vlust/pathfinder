/* Threads: the conversations comments started, beside whatever the person
 * is looking at.
 *
 * A comment is about one thing of one design. Written and not yet sent, it
 * waits here to be chosen, with others, for one thread; asked (the
 * viewer's composer, a line of the changes) it starts its thread at once.
 * A thread is shown as the comments it was given, what it is about, and
 * then the conversation as T3 Code has it, which the person answers here.
 * What a comment is about is a link: it opens the design and shows it.
 */
import {useEffect, useRef, useState} from "preact/hooks";
import * as Api from "./api.ts";
import {whenReady} from "./frames.tsx";
import {Icon} from "./icons.tsx";
import {Markdown} from "./markdown.tsx";
import * as S from "./state.ts";

const STATUS: Record<string, string> = {
  running: "Working",
  starting: "Starting",
  completed: "Answered",
  waiting: "Waiting for you",
  error: "Failed",
  failed: "Failed",
  interrupted: "Stopped",
  idle: "Answered",
};
const ago = (seconds: number) => {
  const passed = Date.now() / 1000 - seconds;
  if (passed < 60) return "now";
  if (passed < 3600) return `${Math.floor(passed / 60)} min`;
  if (passed < 86400) return `${Math.floor(passed / 3600)} h`;
  return `${Math.floor(passed / 86400)} d`;
};

/** Open the design a comment is about, and show the thing there. */
export function reveal(comment: S.WorkspaceComment) {
  S.environment.value = "design";
  S.design.value = comment.design;
  Api.focus(comment.design);
  whenReady(`design:${comment.design}`, view => view.reveal(comment.on));
}

function About({comment}: {comment: S.WorkspaceComment}) {
  return (
    <button
      type="button"
      class="about"
      title={`Show ${comment.label} in ${comment.design}`}
      onClick={() => reveal(comment)}
    >
      <span class="about-design">{comment.design}</span>
      <span class="about-label">{comment.label}</span>
    </button>
  );
}

// --- The list --------------------------------------------------------------------
function Waiting() {
  const waiting = (S.threads.value?.comments ?? []).filter(one => one.state === "open" && !one.session);
  if (!waiting.length) return null;
  const chosen = S.chosen.value;
  return (
    <section class="thread-section">
      <h3 class="list-key">
        Not sent <span class="key-count">{waiting.length}</span>
      </h3>
      {waiting.map(comment => {
        const key = `${comment.design}#${comment.id}`;
        return (
          <div class="waiting" key={key}>
            <input
              type="checkbox"
              checked={chosen.has(key)}
              aria-label={`Choose the comment on ${comment.label}`}
              onChange={event => {
                const next = new Set(S.chosen.value);
                if (event.currentTarget.checked) next.add(key);
                else next.delete(key);
                S.chosen.value = next;
              }}
            />
            <div class="waiting-body">
              <About comment={comment} />
              <p class="comment-text">{comment.text}</p>
            </div>
          </div>
        );
      })}
      <div class="thread-foot">
        <button
          type="button"
          class="primary"
          disabled={!chosen.size}
          onClick={() => Api.startChosen()}
          title={
            S.threads.value?.sessions.t3 ? "One T3 Code thread per design" : "A command that starts an agent on them"
          }
        >
          Start a thread on {chosen.size || "the chosen"}
        </button>
      </div>
    </section>
  );
}

function ThreadRow({id, comments}: {id: string; comments: S.WorkspaceComment[]}) {
  const info = S.threads.value?.threads[id];
  const first = comments[0];
  const resolved = comments.every(one => one.state === "resolved");
  const status = resolved ? "resolved" : (info?.status ?? (first.session?.via === "command" ? "command" : "sent"));
  return (
    <button
      type="button"
      class="thread-row"
      data-status={status}
      aria-current={S.conversation.value === id}
      onClick={() => {
        S.conversation.value = id;
      }}
    >
      <span class="thread-mark" data-status={status} />
      <span class="thread-about">
        {first.design} · {first.label}
        {comments.length > 1 ? ` and ${comments.length - 1} more` : ""}
      </span>
      <span class="thread-when">{ago(first.created)}</span>
      <span class="thread-text">{first.text}</span>
      <span class="thread-status">
        {resolved ? "Resolved" : (STATUS[status] ?? (status === "command" ? "Started from a command" : status))}
      </span>
    </button>
  );
}

function List() {
  const all = [...S.conversations.value.entries()].filter(([, comments]) => comments[0].session);
  const shown = all.filter(([, comments]) => S.showResolved.value || comments.some(one => one.state !== "resolved"));
  return (
    <div class="threads-scroll">
      <Waiting />
      <section class="thread-section">
        <h3 class="list-key">
          Threads <span class="key-count">{shown.length}</span>
          <button type="button" class="link key-action" onClick={() => (S.showResolved.value = !S.showResolved.value)}>
            {S.showResolved.value ? "Open only" : "Show resolved"}
          </button>
        </h3>
        {shown.map(([id, comments]) => (
          <ThreadRow key={id} id={id} comments={comments} />
        ))}
        {shown.length ? null : (
          <p class="empty">
            Select a part in a design and press C to ask about it, or press + on a line of the changes.
          </p>
        )}
      </section>
    </div>
  );
}

// --- One thread --------------------------------------------------------------------
/** A user message that is the prompt the comments were sent with: shown as
 * the comments themselves, which are already above. */
const isPrompt = (text: string) => /^(A comment|Comments) from the Pathfinder viewer/.test(text);

function Conversation({id, comments}: {id: string; comments: S.WorkspaceComment[]}) {
  const [shown, setShown] = useState<S.Shown | null>(null);
  const [error, setError] = useState("");
  const [reply, setReply] = useState("");
  const [sending, setSending] = useState(false);
  const bottom = useRef<HTMLDivElement>(null);
  const session = comments[0].session;
  const t3 = session?.via === "t3" && session.thread;
  useEffect(() => {
    if (!t3) return;
    let stop = false;
    const read = async () => {
      try {
        const next = await Api.readThread(t3);
        if (!stop) {
          setShown(next);
          setError("");
        }
      } catch (failure) {
        if (!stop) setError(String((failure as Error).message || failure));
      }
      if (!stop) setTimeout(read, 2500);
    };
    read();
    return () => {
      stop = true;
    };
  }, [t3]);
  const count = shown?.messages.length ?? 0;
  useEffect(() => bottom.current?.scrollIntoView({block: "end"}), [count]);
  const status = shown?.thread.status ?? S.threads.value?.threads[id]?.status;
  const link = shown?.thread.link ?? session?.link;
  const resolved = comments.every(one => one.state === "resolved");
  const send = async () => {
    if (!t3 || !reply.trim()) return;
    setSending(true);
    try {
      await Api.reply(t3, reply);
      setReply("");
      setShown(await Api.readThread(t3));
    } catch (failure) {
      setError(String((failure as Error).message || failure));
    } finally {
      setSending(false);
    }
  };
  return (
    <div class="conversation">
      <header class="conversation-head">
        <button
          type="button"
          class="icon"
          aria-label="All threads"
          title="All threads"
          onClick={() => (S.conversation.value = null)}
        >
          <Icon name="back" size={16} />
        </button>
        <span class="conversation-title">{shown?.thread.title ?? comments[0].label}</span>
        {status ? (
          <span class="thread-status" data-status={status}>
            <span class="thread-mark" data-status={status} />
            {STATUS[status] ?? status}
          </span>
        ) : null}
        {link ? (
          <a
            class="icon-link"
            href={link}
            target="_blank"
            rel="noopener noreferrer"
            title="Open in T3 Code"
            aria-label="Open in T3 Code"
          >
            <Icon name="external" size={15} />
          </a>
        ) : null}
      </header>
      <div class="messages">
        {comments.map(comment => (
          <div class="message user comment" key={`${comment.design}#${comment.id}`}>
            <About comment={comment} />
            <p class="comment-text">{comment.text}</p>
          </div>
        ))}
        {session?.via === "command" ? (
          <p class="empty">Started from a command in a terminal: its conversation is there.</p>
        ) : null}
        {(shown?.messages ?? [])
          .filter(one => !(one.role === "user" && isPrompt(one.text)))
          .map((one, n) => (
            <div class={`message ${one.role}`} key={n}>
              {one.role === "assistant" ? <Markdown text={one.text} /> : <p class="comment-text">{one.text}</p>}
            </div>
          ))}
        {status === "running" || status === "starting" ? <div class="message working">Working…</div> : null}
        {error ? <p class="said error">{error}</p> : null}
        <div ref={bottom} />
      </div>
      <footer class="reply">
        {t3 ? (
          <textarea
            rows={3}
            aria-label="Reply"
            placeholder="Answer, or ask for more (Ctrl+Enter)"
            value={reply}
            onInput={event => setReply(event.currentTarget.value)}
            onKeyDown={event => {
              if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) {
                event.preventDefault();
                send();
              }
            }}
          />
        ) : null}
        <div class="reply-foot">
          <button type="button" onClick={() => Api.resolve(comments, !resolved)}>
            {resolved ? "Reopen" : "Resolve"}
          </button>
          {t3 ? (
            <button type="button" class="primary" disabled={!reply.trim() || sending} onClick={send}>
              Send
            </button>
          ) : null}
        </div>
      </footer>
    </div>
  );
}

export function ThreadsDrawer() {
  const id = S.conversation.value;
  const comments = id ? S.conversations.value.get(id) : null;
  return (
    <aside class="threads" aria-label="Threads">
      {comments ? (
        <Conversation key={id} id={id!} comments={comments} />
      ) : (
        <>
          <header class="pane-head">
            <span class="pane-title">Threads</span>
            <button
              type="button"
              class="icon"
              aria-label="Close the threads"
              title="Close"
              onClick={() => (S.threadsOpen.value = false)}
            >
              <Icon name="close" size={16} />
            </button>
          </header>
          <List />
        </>
      )}
    </aside>
  );
}
