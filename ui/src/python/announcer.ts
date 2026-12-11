// Skjermleserkanalen. Det synlige resultatfeltet er ikke en live region, fordi et program som skriver
// mye ellers ville oversvømmet skjermleseren. I stedet samles utskriften og leses i porsjoner, og
// lange porsjoner oppsummeres. Tallene er utgangspunkt og bør prøves med NVDA, JAWS og VoiceOver.
import { createSignal } from "solid-js";
import { t } from "../i18n";

/** Hvor mye av utskriften som leses: alt, sammendrag (standard) eller bare tilstander. */
export type Verbosity = "all" | "summary" | "status";

/** Porsjonen leses når utskriften har stått stille så lenge … */
const QUIET_MS = 400;
/** … men aldri sjeldnere enn dette mens programmet skriver. */
const MAX_WAIT_MS = 2000;
/** Lengre porsjoner enn dette oppsummeres. */
const MAX_LINES = 5;
const MAX_CHARS = 400;

export function createAnnouncer(verbosity: () => Verbosity) {
  const [polite, setPolite] = createSignal("");
  const [alert, setAlert] = createSignal("");
  let pending = "";
  let quiet: ReturnType<typeof setTimeout> | undefined;
  let deadline: ReturnType<typeof setTimeout> | undefined;

  /** Sett teksten på nytt selv om den er lik forrige gang, så den leses igjen. */
  function speak(set: (text: string) => void, text: string) {
    set("");
    setTimeout(() => set(text), 30);
  }

  function flushOutput() {
    clearTimeout(quiet);
    clearTimeout(deadline);
    quiet = deadline = undefined;
    const text = pending.replace(/\s+$/, "");
    pending = "";
    if (!text) return;
    const lines = text.split("\n");
    const summarise =
      verbosity() === "summary" && (lines.length > MAX_LINES || text.length > MAX_CHARS);
    speak(
      setPolite,
      summarise
        ? t("python.say.lines", { count: lines.length, last: lines[lines.length - 1] })
        : text,
    );
  }

  return {
    /** Teksten i den høflige regionen. */
    politeText: polite,
    /** Teksten i varselregionen (role="alert"). */
    alertText: alert,
    /** Utskrift fra programmet. */
    output(text: string) {
      if (verbosity() === "status") return;
      pending += text;
      clearTimeout(quiet);
      quiet = setTimeout(flushOutput, QUIET_MS);
      deadline ??= setTimeout(flushOutput, MAX_WAIT_MS);
    },
    /** En tilstand, for eksempel «Ferdig». Les først det som venter av utskrift. */
    say(text: string) {
      flushOutput();
      setTimeout(() => speak(setPolite, text), 60);
    },
    /** En feil: leses med en gang. */
    alert(text: string) {
      flushOutput();
      speak(setAlert, text);
    },
    reset() {
      clearTimeout(quiet);
      clearTimeout(deadline);
      quiet = deadline = undefined;
      pending = "";
      setAlert("");
    },
  };
}

export type Announcer = ReturnType<typeof createAnnouncer>;
