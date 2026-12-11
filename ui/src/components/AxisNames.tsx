// Aksenavnene i grafikken: en boks ved enden av hver akse som eleven kan skrive i. Motoren velger
// navn og plass (`axis` på tekstene i tegnelisten, tomt navn gir x og y); her ligger bare
// redigeringen. Lerretet tegner ikke disse tekstene, og eksporter tegner dem som vanlig tekst.
// Navnet lagres som de andre innstillingene (`xLabel`/`yLabel`, `applySettings`).
import { createMemo, createSignal, For, Show } from "solid-js";
import type { DrawItem, DrawList } from "../api";
import { t } from "../i18n";
import { tool } from "../layout";
import { applySettings, docSettings } from "../prefs";
import { toScreen, type Camera, type Size } from "../render";
import { fail } from "../state";
import { leftWithWindow } from "../windowFocus";

type NameItem = Extract<DrawItem, { type: "text" }> & { axis: "x" | "y" };
type Axis = NameItem["axis"];

const MAX_LENGTH = 40;
/** Motorens mål for tekstbredden (grid.rs); høyre kant på x-navnet regnes herfra. */
const CHAR_PX = 8;
const PAD_PX = 5;
/** Avstanden fra grunnlinjen opp til toppen av boksen. */
const ABOVE_BASELINE_PX = 17;

export default function AxisNames(props: {
  view: "graphics" | "graphics2";
  list: DrawList;
  camera: Camera;
  size: Size;
}) {
  const names = createMemo(() =>
    props.list.items.filter((i): i is NameItem => i.type === "text" && i.axis !== undefined),
  );
  const [editing, setEditing] = createSignal<Axis>();
  const [draft, setDraft] = createSignal("");
  const buttons: Partial<Record<Axis, HTMLButtonElement>> = {};

  async function save(axis: Axis, shown: string, value: string) {
    const text = value.trim();
    // Uendret (eller tomt der standardnavnet allerede står) er ikke et angresteg verdt.
    if (text === shown) return;
    const key = axis === "x" ? "xLabel" : "yLabel";
    const settings = docSettings();
    await applySettings({
      ...settings,
      [props.view]: { ...settings[props.view], [key]: text },
    }).catch(fail);
  }

  function start(axis: Axis, shown: string) {
    setDraft(shown);
    setEditing(axis);
  }

  function finish(axis: Axis, shown: string, keep: boolean) {
    // Blur etter Enter eller Escape kommer når boksen er borte; da er det ingenting å lagre.
    if (editing() !== axis) return;
    const value = draft();
    setEditing(undefined);
    if (keep) void save(axis, shown, value);
  }

  const focusButton = (axis: Axis) => buttons[axis]?.focus();

  return (
    <div class={["axis-names", { clickable: tool() === "move" }]}>
      <For each={["x", "y"] as const}>
        {(axis) => {
          const item = () => names().find((i) => i.axis === axis);
          return (
            <Show when={item()}>
              {(found) => {
                const at = () => toScreen(props.camera, props.size, found().pos);
                const style = () => {
                  const [x, y] = at();
                  const top = `${y - ABOVE_BASELINE_PX}px`;
                  // x-navnet står ved høyre kant og vokser mot venstre.
                  return axis === "x"
                    ? {
                        top,
                        right: `${props.size.width - x - found().text.length * CHAR_PX - PAD_PX}px`,
                      }
                    : { top, left: `${x - PAD_PX - 1}px` };
                };
                const label = () => t(axis === "x" ? "prefs.xLabel" : "prefs.yLabel");
                return (
                  <div
                    class={["axis-name", { editing: editing() === axis }]}
                    data-axis={axis}
                    style={style()}
                  >
                    <Show
                      when={editing() === axis}
                      fallback={
                        <button
                          type="button"
                          ref={(el) => (buttons[axis] = el)}
                          aria-label={t("graphics.axisEdit", { axis: label(), name: found().text })}
                          title={t("graphics.axisEditTitle")}
                          onClick={() => start(axis, found().text)}
                        >
                          {found().text}
                        </button>
                      }
                    >
                      <input
                        type="text"
                        maxlength={MAX_LENGTH}
                        size={Math.max(3, draft().length + 1)}
                        aria-label={label()}
                        value={draft()}
                        ref={(el) =>
                          queueMicrotask(() => {
                            el.focus();
                            el.select();
                          })
                        }
                        onInput={(e) => setDraft(e.currentTarget.value)}
                        onKeyDown={(e) => {
                          if (e.key !== "Enter" && e.key !== "Escape") return;
                          // Tastene er ferdige her; verken verktøyene eller lerretet skal se dem.
                          e.preventDefault();
                          e.stopPropagation();
                          finish(axis, found().text, e.key === "Enter");
                          // Knappen lages på nytt når redigeringen slutter; den finnes etter tegningen.
                          queueMicrotask(() => focusButton(axis));
                        }}
                        // Vindusbytte lagrer ikke; navnet blir stående i boksen.
                        onBlur={(e) => !leftWithWindow(e) && finish(axis, found().text, true)}
                      />
                    </Show>
                  </div>
                );
              }}
            </Show>
          );
        }}
      </For>
    </div>
  );
}
