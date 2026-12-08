/* The workspace: one project, as `pf develop` serves it.
 *
 * A thin rail at the left holds the environments, one at a time: Design,
 * each design the project names, drawn by the viewer; Library, each
 * library it loads, in the explorer; Changes, everything that differs from
 * the last commit, in the sheets and drawn; Simulation, named for where it
 * will be. Below them, the threads, which open beside any environment, so
 * a conversation about a part stays in view while the part is looked at.
 *
 * Above an environment, a tab for each of its designs or libraries, its
 * state a mark: amber where it differs from the commit, red where it does
 * not build. Where the person is is kept in the address, so a reload or a
 * link comes back to it.
 */
import {effect} from "@preact/signals";
import {render} from "preact";
import * as Api from "./api.ts";
import {ChangesEnvironment} from "./changes.tsx";
import {Frames} from "./frames.tsx";
import {Icon, type IconName} from "./icons.tsx";
import * as S from "./state.ts";
import {ThreadsDrawer} from "./threads.tsx";
import type {Host} from "./viewer.ts";

// --- The rail ------------------------------------------------------------------
const ENVIRONMENTS: {env: S.Environment; icon: IconName; label: string}[] = [
  {env: "design", icon: "design", label: "Design"},
  {env: "library", icon: "library", label: "Library"},
  {env: "changes", icon: "changes", label: "Changes"},
  {env: "simulation", icon: "simulation", label: "Simulation"},
];

function count(env: S.Environment) {
  if (env === "changes") return S.summary.value?.git?.files || 0;
  if (env === "design") return S.designs.value.filter(one => one.state === "failed").length;
  return 0;
}

function Rail() {
  const summary = S.summary.value;
  const open = S.openComments.value.length;
  const busy = S.designs.value.some(one => one.state === "building" || one.state === "waiting");
  return (
    <nav class="rail" aria-label="Environments">
      <div class="rail-project" title={summary?.project.path}>
        {(summary?.project.name ?? "pf").slice(0, 2)}
      </div>
      {ENVIRONMENTS.map(({env, icon, label}) => {
        const n = count(env);
        return (
          <button
            key={env}
            type="button"
            class="rail-button"
            data-env={env}
            aria-label={label}
            aria-current={S.environment.value === env}
            title={label}
            onClick={() => {
              S.environment.value = env;
            }}
          >
            <Icon name={icon} size={20} />
            {n ? (
              <span class="rail-count" data-env={env}>
                {n}
              </span>
            ) : null}
          </button>
        );
      })}
      <span class="rail-space" />
      <button
        type="button"
        class="rail-button"
        data-env="threads"
        aria-label="Threads"
        aria-pressed={S.threadsOpen.value}
        title="Threads"
        onClick={() => {
          S.threadsOpen.value = !S.threadsOpen.value;
        }}
      >
        <Icon name="threads" size={20} />
        {open ? <span class="rail-count">{open}</span> : null}
      </button>
      <button
        type="button"
        class="rail-button"
        aria-label={`Switch to ${S.theme.value === "dark" ? "light" : "dark"} theme`}
        title="Theme"
        onClick={() => {
          S.theme.value = S.theme.value === "dark" ? "light" : "dark";
        }}
      >
        <Icon name="theme" size={18} />
      </button>
      <span
        class="rail-state"
        data-state={!S.reachable.value ? "gone" : busy ? "building" : "ready"}
        title={!S.reachable.value ? "pf develop is not answering" : busy ? "Building" : "Up to date"}
      />
    </nav>
  );
}

// --- Design and Library ------------------------------------------------------------
function DesignTabs() {
  const chosen = S.design.value;
  const changes = S.summary.value?.git?.files ?? 0;
  return (
    <div class="env-head">
      <div class="tabs" role="tablist" aria-label="Designs">
        {S.designs.value.map(one => (
          <button
            key={one.name}
            type="button"
            role="tab"
            class="env-tab"
            aria-selected={one.name === chosen}
            title={one.error ?? one.root}
            onClick={() => {
              S.design.value = one.name;
            }}
          >
            <span class="state-mark" data-state={one.state} data-changed={!!one.changes?.records || undefined} />
            {one.name}
          </button>
        ))}
      </div>
      {changes ? (
        <button
          type="button"
          class="head-chip"
          title="Show the changes"
          onClick={() => {
            S.environment.value = "changes";
          }}
        >
          <span class="state-mark" data-changed="true" />
          {changes} {changes === 1 ? "file" : "files"} changed
        </button>
      ) : null}
    </div>
  );
}

function DesignEnvironment() {
  if (!S.designs.value.length)
    return (
      <section class="env" data-env="design">
        <p class="empty centred">
          {S.summary.value?.trouble ?? 'The project names no design: add one to "designs" in pathfinder.json.'}
        </p>
      </section>
    );
  return (
    <section class="env" data-env="design">
      <DesignTabs />
      <Frames
        active={S.design.value ? `design:${S.design.value}` : null}
        src={key => `/designs/${encodeURIComponent(key.slice("design:".length))}/`}
        title={key => key.slice("design:".length)}
      />
    </section>
  );
}

function LibraryEnvironment() {
  const chosen = S.library.value;
  return (
    <section class="env" data-env="library">
      <div class="env-head tabs" role="tablist" aria-label="Libraries">
        {S.libraries.value.map(one => (
          <button
            key={one.name}
            type="button"
            role="tab"
            class="env-tab"
            aria-selected={one.name === chosen}
            title={one.root}
            onClick={() => {
              S.library.value = one.name;
            }}
          >
            @{one.name}
          </button>
        ))}
      </div>
      {S.libraries.value.length ? (
        <Frames
          active={chosen ? `library:${chosen}` : null}
          src={key => `/libraries/${encodeURIComponent(key.slice("library:".length))}/`}
          title={key => `@${key.slice("library:".length)}`}
        />
      ) : (
        <p class="empty centred">The project loads no library.</p>
      )}
    </section>
  );
}

function SimulationEnvironment() {
  return (
    <section class="env" data-env="simulation">
      <div class="empty centred simulation">
        <Icon name="simulation" size={40} />
        <p>A design run over time against its models, its traces beside its drawing: not built yet.</p>
      </div>
    </section>
  );
}

function Workspace() {
  const env = S.environment.value;
  return (
    <div class="ws" data-threads={S.threadsOpen.value || undefined}>
      <Rail />
      <main class="envs">
        {/* Each environment stays made, so its frames keep their place. */}
        <div class="env-slot" hidden={env !== "design"}>
          <DesignEnvironment />
        </div>
        <div class="env-slot" hidden={env !== "library"}>
          <LibraryEnvironment />
        </div>
        <div class="env-slot" hidden={env !== "changes"}>
          <ChangesEnvironment />
        </div>
        <div class="env-slot" hidden={env !== "simulation"}>
          <SimulationEnvironment />
        </div>
      </main>
      {S.threadsOpen.value ? <ThreadsDrawer /> : null}
      {S.reachable.value ? null : (
        <div class="gone">pf develop is not answering: start it again and this page follows.</div>
      )}
    </div>
  );
}

// --- The viewers tell the workspace ----------------------------------------------
const host: Host = {
  async started(design, comment) {
    await Api.readThreads();
    const one = S.threads.value?.comments.find(c => c.design === design && c.id === comment);
    S.threadsOpen.value = true;
    S.conversation.value = one ? S.conversationKey(one) : null;
  },
  openThreads() {
    S.threadsOpen.value = true;
    S.conversation.value = null;
  },
};
(window as Window & {pfWorkspace?: Host}).pfWorkspace = host;

// --- Where the person is, in the address --------------------------------------------
function readAddress() {
  const [env, name] = decodeURIComponent(location.hash.slice(1)).split("/");
  if (env === "design" || env === "library" || env === "changes" || env === "simulation") S.environment.value = env;
  if (env === "design" && name) S.design.value = name;
  if (env === "library" && name) S.library.value = name;
}
readAddress();
window.addEventListener("hashchange", readAddress);
effect(() => {
  const env = S.environment.value;
  const name = env === "design" ? S.design.value : env === "library" ? S.library.value : null;
  const hash = `#${env}${name ? `/${encodeURIComponent(name)}` : ""}`;
  if (location.hash !== hash) history.replaceState(null, "", hash);
});

// The design in front of the person is the one an agent's `pf mcp` reaches.
effect(() => {
  const design = S.environment.value === "changes" ? S.reviewing.value : S.design.value;
  if (design) Api.focus(design);
});

// --- The theme, the workspace's and every frame's ---------------------------------
try {
  if (localStorage.getItem("pf-theme") === "light") S.theme.value = "light";
} catch (_) {
  /* Storage is optional. */
}
effect(() => {
  const theme = S.theme.value;
  document.documentElement.dataset.theme = theme;
  try {
    localStorage.setItem("pf-theme", theme);
  } catch (_) {
    /* Storage is optional. */
  }
  for (const frame of document.querySelectorAll<HTMLIFrameElement>("iframe.env-frame"))
    try {
      if (frame.contentDocument) frame.contentDocument.documentElement.dataset.theme = theme;
    } catch (_) {
      /* Not yet loaded: it reads the stored theme as it starts. */
    }
});

render(<Workspace />, document.getElementById("workspace")!);
async function poll() {
  await Api.poll();
  setTimeout(poll, 1000);
}
poll();
