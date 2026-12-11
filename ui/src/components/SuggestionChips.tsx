// Forslagene under et objekt, på én linje: de som ikke får plass, ligger under «Mer …».
import { createEffect, createSignal, For, onCleanup, onSettled, Show } from "solid-js";
import type { Suggestion } from "../api";
import { t, type Key } from "../i18n";
import ContextMenu from "./ContextMenu";
import { ariaBool } from "../aria";

export default function SuggestionChips(props: {
  suggestions: Suggestion[];
  onPick: (key: string) => void;
}) {
  let line!: HTMLDivElement;
  let more!: HTMLButtonElement;
  /** Fra og med dette forslaget er det ikke plass. */
  const [fitting, setFitting] = createSignal(Infinity);
  const [menu, setMenu] = createSignal<{ x: number; y: number }>();
  const label = (s: Suggestion) => t(`suggest.${s.key}` as Key);
  const pick = (s: Suggestion) => s.available && props.onPick(s.key);
  const overflow = () => props.suggestions.slice(fitting());

  const chips = () => [...line.querySelectorAll<HTMLButtonElement>("[data-suggestion]")];

  /** Mål alle forslagene, og skjul dem som ikke får plass sammen med «Mer …». */
  function measure() {
    const all = chips();
    for (const chip of all) chip.hidden = false;
    more.hidden = false;
    const gap = parseFloat(getComputedStyle(line).columnGap) || 0;
    const width = line.clientWidth;
    const widths = all.map((chip) => chip.offsetWidth);
    const total = widths.reduce((sum, w) => sum + w + gap, -gap);
    let count = all.length;
    if (total > width) {
      let used = more.offsetWidth;
      count = 0;
      while (count < all.length && used + gap + widths[count] <= width) used += gap + widths[count++];
    }
    all.forEach((chip, index) => (chip.hidden = index >= count));
    more.hidden = count === all.length;
    setFitting(count);
  }

  onSettled(() => {
    const observer = new ResizeObserver(measure);
    observer.observe(line);
    onCleanup(() => observer.disconnect());
  });
  // Nye forslag eller et annet språk gir andre bredder.
  createEffect(() => {
    props.suggestions.map(label);
    queueMicrotask(() => line.isConnected && measure());
  });

  return (
    <div ref={line} class="suggestions" role="group" aria-label={t("suggest.label")}>
      <For each={props.suggestions}>
        {(suggestion) => (
          <button
            type="button"
            class="chip"
            data-suggestion={suggestion.key}
            aria-disabled={ariaBool(!suggestion.available)}
            title={suggestion.available ? undefined : t("suggest.later")}
            onClick={() => pick(suggestion)}
          >
            {label(suggestion)}
          </button>
        )}
      </For>
      <button
        ref={more}
        type="button"
        class="chip suggestions-more"
        aria-haspopup="menu"
        hidden
        onClick={(event) => {
          // WebKit gir ikke knapper fokus ved klikk; menyen skal gi det tilbake hit.
          event.currentTarget.focus();
          const box = event.currentTarget.getBoundingClientRect();
          setMenu({ x: box.left, y: box.bottom + 4 });
        }}
      >
        {t("suggest.more")}
      </button>
      <Show when={menu()}>
        {(at) => (
          <ContextMenu
            {...at()}
            label={t("suggest.label")}
            items={overflow().map((s) => ({ label: label(s), run: () => pick(s) }))}
            onClose={() => setMenu(undefined)}
          />
        )}
      </Show>
    </div>
  );
}
