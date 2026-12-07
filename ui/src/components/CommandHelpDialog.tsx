// «Kommandohjelp»: alle kommandoer, funksjoner og konstanter, med søk, skrivemåter og eksempler
// som settes inn med ett klikk. Tekstene og søket kommer fra motoren.
import { createEffect, createSignal, For, on, Show } from "solid-js";
import { fieldOf, helpRequest, insertLine, setHelpRequest, type HelpRequest } from "../help";
import { CATEGORIES, helpApi, type Category, type Example, type Help, type HelpItem } from "../helpApi";
import { arrowNav } from "../focus";
import { language, t } from "../i18n";
import { change, fail } from "../state";
import Dialog from "./Dialog";
import { newest } from "../queue";

function Contents(props: { request: HelpRequest }) {
  const python = props.request.python;
  const [query, setQuery] = createSignal(python?.query ?? "");
  // Fra Python-editoren gjelder bare Python-kategorien; ellers vises den ikke (eksempler har ingen plass å havne).
  const [category, setCategory] = createSignal<Category | null>(python ? "python" : null);
  const [items, setItems] = createSignal<HelpItem[]>([]);
  const [selected, setSelected] = createSignal(props.request.topic);
  const [details, setDetails] = createSignal<Help[]>([]);
  const [problem, setProblem] = createSignal<string>();
  const search = newest();
  const lookup = newest();
  let list!: HTMLUListElement;

  createEffect(
    on([query, category, language], ([text, kind, lang], previous) => {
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
    }),
  );

  createEffect(
    on([selected, language], ([name, lang]) => {
      const current = lookup();
      setProblem(undefined);
      if (!name) return setDetails([]);
      helpApi
        .command(name, lang)
        .then((found) => current() && setDetails(found))
        .catch(fail);
    }),
  );

  async function insert(entry: Help, example: Example) {
    if (python) {
      setHelpRequest(undefined);
      // Dialogen gir fokus tilbake først; deretter settes eksempelet inn i editoren.
      return void requestAnimationFrame(() => python.insert(example.line));
    }
    const origin = props.request.origin;
    const field = origin?.isConnected ? fieldOf(origin) : example.fields[0];
    let prepared;
    try {
      prepared = await helpApi.example(entry.id, example.index, field, language());
    } catch (reason) {
      return setProblem(String(reason));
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
      ? t(`help.group.${all[index].group!}`)
      : t(`help.category.${all[index].category}`);
  };

  return (
    <div class="help">
      <div class="help-search">
        <input
          type="search"
          class="field"
          aria-label={t("help.search")}
          placeholder={t("help.search")}
          value={query()}
          onInput={(e) => setQuery(e.currentTarget.value)}
          onKeyDown={(event) => {
            if (event.key !== "ArrowDown" && event.key !== "Enter") return;
            event.preventDefault();
            list.querySelector<HTMLElement>("button")?.focus();
          }}
          autocomplete="off"
          spellcheck={false}
        />
        <Show when={!python}>
        <select
          aria-label={t("help.category")}
          value={category() ?? ""}
          onChange={(e) => setCategory((e.currentTarget.value || null) as Category | null)}
        >
          <option value="">{t("help.all")}</option>
          <For each={CATEGORIES.filter((c) => c !== "python")}>
            {(c) => <option value={c}>{t(`help.category.${c}`)}</option>}
          </For>
        </select>
        </Show>
      </div>
      <p class="visually-hidden" aria-live="polite">
        {t("help.found", { n: items().length })}
      </p>
      <div class="help-body">
        <ul ref={list} class="help-list" aria-label={t("help.list")} onKeyDown={arrowNav}>
          <For each={items()}>
            {(item, index) => (
              <li>
                <Show when={heading(index())}>{(title) => <h3>{title()}</h3>}</Show>
                <button
                  type="button"
                  aria-current={selected() === item.id}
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
        <div class="help-detail" tabindex="0" role="region" aria-label={t("help.detail")}>
          <For each={details()} fallback={<p class="hint">{t("help.choose")}</p>}>
            {(entry) => (
              <article>
                <h3>{entry.name}</h3>
                <p class="help-meta">
                  <span class="badge">{t(`help.category.${entry.category}`)}</span>
                  <Show when={entry.aliases.length > 0}>
                    <span>{t("help.aliases", { names: entry.aliases.join(", ") })}</span>
                  </Show>
                </p>
                <p>{entry.description}</p>
                <h4>{t("help.syntax")}</h4>
                <ul class="help-syntax">
                  <For each={entry.signatures}>
                    {(signature) => (
                      <li>
                        <code>{signature.label}</code>
                        <span>{signature.fields.map((f) => t(`panel.${f}`)).join(", ")}</span>
                      </li>
                    )}
                  </For>
                </ul>
                <h4>{t("help.examples")}</h4>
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
                          class="chip"
                          aria-label={t("help.insertExample", { example: example.line.split("\n")[0] })}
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
      <div class="actions">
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
        <Dialog title={t("help.title")} onCancel={() => setHelpRequest(undefined)}>
          <Contents request={request} />
        </Dialog>
      )}
    </Show>
  );
}
