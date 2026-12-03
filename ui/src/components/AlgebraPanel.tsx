import { createSignal, For, onMount, Show } from "solid-js";
import { api, type InputResult, type ObjectDto } from "../api";
import Formula from "./Formula";

type InputError = Extract<InputResult, { status: "error" }> & { source: string };

export default function AlgebraPanel(props: { onChange: () => void }) {
  const [input, setInput] = createSignal("");
  const [objects, setObjects] = createSignal<ObjectDto[]>([]);
  const [error, setError] = createSignal<InputError>();
  const [failure, setFailure] = createSignal<string>();
  let busy = false;

  const fail = (reason: unknown) => setFailure(`Får ikke kontakt med SkoleCAS-motoren: ${reason}`);

  const refresh = async () => setObjects(await api.objects());

  onMount(() => void refresh().catch(fail));

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    const source = input();
    if (busy || source.trim() === "") return;
    busy = true;
    try {
      const result = await api.evalInput(source);
      setFailure(undefined);
      if (result.status === "error") {
        setError({ ...result, source });
      } else {
        setError(undefined);
        setInput("");
        await refresh();
        props.onChange();
      }
    } catch (reason) {
      fail(reason);
    } finally {
      busy = false;
    }
  }

  return (
    <aside class="panel algebra">
      <h2>Algebra</h2>
      <ol class="objects">
        <For each={objects()}>
          {(object) => (
            <li title={object.text}>
              <Formula latex={object.latex} />
            </li>
          )}
        </For>
      </ol>
      <Show when={error()}>
        {(e) => (
          <div class="error" role="alert">
            <p>{e().message}</p>
            <code>
              {e().source.slice(0, e().start)}
              <mark>{e().source.slice(e().start, e().end) || " "}</mark>
              {e().source.slice(e().end)}
            </code>
          </div>
        )}
      </Show>
      <Show when={failure()}>
        <p class="error" role="alert">
          {failure()}
        </p>
      </Show>
      <form class="input-row" onSubmit={submit}>
        <input
          type="text"
          value={input()}
          onInput={(e) => setInput(e.currentTarget.value)}
          placeholder="Skriv inn, f.eks. f(x) = x^2"
          aria-label="Inntasting"
          autocomplete="off"
          autocapitalize="off"
          spellcheck={false}
          autofocus
        />
        <button type="submit">Legg til</button>
      </form>
    </aside>
  );
}
