// «Kommandohjelp»: alle kommandoer, funksjoner og konstanter, med søk, skrivemåter og eksempler
// som settes inn med ett klikk. Tekstene og søket kommer fra motoren.
import { createEffect, createSignal, createUniqueId, For, Show } from "solid-js";
import {
  exampleField,
  fieldOf,
  helpRequest,
  insertLine,
  setHelpRequest,
  type HelpRequest,
} from "../help";
import {
  CATEGORIES,
  helpApi,
  type Category,
  type Example,
  type Help,
  type HelpItem,
} from "../helpApi";
import { arrowNav } from "../focus";
import { language, t } from "../i18n";
import { change, fail } from "../state";
import Dialog from "./Dialog";
import { newest } from "../queue";
import type { Field } from "../helpApi";
import { ariaBool } from "../aria";
import { reasonText } from "../transport";

/** Feltene en skrivemåte virker i. Utforsk (`algebra`) er borte; det den tok, tar CAS. */
const fieldNames = (fields: Field[]) =>
  [...new Set(fields.map((f) => (f === "algebra" ? "cas" : f)))]
    .map((f) => t(`panel.${f}`))
    .join(", ");

function Contents(props: { request: HelpRequest }) {
  // oxlint-disable-next-line solid/reactivity -- fast: `Show keyed` lager ny Contents for en ny forespørsel
  const { python, topic } = props.request;
  const [query, setQuery] = createSignal(python?.query ?? "");
  // Fra Python-editoren gjelder bare Python-kategorien; ellers vises den ikke (eksempler har ingen plass å havne).
  const [category, setCategory] = createSignal<Category | null>(python ? "python" : null);
  const [items, setItems] = createSignal<HelpItem[]>([]);
  const [selected, setSelected] = createSignal(topic);
  const [details, setDetails] = createSignal<Help[]>([]);
  const [problem, setProblem] = createSignal<string>();
  const search = newest();
  const lookup = newest();
  const related = newest();
  const [others, setOthers] = createSignal<HelpItem[]>([]);
  const searchId = createUniqueId();
  const categoryId = createUniqueId();
  let list!: HTMLUListElement;

  createEffect(
    () => [query(), category(), language()] as const,
    ([text, kind, lang], previous) => {
      const current = search();
      helpApi
        .list(text, kind, lang)
        .then((found) => {
          if (!current()) return;
          setItems(found);
          // Et nytt søk viser det beste treffet; ved åpning beholdes kommandoen det ble spurt om.
          if (previous || !selected()) setSelected(found[0]?.id);
          queueMicrotask(() =>
            list.querySelector('[aria-current="true"]')?.scrollIntoView({ block: "nearest" }),
          );
        })
        .catch(fail);
    },
  );

  createEffect(
    () => [selected(), language()] as const,
    ([name, lang]) => {
      const current = lookup();
      setProblem(undefined);
      if (!name) return void setDetails([]);
      helpApi
        .command(name, lang)
        .then((found) => current() && setDetails(found))
        .catch(fail);
    },
  );

  // Beslektet: andre kommandoer i samme kategori som den valgte, bare mens det søkes.
  createEffect(
    () => [selected(), query(), language()] as const,
    ([name, text, lang]) => {
      const current = related();
      // Valgt kommando kan komme fra «Beslektet» selv; da beholdes gruppen.
      const kind = (items().find((i) => i.id === name) ?? others().find((i) => i.id === name))
        ?.category;
      if (!name || !kind || text.trim() === "") return void setOthers([]);
      helpApi
        .list("", kind, lang)
        .then((found) => {
          if (!current()) return;
          const shown = new Set(items().map((i) => i.id));
          setOthers(found.filter((i) => !shown.has(i.id)).slice(0, 5));
        })
        .catch(fail);
    },
  );

  async function insert(entry: Help, example: Example) {
    if (python) {
      setHelpRequest(undefined);
      // Dialogen gir fokus tilbake først; deretter settes eksempelet inn i editoren.
      requestAnimationFrame(() => python.insert(example.line));
      return;
    }
    const origin = props.request.origin;
    const field = origin?.isConnected ? fieldOf(origin) : exampleField(example.fields);
    let prepared;
    try {
      prepared = await helpApi.example(entry.id, example.index, field, language());
    } catch (reason) {
      setProblem(reasonText(reason));
      return;
    }
    setHelpRequest(undefined);
    // Objektene eksempelet laget skal vises.
    if (prepared.added.length > 0) await change(Promise.resolve(true));
    // Dialogen gir fokus tilbake først; deretter flyttes det til feltet.
    requestAnimationFrame(() => void insertLine(prepared.line, prepared.field, origin));
  }

  const section = (item: HelpItem) => item.group ?? item.category;

  /** Overskriften foran første kommando i hver del av listen; et søk har ingen deler. */
  const heading = (index: number) => {
    const all = items();
    if (query().trim() !== "") return undefined;
    const here = section(all[index]);
    // Den valgte kategorien står alt over listen.
    if (here === category() || (index > 0 && section(all[index - 1]) === here)) return undefined;
    return all[index].group
      ? t(`help.group.${all[index].group}`)
      : t(`help.category.${all[index].category}`);
  };

  return (
    <div class="help">
      <div class={["help-search", { "uten-kategori": !!python }]}>
        <div class="felt-gruppe">
          <label class="etikett" for={searchId}>
            {t("help.search")}
          </label>
          <span class="soke">
            <svg class="ik" viewBox="0 0 24 24" aria-hidden="true">
              <circle cx="11" cy="11" r="6" />
              <path d="m20 20-4.2-4.2" />
            </svg>
            <input
              id={searchId}
              type="search"
              class="felt tekst"
              placeholder={t("help.placeholder")}
              value={query()}
              onInput={(e) => setQuery(e.currentTarget.value)}
              onKeyDown={(event) => {
                if (event.key !== "ArrowDown" && event.key !== "Enter") return;
                event.preventDefault();
                list.querySelector<HTMLElement>("button")?.focus();
              }}
              autocomplete="off"
              spellcheck="false"
            />
          </span>
        </div>
        <Show when={!python}>
          <div class="felt-gruppe">
            <label class="etikett" for={categoryId}>
              {t("help.category")}
            </label>
            <span class="velg">
              <select
                id={categoryId}
                class="felt tekst"
                value={category() ?? ""}
                onChange={(e) => setCategory((e.currentTarget.value || null) as Category | null)}
              >
                <option value="">{t("help.all")}</option>
                <For each={CATEGORIES.filter((c) => c !== "python")}>
                  {(c) => <option value={c}>{t(`help.category.${c}`)}</option>}
                </For>
              </select>
              <svg class="ik" viewBox="0 0 24 24" aria-hidden="true">
                <path d="m6 9 6 6 6-6" />
              </svg>
            </span>
          </div>
        </Show>
      </div>
      <div class="help-body">
        <nav class="help-nav" aria-label={t("help.list")}>
          <span class="merkelapp" aria-live="polite">
            {t("help.found", { n: items().length })}
          </span>
          <ul ref={list} class="help-list" aria-label={t("help.list")} onKeyDown={arrowNav}>
            <For each={items()}>
              {(item, index) => (
                <li>
                  <Show when={heading(index())}>{(title) => <h3>{title()}</h3>}</Show>
                  <button
                    type="button"
                    aria-current={ariaBool(selected() === item.id)}
                    onClick={() => setSelected(item.id)}
                    onFocus={() => setSelected(item.id)}
                  >
                    {item.name}
                  </button>
                </li>
              )}
            </For>
            <Show when={items().length === 0}>
              <li class="hint">{t("help.noResults")}</li>
            </Show>
          </ul>
          <Show when={others().length > 0}>
            <span class="merkelapp">{t("help.related")}</span>
            <ul class="help-related" aria-label={t("help.related")} onKeyDown={arrowNav}>
              <For each={others()}>
                {(item) => (
                  <li>
                    <button
                      type="button"
                      onClick={() => setSelected(item.id)}
                      onFocus={() => setSelected(item.id)}
                    >
                      {item.name}
                    </button>
                  </li>
                )}
              </For>
            </ul>
          </Show>
        </nav>
        <div class="help-detail" tabindex="0" role="region" aria-label={t("help.detail")}>
          <For each={details()} fallback={<p class="hint">{t("help.choose")}</p>}>
            {(entry) => (
              <article>
                <h3>{entry.name}</h3>
                <p class="help-meta">
                  <span class="merkelapp">{t(`help.category.${entry.category}`)}</span>
                  <Show when={entry.aliases.length > 0}>
                    <span class="liten dempet">
                      {t("help.aliases", { names: entry.aliases.join(", ") })}
                    </span>
                  </Show>
                </p>
                <p>{entry.description}</p>
                <h4 class="gruppetittel">{t("help.syntax")}</h4>
                <ul class="help-syntax">
                  <For each={entry.signatures}>
                    {(signature) => (
                      <li>
                        <code>{signature.label}</code>
                        <span class="liten dempet">{fieldNames(signature.fields)}</span>
                      </li>
                    )}
                  </For>
                </ul>
                <h4 class="gruppetittel">{t("help.examples")}</h4>
                <ul class="help-examples">
                  <For each={entry.examples}>
                    {(example) => (
                      <li>
                        <div>
                          <Show
                            when={entry.category === "python"}
                            fallback={<code data-example>{example.line}</code>}
                          >
                            <pre class="help-code" data-example>
                              <code>{example.line}</code>
                            </pre>
                          </Show>
                          <Show when={example.setup.length > 0}>
                            <span>{t("help.setup", { lines: example.setup.join("; ") })}</span>
                          </Show>
                        </div>
                        <button
                          type="button"
                          class="tekstknapp kant"
                          aria-label={t("help.insertExample", {
                            example: example.line.split("\n")[0],
                          })}
                          onClick={() => void insert(entry, example)}
                        >
                          {t("help.insert")}
                        </button>
                      </li>
                    )}
                  </For>
                </ul>
              </article>
            )}
          </For>
          <Show when={problem()}>
            <p class="error" role="alert">
              {problem()}
            </p>
          </Show>
        </div>
      </div>
      <div class="dialogfot">
        <button type="button" onClick={() => setHelpRequest(undefined)}>
          {t("common.close")}
        </button>
      </div>
    </div>
  );
}

export default function CommandHelpDialog() {
  return (
    <Show when={helpRequest()} keyed>
      {(request) => (
        <Dialog
          title={t("help.title")}
          size="ramme"
          class="kommandohjelp"
          closeLabel={t("help.close")}
          onCancel={() => setHelpRequest(undefined)}
        >
          <Contents request={request} />
        </Dialog>
      )}
    </Show>
  );
}
