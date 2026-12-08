/* The UI SDK's own elements the viewer uses as they come (the toolbar and
 * its toggles, the composer's text), defined once on import and typed for
 * JSX. Its value is what the reader chose; a press or
 * a key changes it through the element, which reports the change (to the
 * page as an event, to an agent as the reader's), and the page turns the
 * event into an action.
 */
import "@ui-sdk/web/toggle";
import "@ui-sdk/web/textarea";
import "@ui-sdk/web/toolbar";
import type {HTMLAttributes} from "preact";

/** What a value change carries: the value, and why it changed. */
export type ValueChangeEvent<T> = CustomEvent<{value: T; reason?: string}>;
type ElementProps = HTMLAttributes<HTMLElement>;
declare module "preact" {
  namespace JSX {
    interface IntrinsicElements {
      "ui-toolbar": ElementProps;
      "ui-toolbar-button": ElementProps;
      "ui-toggle-group": ElementProps & {
        value?: string[];
        deselectable?: "false";
        onvaluechange?: (event: ValueChangeEvent<string[]>) => void;
      };
      "ui-toggle": ElementProps & {value: string; disabled?: boolean};
      "ui-textarea": ElementProps & {onvaluechange?: (event: ValueChangeEvent<string>) => void};
    }
  }
}
