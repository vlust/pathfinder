/* The pictures controls and marks are drawn with, as components: strokes
 * on a 16-unit square, named in ui.ts's tables.
 */
import {useEffect, useState} from "preact/hooks";
import {ICONS, MARKS} from "./ui.ts";

export type PictureName = keyof typeof ICONS | keyof typeof MARKS;

/** A picture on its own, for a word or a count beside it to name. */
export function Picture({name, class: className}: {name: PictureName; class?: string}) {
  const d = (ICONS as Record<string, string>)[name] || (MARKS as Record<string, string>)[name];
  return d ? (
    <svg viewBox="0 0 16 16" aria-hidden="true" class={className}>
      <path d={d} />
    </svg>
  ) : null;
}

/** A control that is a picture, named for a reader who cannot see it;
 * any `count` is shown beside it. */
export function Icon({
  name,
  label,
  title = label,
  class: className,
  count,
  onClick,
  ...rest
}: {
  name: PictureName;
  label: string;
  title?: string;
  class?: string;
  count?: string;
  onClick: () => void;
} & Record<string, unknown>) {
  return (
    <button
      class={className ? `icon ${className}` : "icon"}
      type="button"
      aria-label={label}
      title={title}
      onClick={onClick}
      {...rest}
    >
      <Picture name={name} />
      {count === undefined ? null : <span>{count}</span>}
    </button>
  );
}

// Expand the existing drawing so its camera, selection and tools stay intact.
export function Fullscreen({target, disabled = false}: {target: string; disabled?: boolean}) {
  const [active, setActive] = useState(false);
  useEffect(() => {
    const sync = () => setActive(document.fullscreenElement?.id === target);
    document.addEventListener("fullscreenchange", sync);
    return () => document.removeEventListener("fullscreenchange", sync);
  }, [target]);
  if (!document.fullscreenEnabled) return null;
  return (
    <Icon
      name={active ? "shrink" : "fullscreen"}
      class="fullscreen"
      label={active ? "Exit fullscreen" : "Fullscreen"}
      disabled={disabled && !active}
      onClick={() => {
        if (active) document.exitFullscreen();
        else document.getElementById(target)?.requestFullscreen();
      }}
    />
  );
}
