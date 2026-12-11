// Objektlisten til en grafikkvisning: alt som kan gjøres med pekeren i visningen, kan gjøres her
// med tastaturet. Beskrivelsene lages i Rust.
import { toolTitle } from "../customTools";
import { createEffect, createSignal, createUniqueId, For, Show } from "solid-js";
import { a11yApi, announce, type A11yObject, type A11yView, type A11yViewId } from "../a11y";
import { api, type Viewport } from "../api";
import { errorText, language, t } from "../i18n";
import { tool } from "../layout";
import { openProperties } from "../selection";
import { calmRevision, change, fail, newGesture, pause } from "../state";
import { picked } from "../tools";
import { track } from "../transport";
import { newest, serial } from "../queue";
import { ariaBool } from "../aria";

/** Oppsummeringen hentes først når det har vært stille så lenge, så dra og animasjon ikke belastes. */
const SETTLE_MS = 600;
/** Finsteget er en så stor del av rutesteget. */
const FINE = 10;

export interface NavigatorProps {
  view: A11yViewId;
  viewport: () => Viewport | undefined;
  selected: () => number | null;
  onSelect: (id: number | null) => void;
  /** Gi det valgte verktøyet et objekt. */
  onPick: (id: number) => void;
  /** Gi det valgte verktøyet et punkt skrevet inn med koordinater. */
  onPoint: (x: number, y: number) => void;
  /** Flytt et punkt eller objekt `delta` (verdensenheter). */
  onMove: (object: A11yObject, delta: [number, number, number], unit: number) => Promise<void>;
  /** Oppsummeringen av visningen, til lerretets beskrivelse. */
  onSummary: (summary: string) => void;
  /** Gir lerretet en måte å åpne listen og gå til første objekt på. */
  register: (enter: () => void) => void;
}

const ARROWS: Partial<Record<string, [number, number, number]>> = {
  ArrowLeft: [-1, 0, 0],
  ArrowRight: [1, 0, 0],
  ArrowUp: [0, 1, 0],
  ArrowDown: [0, -1, 0],
  PageUp: [0, 0, 1],
  PageDown: [0, 0, -1],
};

export default function A11yNavigator(props: NavigatorProps) {
  let root!: HTMLDivElement;
  const id = createUniqueId();
  const [open, setOpen] = createSignal(false);
  const [content, setContent] = createSignal<A11yView>({ summary: "", step: [1, 1], objects: [] });
  const [x, setX] = createSignal("0");
  const [y, setY] = createSignal("0");

  const ask = newest();
  async function load(): Promise<A11yView | undefined> {
    const viewport = props.viewport();
    if (!viewport) return undefined;
    const current = ask();
    const next = await a11yApi.view(props.view, viewport);
    if (current()) {
      setContent(next);
      props.onSummary(next.summary);
      // Listen tegnes fra innholdet; fokus flyttes når den nye listen finnes.
      queueMicrotask(enterNow);
    }
    return next;
  }

  /** Listen er bedt om fra lerretet og venter på innholdet. */
  let entering = false;
  function enterNow() {
    if (!entering || !open()) return;
    entering = false;
    const chosen = root.querySelector<HTMLElement>('[data-a11y-object][aria-pressed="true"]');
    (chosen ?? items().at(0) ?? root.querySelector<HTMLElement>(".a11y-navigator-toggle"))?.focus();
  }

  createEffect(
    () => {
      calmRevision();
      language();
      props.viewport();
      return open() ? 60 : SETTLE_MS;
    },
    (delay) => {
      // Den utsatte hentingen regnes som underveis.
      const done = track();
      const timer = setTimeout(() => {
        void load().catch(fail);
        done();
      }, delay);
      return () => {
        clearTimeout(timer);
        done();
      };
    },
  );

  // Radene følger id-en, så en knapp beholder fokus når beskrivelsen hentes på nytt.
  const ids = () => content().objects.map((o) => o.id);
  const byId = (wanted: number) => content().objects.find((o) => o.id === wanted);
  const items = () => [...root.querySelectorAll<HTMLElement>("[data-a11y-object]")];

  /** Flyttingene gjøres i rekkefølge ut fra ferske verdier, så raske tastetrykk ikke går tapt. */
  const moves = serial();
  const enqueue = (work: (view: A11yView) => Promise<void>) => {
    void moves(async () => {
      const view = await load();
      if (view) await work(view);
      const after = await load();
      const moved = after?.objects.find((o) => o.id === chosen);
      if (moved) announce(moved.description);
    }).catch(fail);
  };
  let chosen = 0;

  // oxlint-disable-next-line solid/reactivity -- registreres én gang; funksjonen kalles som en hendelse (hurtigtast)
  props.register(() => {
    // Hentingen som svarer sist, viser innholdet og flytter fokus dit.
    entering = true;
    setOpen(true);
    void load().catch(fail);
  });

  function move(object: number, direction: [number, number, number], fine: boolean) {
    chosen = object;
    enqueue(async (view) => {
      const found = view.objects.find((o) => o.id === object);
      if (!found?.movable) return;
      const step = view.step.map((s) => (fine ? s / FINE : s));
      const delta: [number, number, number] = [
        direction[0] * step[0],
        direction[1] * step[1],
        direction[2] * step[0],
      ];
      await props.onMove(found, delta, step[0] / 100);
    });
  }

  function slide(
    object: number,
    to: (value: number, min: number, max: number, step: number) => number,
  ) {
    chosen = object;
    pause(object);
    enqueue(async (view) => {
      const slider = view.objects.find((o) => o.id === object)?.slider;
      if (!slider) return;
      const next = to(slider.value, slider.min, slider.max, slider.step);
      await change(
        api.setSlider(object, Math.min(slider.max, Math.max(slider.min, next)), newGesture()),
      );
    });
  }

  function focusAt(at: number) {
    const all = items();
    all[(at + all.length) % all.length]?.focus();
  }

  function keys(event: KeyboardEvent, object: number) {
    if (event.metaKey || event.ctrlKey || event.altKey) return;
    if (event.key === "ContextMenu" || (event.key === "F10" && event.shiftKey)) {
      event.preventDefault();
      openProperties(object);
      return;
    }
    const at = items().indexOf(event.currentTarget as HTMLElement);
    const found = byId(object);
    const direction = ARROWS[event.key];
    const page = event.key === "PageUp" || event.key === "PageDown";
    if (found?.slider) {
      const sign = ["ArrowRight", "ArrowUp", "PageUp"].includes(event.key) ? 1 : -1;
      if (direction) {
        const times = page ? 10 : 1;
        slide(object, (value, _min, _max, step) => value + sign * times * step);
      } else if (event.key === "Home") slide(object, (_v, min) => min);
      else if (event.key === "End") slide(object, (_v, _min, max) => max);
      else return;
    } else if (direction && props.selected() === object && found?.movable) {
      if (page && props.view !== "graphics3d") return;
      move(object, direction, event.shiftKey);
    } else if (event.key === "ArrowDown" || event.key === "ArrowRight") focusAt(at + 1);
    else if (event.key === "ArrowUp" || event.key === "ArrowLeft") focusAt(at - 1);
    else if (event.key === "Home") focusAt(0);
    else if (event.key === "End") focusAt(-1);
    else if (event.key === "Escape" && props.selected() === object) {
      props.onSelect(null);
      announce(t("a11y.released"));
    } else return;
    event.preventDefault();
    event.stopPropagation();
  }

  function choose(object: A11yObject) {
    if (tool() !== "move") return props.onPick(object.id);
    const on = props.selected() !== object.id;
    props.onSelect(on ? object.id : null);
    if (!on) announce(t("a11y.released"));
    else if (object.movable) announce(t("a11y.grabbed", { name: object.name }));
    else announce(t("a11y.chosen", { name: object.name }));
  }

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    let read;
    try {
      read = await api.numberFields([x(), y()]);
    } catch (reason) {
      return fail(reason);
    }
    if (read.values) props.onPoint(read.values[0], read.values[1]);
    else if (read.error?.code === "decimalComma") announce(errorText(read.error));
    else announce(t("a11y.badCoordinates"));
  }

  return (
    <div
      ref={root}
      class={["a11y-navigator", { open: open() }]}
      onFocusOut={(event) => {
        const next = event.relatedTarget;
        // Et klikk utenfor eller Tab videre lukker listen; en dialog fra verktøyet eller egenskapene gjør det ikke.
        if (
          next instanceof Node &&
          !root.contains(next) &&
          !(next instanceof Element && next.closest("dialog, .egenskaper"))
        ) {
          setOpen(false);
        }
      }}
      onKeyDown={(event) => {
        if (event.key !== "Escape" || event.defaultPrevented || tool() !== "move" || !open())
          return;
        event.preventDefault();
        setOpen(false);
        root.querySelector<HTMLElement>(".a11y-navigator-toggle")?.focus();
      }}
    >
      <button
        type="button"
        class="a11y-navigator-toggle"
        aria-expanded={ariaBool(open())}
        aria-controls={open() ? id : undefined}
        onClick={() => setOpen(!open())}
      >
        {t("a11y.objects")}
      </button>
      <Show when={open()}>
        <div class="a11y-navigator-panel" id={id}>
          <p class="a11y-summary">{content().summary}</p>
          <Show when={tool() !== "move"}>
            <p class="hint">{t("a11y.toolHelp", { tool: toolTitle(tool()) })}</p>
            <form class="a11y-coordinates" onSubmit={(event) => void submit(event).catch(fail)}>
              <label>
                x
                <input
                  type="text"
                  class="field"
                  inputmode="decimal"
                  value={x()}
                  onInput={(e) => setX(e.currentTarget.value)}
                />
              </label>
              <label>
                y
                <input
                  type="text"
                  class="field"
                  inputmode="decimal"
                  value={y()}
                  onInput={(e) => setY(e.currentTarget.value)}
                />
              </label>
              <button type="submit" class="chip">
                {t("a11y.usePoint")}
              </button>
            </form>
          </Show>
          <ul class="a11y-list" aria-label={t("a11y.list")}>
            <For each={ids()}>
              {(object) => {
                const found = () => byId(object);
                return (
                  <Show when={found()}>
                    {(o) => (
                      <li>
                        <Show
                          when={tool() === "move" && o().slider}
                          fallback={
                            <button
                              type="button"
                              data-a11y-object={object}
                              aria-pressed={ariaBool(
                                tool() === "move"
                                  ? props.selected() === object
                                  : picked().includes(object),
                              )}
                              onClick={() => choose(o())}
                              onKeyDown={(event) => keys(event, object)}
                            >
                              {o().description}
                            </button>
                          }
                        >
                          {(slider) => (
                            <div
                              class="a11y-slider"
                              role="slider"
                              tabindex="0"
                              data-a11y-object={object}
                              aria-label={t("slider.label", { name: o().name })}
                              aria-valuemin={slider().min}
                              aria-valuemax={slider().max}
                              aria-valuenow={slider().value}
                              aria-valuetext={o().description}
                              onKeyDown={(event) => keys(event, object)}
                            >
                              {o().description}
                            </div>
                          )}
                        </Show>
                      </li>
                    )}
                  </Show>
                );
              }}
            </For>
          </ul>
          <p class="hint">{t(props.view === "graphics3d" ? "a11y.keys3d" : "a11y.keys")}</p>
        </div>
      </Show>
    </div>
  );
}
