/* The workspace owns the theme for all its frames. Standalone pages use
 * the same button and system preference. */
import {signal} from "@preact/signals";
import {followTheme} from "./workspace/viewer.ts";

type Theme = "light" | "dark";
export const theme = signal<Theme>("dark");

// A manual choice lasts through reloads in this tab, until the system changes.
const override = "pf-theme-override";
function choose(next: Theme) {
  theme.value = next;
  try {
    if (systemTheme() === next) sessionStorage.removeItem(override);
    else sessionStorage.setItem(override, next);
  } catch (_) {
    /* File previews can run with storage disabled. */
  }
}

const preference = "(prefers-color-scheme: dark)";
const systemTheme = (): Theme => (matchMedia(preference).matches ? "dark" : "light");

export function startTheme(changed?: () => void) {
  const embedded = followTheme(next => {
    theme.value = next;
  });
  if (!embedded) {
    theme.value = systemTheme();
    try {
      const saved = sessionStorage.getItem(override);
      if (saved === "light" || saved === "dark") choose(saved);
    } catch (_) {
      /* Storage is optional. */
    }
    const system = matchMedia(preference);
    system.addEventListener("change", () => choose(systemTheme()));
  }
  theme.subscribe(next => {
    document.documentElement.dataset.theme = next;
    changed?.();
  });
  return embedded;
}

export function ThemeButton() {
  const other = theme.value === "light" ? "dark" : "light",
    label = `Switch to ${other} theme`;
  return (
    <button
      id="theme"
      type="button"
      class="theme-toggle"
      aria-label={label}
      title={label}
      onClick={() => choose(other)}
    >
      <svg class="theme-sun" viewBox="0 0 16 16" aria-hidden="true">
        <circle cx="8" cy="8" r="3" />
        <path d="M8 1v1M8 14v1M1 8h1M14 8h1M3 3l1 1M12 12l1 1M3 13l1-1M12 4l1-1" />
      </svg>
      <svg class="theme-moon" viewBox="0 0 16 16" aria-hidden="true">
        <path d="M13.5 9.5A6 6 0 0 1 6.5 2.5a6 6 0 1 0 7 7Z" />
      </svg>
    </button>
  );
}
