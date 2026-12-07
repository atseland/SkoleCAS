// Filene i programmet: hovedprogrammet og elevens andre filer (egne moduler og data som .csv og .txt)
// som faner over editoren. Piltastene flytter mellom fanene. «Ny fil» lager en tom fil eller henter
// en fra maskinen; filer kan slettes med bekreftelse.
import { createSignal, createUniqueId, For, Show } from "solid-js";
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
  onDelete: (name: string) => void;
  /** Lagringstilstanden, for eksempel «Sikkerhetskopiert». */
  status: string;
}) {
  const [adding, setAdding] = createSignal(false);
  const [problem, setProblem] = createSignal<string | null>(null);
  const [confirming, setConfirming] = createSignal(false);
  const inputId = createUniqueId();
  const problemId = createUniqueId();
  let list!: HTMLDivElement;
  let input: HTMLInputElement | undefined;
  let addButton!: HTMLButtonElement;

  const keys = () => ["", ...props.files];
  const label = (key: string) => (key === "" ? props.mainName : key);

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
    <div class="python-files">
      <div class="python-tabs" role="tablist" aria-label={t("python.files")} ref={list} onKeyDown={onKeyDown}>
        <For each={keys()}>
          {(key) => (
            <button
              type="button"
              role="tab"
              id={tabId(props.idPrefix, key)}
              aria-selected={props.active === key}
              aria-controls={props.panelId}
              tabindex={props.active === key ? 0 : -1}
              onClick={() => {
                setConfirming(false);
                props.onSelect(key);
              }}
            >
              {label(key)}
            </button>
          )}
        </For>
      </div>
      <button
        ref={addButton}
        type="button"
        class="python-link"
        aria-expanded={adding()}
        onClick={() => {
          setAdding(!adding());
          setProblem(null);
          if (adding()) queueMicrotask(() => input?.select());
        }}
      >
        <span aria-hidden="true">+ </span>
        {t("python.files.new")}
      </button>
      <span class="python-file-state">{props.status}</span>
      <Show when={props.active !== "" && !adding()}>
        <Show
          when={confirming()}
          fallback={
            <button type="button" class="python-link" onClick={() => setConfirming(true)}>
              {t("python.files.delete", { name: props.active })}
            </button>
          }
        >
          <span class="python-files-confirm" role="group" aria-label={t("python.files.confirmDelete", { name: props.active })}>
            <span>{t("python.files.confirmDelete", { name: props.active })}</span>
            <button
              type="button"
              class="python-link python-danger"
              onClick={() => {
                setConfirming(false);
                props.onDelete(props.active);
              }}
            >
              {t("python.files.deleteYes")}
            </button>
            <button type="button" class="python-link" onClick={() => setConfirming(false)}>
              {t("python.files.cancel")}
            </button>
          </span>
        </Show>
      </Show>
      <Show when={adding()}>
        <form
          class="python-files-new"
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
            value={props.files.some((n) => n === "data.csv") ? "" : "data.csv"}
            autocomplete="off"
            spellcheck={false}
            aria-invalid={problem() !== null}
            aria-describedby={problem() ? problemId : undefined}
          />
          <button type="submit">{t("python.files.create")}</button>
          <button type="button" onClick={() => void props.onImport().then((ok) => ok && setAdding(false))}>
            {t("python.files.import")}
          </button>
          <button type="button" onClick={cancel}>
            {t("python.files.cancel")}
          </button>
          <Show when={problem()}>
            <span id={problemId} class="python-files-problem" role="alert">
              {problem()}
            </span>
          </Show>
        </form>
      </Show>
    </div>
  );
}
