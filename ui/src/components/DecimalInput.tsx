// Et felt for et desimaltall. Teksten leses av motoren, så punktum er desimaltegn her som ellers,
// og et komma forklares i stedet for å bli godtatt i stillhet.
import { createEffect, createSignal, createUniqueId, Show } from "solid-js";
import { api } from "../api";
import { errorText } from "../i18n";
import { fail } from "../state";
import { newest } from "../queue";

export default function DecimalInput(props: { value: number; onValue: (value: number) => void }) {
  let input!: HTMLInputElement;
  /** Tallet teksten i feltet står for; feltet skrives bare når verdien utenfra er en annen. */
  let read: number | undefined;
  const ask = newest();
  const id = createUniqueId();
  const [problem, setProblem] = createSignal<string>();

  /** En ugyldig tekst stopper innsendingen av skjemaet feltet står i. */
  function show(message: string | undefined) {
    input.setCustomValidity(message ?? "");
    setProblem(message);
  }

  createEffect(() => {
    const value = props.value;
    if (Object.is(value, read)) return;
    read = value;
    input.value = String(value);
    show(undefined);
  });

  async function check() {
    const current = ask();
    try {
      const reply = await api.numberFields([input.value]);
      if (!current()) return;
      if (!reply.values) return show(reply.error ? errorText(reply.error) : undefined);
      show(undefined);
      read = reply.values[0];
      props.onValue(read);
    } catch (reason) {
      fail(reason);
    }
  }

  return (
    <>
      <input
        ref={input}
        type="text"
        inputmode="decimal"
        class="field"
        autocomplete="off"
        aria-invalid={problem() !== undefined}
        aria-describedby={problem() === undefined ? undefined : id}
        onInput={() => void check()}
      />
      <Show when={problem()}>
        <span id={id} class="error" role="alert">
          {problem()}
        </span>
      </Show>
    </>
  );
}
