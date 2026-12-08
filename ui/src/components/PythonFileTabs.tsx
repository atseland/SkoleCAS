// Filene i programmet som faner i editorhodet: hovedprogrammet (med et lite ▶ som startfil) og elevens
// andre filer (egne moduler og data som .csv og .txt). Piltastene flytter mellom fanene. «+» åpner et
// lite panel der eleven lager en tom fil eller henter en fra maskinen. Å slette en fil ligger i ⋯-menyen.
import { createSignal, createUniqueId, For, onCleanup, onMount, Show } from "solid-js";
import { t } from "../i18n";

/** Filtypene elevene kan ha ved siden av programmet. */
export const FILE_TYPES = ["py", "csv", "txt", "tsv", "json", "dat"];
const NAME = new RegExp(`^[\\p{L}\\p{N}_\\- ]{1,40}\\.(${FILE_TYPES.join("|")})$`, "u");

/** Feilmeldingen for et filnavn som ikke kan brukes, eller null. */
export function invalidName(name: string, taken: string[]): string | null {
  if (!NAME.test(name)) return t("python.files.badName", { types: FILE_TYPES.map((x) => `.${x}`).join(", ") });
  if (name === "main.py" || taken.some((n) => n.toLowerCase() === name.toLowerCase()))
    return t("python.files.taken", { name });
  return null;
}

export const tabId = (prefix: string, key: string) => `${prefix}-tab-${key === "" ? "main" : encodeURIComponent(key)}`;

export default function PythonFileTabs(props: {
  /** Prefiks for id-ene, så editoren kan peke på fanen den hører til. */
  idPrefix: string;
  panelId: string;
  mainName: string;
  files: string[];
  /** "" er hovedprogrammet. */
  active: string;
  onSelect: (key: string) => void;
  /** Lag en tom fil. Gir en feilmelding hvis navnet ikke kan brukes. */
  onCreate: (name: string) => string | null;
  /** Hent en fil fra maskinen. Gir true når en fil ble lagt til. */
  onImport: () => Promise<boolean>;
}) {
  const [adding, setAdding] = createSignal(false);
  const [problem, setProblem] = createSignal<string | null>(null);
  const inputId = createUniqueId();
  const problemId = createUniqueId();
  let list!: HTMLDivElement;
  let input: HTMLInputElement | undefined;
  let addButton!: HTMLButtonElement;
  let form: HTMLFormElement | undefined;

  const keys = () => ["", ...props.files];
  const label = (key: string) => (key === "" ? props.mainName : key);

  const outside = (event: PointerEvent) => {
    const target = event.target as Node;
    if (adding() && !form?.contains(target) && !addButton.contains(target)) setAdding(false);
  };
  onMount(() => document.addEventListener("pointerdown", outside));
  onCleanup(() => document.removeEventListener("pointerdown", outside));

  function onKeyDown(event: KeyboardEvent) {
    const all = keys();
    const index = all.indexOf(props.active);
    const next: Record<string, number> = {
      ArrowRight: (index + 1) % all.length,
      ArrowLeft: (index - 1 + all.length) % all.length,
      Home: 0,
      End: all.length - 1,
    };
    if (!(event.key in next)) return;
    event.preventDefault();
    props.onSelect(all[next[event.key]]);
    queueMicrotask(() => list.querySelector<HTMLElement>('[aria-selected="true"]')?.focus());
  }

  function create(event: Event) {
    event.preventDefault();
    const found = props.onCreate(input!.value.trim());
    setProblem(found);
    if (found) input!.focus();
    else setAdding(false);
  }

  function cancel() {
    setAdding(false);
    setProblem(null);
    addButton.focus();
  }

  return (
    <>
      <div
        class="python-tabs"
        role="tablist"
        aria-label={t("python.files")}
        ref={list}
        onKeyDown={onKeyDown}
      >
        <For each={keys()}>
          {(key) => (
            <button
              type="button"
              class="fane mono"
              role="tab"
              id={tabId(props.idPrefix, key)}
              aria-selected={props.active === key}
              aria-controls={props.panelId}
              tabindex={props.active === key ? 0 : -1}
              title={key === "" ? t("python.files.startFile", { name: props.mainName }) : undefined}
              onClick={() => props.onSelect(key)}
            >
              <Show when={key === ""}>
                <svg class="startfil" viewBox="0 0 24 24" aria-hidden="true">
                  <path d="M8 5v14l11-7z" />
                </svg>
              </Show>
              {label(key)}
              <Show when={key === ""}>
                <span class="skjult"> ({t("python.files.startFileShort")})</span>
              </Show>
            </button>
          )}
        </For>
      </div>
      <button
        ref={addButton}
        type="button"
        class="ikonknapp"
        aria-label={t("python.files.new")}
        title={t("python.files.new")}
        aria-haspopup="dialog"
        aria-expanded={adding()}
        onClick={() => {
          setAdding(!adding());
          setProblem(null);
          if (adding()) queueMicrotask(() => input?.select());
        }}
      >
        <svg class="ik" viewBox="0 0 24 24" aria-hidden="true">
          <path d="M12 5v14M5 12h14" />
        </svg>
      </button>
      <Show when={adding()}>
        <form
          ref={form}
          class="meny python-files-new"
          role="dialog"
          aria-label={t("python.files.new")}
          onSubmit={create}
          onKeyDown={(e) => {
            if (e.key === "Escape") {
              e.preventDefault();
              e.stopPropagation();
              cancel();
            }
          }}
        >
          <label for={inputId}>{t("python.files.name")}</label>
          <input
            ref={input}
            id={inputId}
            class="felt mono"
            value={props.files.some((n) => n === "data.csv") ? "" : "data.csv"}
            autocomplete="off"
            spellcheck={false}
            aria-invalid={problem() !== null}
            aria-describedby={problem() ? problemId : undefined}
          />
          <Show when={problem()}>
            <span id={problemId} class="python-files-problem liten" role="alert">
              {problem()}
            </span>
          </Show>
          <div class="knapperad">
            <button type="submit" class="tekstknapp primar">
              {t("python.files.create")}
            </button>
            <button
              type="button"
              class="tekstknapp kant"
              onClick={() => void props.onImport().then((ok) => ok && setAdding(false))}
            >
              {t("python.files.import")}
            </button>
            <button type="button" class="tekstknapp" onClick={cancel}>
              {t("python.files.cancel")}
            </button>
          </div>
        </form>
      </Show>
    </>
  );
}
