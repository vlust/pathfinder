/* One selected design owns the drawing, review and session. The project
 * browser stays out of the way until a design is opened or created. */
import {batch, effect} from "@preact/signals";
import {render} from "preact";
import {useEffect, useRef, useState} from "preact/hooks";
import {startTheme, ThemeButton} from "../theme.tsx";
import * as Api from "./api.ts";
import {DiffButton, Sheets} from "./changes.tsx";
import {Frames} from "./frames.tsx";
import {Icon} from "./icons.tsx";
import * as S from "./state.ts";
import {Session} from "./threads.tsx";
import type {Host} from "./viewer.ts";

function Browser({create, close}: {create: boolean; close: () => void}) {
  const [adding, setAdding] = useState(create);
  const [query, setQuery] = useState("");
  const [name, setName] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const dialog = useRef<HTMLDialogElement>(null);
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => {
    dialog.current?.showModal();
  }, []);
  useEffect(() => input.current?.focus(), [adding]);
  const shown = S.designs.value.filter(one =>
    [one.name, one.root].some(word => word.toLowerCase().includes(query.trim().toLowerCase())),
  );
  const open = (name: string) => {
    batch(() => {
      S.design.value = name;
      if (adding || S.environment.value === "library") S.environment.value = "design";
    });
    close();
    if (adding) S.compose(name);
  };
  async function submit() {
    if (!adding) {
      if (shown[0]) open(shown[0].name);
      return;
    }
    if (!name.trim() || busy) return;
    setBusy(true);
    try {
      await Api.create(name.trim());
      open(name.trim());
    } catch (failure) {
      setError((failure as Error).message);
      setBusy(false);
    }
  }
  return (
    <dialog
      class="browser"
      ref={dialog}
      aria-label={adding ? "New design" : "Project designs"}
      onCancel={e => {
        if (busy) e.preventDefault();
      }}
      onClose={close}
    >
      <header>
        <h2>{adding ? "New design" : "Project designs"}</h2>
        {!adding && (
          <button class="primary" type="button" onClick={() => setAdding(true)}>
            + New design
          </button>
        )}
        <button type="button" aria-label="Close" class="icon" disabled={busy} onClick={close}>
          <Icon name="close" />
        </button>
      </header>
      <form
        onSubmit={event => {
          event.preventDefault();
          submit();
        }}
      >
        {adding ? (
          <>
            <label for="design-name">Design name</label>
            <input
              id="design-name"
              ref={input}
              value={name}
              disabled={busy}
              autoComplete="off"
              placeholder="motor-control"
              required
              pattern="[a-zA-Z0-9_\-]+"
              title="Use letters, numbers, hyphens or underscores"
              onInput={e => {
                setName(e.currentTarget.value);
                setError("");
              }}
            />
            <p class="hint">Use letters, numbers, hyphens or underscores.</p>
            <p class="destination">{name || "design-name"}/plant.star</p>
            {error && (
              <p class="error" role="alert">
                {error}
              </p>
            )}
            <footer>
              <button type="button" disabled={busy} onClick={close}>
                Cancel
              </button>
              <button type="submit" class="primary" disabled={busy || !name.trim()}>
                {busy ? "Creating…" : "Create design"}
              </button>
            </footer>
          </>
        ) : (
          <>
            <input
              ref={input}
              type="search"
              aria-label="Find a design"
              placeholder="Find a design by name or path"
              value={query}
              onInput={e => setQuery(e.currentTarget.value)}
            />
            <div class="design-list">
              {shown.map(one => {
                const changed =
                  one.changes?.records ||
                  one.changes?.findings ||
                  S.changes.value?.files.some(file => S.sheetOf(file.path)?.design === one.name);
                return (
                  <button
                    type="button"
                    key={one.name}
                    class="design-row"
                    aria-current={S.design.value === one.name}
                    onClick={() => open(one.name)}
                  >
                    <Icon name="design" />
                    <span>
                      <strong>{one.name}</strong>
                      <small>{one.root}</small>
                    </span>
                    <span class="state-mark" data-state={one.state} data-changed={changed ? true : undefined} />
                    {one.state === "failed"
                      ? "Build failed"
                      : one.state !== "ready"
                        ? "Building"
                        : changed
                          ? "Changed"
                          : one.name === S.design.value
                            ? "Current"
                            : "Ready"}
                  </button>
                );
              })}
              {!shown.length && <p class="empty">No designs found.</p>}
            </div>
          </>
        )}
      </form>
    </dialog>
  );
}

type BrowserMode = "new" | "browse";
function Header({setBrowser}: {setBrowser: (mode: BrowserMode) => void}) {
  const env = S.environment.value,
    current = S.current.value;
  const receipt = S.receipt.value;
  const session = S.threadsOpen.value && env !== "library";
  return (
    <header class="topbar">
      <span class="project" title={S.summary.value?.project.path}>
        {S.summary.value?.project.name ?? "Pathfinder"}
      </span>
      <button
        class="switcher"
        type="button"
        aria-label="Browse designs"
        aria-haspopup="dialog"
        title="Browse designs"
        onClick={() => setBrowser("browse")}
      >
        <span class="state-mark" data-state={current?.state} />
        <strong>{current?.name ?? "Designs"}</strong>
        <Icon name="chevron" size={15} />
      </button>
      <button
        type="button"
        class="icon new"
        aria-label="New design"
        title="New design"
        onClick={() => setBrowser("new")}
      >
        +
      </button>
      <nav aria-label="Workspace">
        <button
          type="button"
          class="nav-item"
          data-env="design"
          aria-current={env !== "library" && !S.showingDiff.value}
          onClick={S.showDrawing}
        >
          <Icon name="design" size={16} /> Design
        </button>
        <button
          type="button"
          class="nav-item"
          data-env="library"
          aria-current={env === "library"}
          onClick={() => {
            S.environment.value = "library";
          }}
        >
          <Icon name="library" size={16} /> Library
        </button>
      </nav>
      {env === "library" && S.libraries.value.length > 1 && (
        <select
          class="library-picker"
          aria-label="Select library"
          value={S.library.value ?? ""}
          onChange={event => {
            S.library.value = event.currentTarget.value;
          }}
        >
          {S.libraries.value.map(one => (
            <option key={one.name} value={one.name} title={one.root}>
              @{one.name}
            </option>
          ))}
        </select>
      )}
      <span class="spacer" />
      {current && env !== "library" && (
        <>
          {!session && <DiffButton />}
          <button
            type="button"
            class="session-toggle"
            aria-expanded={session}
            aria-controls={session ? "design-chat" : undefined}
            title={session ? "Close chat" : "Open chat"}
            onClick={() => {
              if (session) S.threadsOpen.value = false;
              else S.compose(current.name);
            }}
          >
            <Icon name="threads" size={17} /> Chat
            {S.pending.value.length > 0 && <span class="count">{S.pending.value.length}</span>}
          </button>
        </>
      )}
      {receipt && receipt.design === current?.name && env !== "library" && (
        <div class="receipt" role="status">
          {receipt.sent ? "Sent to chat" : "Comment saved"}
          {!session && (
            <button type="button" class="link" onClick={() => S.compose(receipt.design)}>
              Open chat
            </button>
          )}
        </div>
      )}
      <ThemeButton />
    </header>
  );
}
function LibraryEnvironment() {
  const chosen = S.environment.value === "library" ? S.library.value : null;
  return (
    <section class="env" data-env="library">
      <Frames
        active={chosen ? `library:${chosen}` : null}
        src={key => `/libraries/${encodeURIComponent(key.slice("library:".length))}/`}
        title={key => `@${key.slice("library:".length)}`}
      />
    </section>
  );
}

function Workspace() {
  const [browser, setBrowser] = useState<BrowserMode | null>(null);
  const env = S.environment.value,
    current = S.current.value;
  const session = env !== "library" && S.threadsOpen.value && current;
  const review = S.showingDiff.value;
  return (
    <div class="ws">
      <Header setBrowser={setBrowser} />
      {browser && <Browser create={browser === "new"} close={() => setBrowser(null)} />}
      {!S.reachable.value && <div class="error banner">Workspace disconnected. Reconnecting…</div>}
      {S.summary.value?.trouble && <div class="error banner">{S.summary.value.trouble}</div>}
      <main>
        <div class="env-slot" hidden={env !== "library"}>
          {!S.summary.value || S.summary.value.loadingLibraries ? (
            <p class="empty centred">Opening libraries…</p>
          ) : S.library.value ? (
            <LibraryEnvironment />
          ) : (
            <p class="empty centred">No libraries in this project.</p>
          )}
        </div>
        <section class="env" hidden={env === "library"}>
          {current?.state === "failed" && (
            <details class="build-failed" open>
              <summary>{current.name} does not build</summary>
              <pre>{current.error}</pre>
            </details>
          )}
          {review && <Sheets />}
          <div class="drawing" hidden={review}>
            {current?.empty && current.state === "ready" && !review && !S.session.value && (
              <div class="blank">
                <span>Blank design · {current.root}</span>
                {!session && (
                  <button class="primary" type="button" onClick={() => S.compose(current.name)}>
                    Start a session
                  </button>
                )}
              </div>
            )}
            {current ? (
              <Frames
                active={`design:${current.name}`}
                src={key => `/designs/${encodeURIComponent(key.slice(7))}/`}
                title={key => key.slice(7)}
              />
            ) : (
              <div class="empty centred">
                {S.summary.value ? (
                  <button type="button" class="primary" onClick={() => setBrowser("new")}>
                    Create your first design
                  </button>
                ) : (
                  "Opening project…"
                )}
              </div>
            )}
          </div>
        </section>
        {session && <Session key={session.name} design={session} />}
      </main>
    </div>
  );
}

let dismissReceipt: ReturnType<typeof setTimeout>;
const host: Host = {
  commentsChanged(name, sent) {
    Api.readThreads();
    S.forDesign(name).refresh.value++;
    if (name !== S.design.value) return;
    clearTimeout(dismissReceipt);
    S.receipt.value = {design: name, sent};
    dismissReceipt = setTimeout(() => {
      S.receipt.value = null;
    }, 3500);
  },
  openThreads(name) {
    Api.readThreads();
    S.compose(name);
  },
};
(window as Window & {pfWorkspace?: Host}).pfWorkspace = host;

function readAddress() {
  const [env, name] = location.hash.slice(1).split("/");
  batch(() => {
    if (env === "design" || env === "changes" || env === "library") S.environment.value = env;
    if (env === "changes" && matchMedia("(min-width:1051px)").matches) S.threadsOpen.value = true;
    if (name && (env === "design" || env === "changes")) S.design.value = decodeURIComponent(name);
    if (env === "library" && name) S.library.value = decodeURIComponent(name);
  });
}
readAddress();
// A commit or a design switch can remove the last file from the diff.
effect(() => {
  if (S.environment.value === "changes" && S.changes.value && !S.files.value.length) S.environment.value = "design";
});
window.addEventListener("hashchange", readAddress);
effect(() => {
  const env = S.environment.value;
  const name = env === "library" ? S.library.value : S.design.value;
  const hash = `#${env}${name ? `/${encodeURIComponent(name)}` : ""}`;
  if (location.hash !== hash) history.replaceState(null, "", hash);
  document.title = `${name ?? "Project"} · Pathfinder`;
});
effect(() => {
  const design = S.design.value;
  S.receipt.value = null;
  S.scrolledTo.value = null;
  S.picked.value = null;
  if (design) Api.focus(design);
});
startTheme(() => {
  for (const frame of document.querySelectorAll<HTMLIFrameElement>("iframe.env-frame"))
    frame.contentWindow?.dispatchEvent(new Event("pf-theme"));
});

render(<Workspace />, document.getElementById("workspace")!);
async function poll() {
  await Api.poll();
  setTimeout(poll, 1000);
}
poll();
