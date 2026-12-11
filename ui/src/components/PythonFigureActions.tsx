// Knappene under en figur eller tegning: Kopier, Lagre … og Send til CAS og grafikk. Tekstknapper uten kant,
// slik figurkortet i designet har dem. «Vis ferdig» (turtle) står foran når tegningen animeres.
import { createSignal } from "solid-js";
import type { JSX } from "@solidjs/web";
import { t } from "../i18n";

/** Bildet til en figur eller tegning, til Kopier og Lagre. */
export type ImageSource = () => Blob | Promise<Blob>;

const Icon = (props: { d: string }) => (
  <svg class="ik ik-s" viewBox="0 0 24 24" aria-hidden="true">
    <path d={props.d} />
  </svg>
);

/** Kopier viser «Kopiert» en liten stund. */
export function FigureActions(props: {
  n: number;
  png: ImageSource;
  onCopy: (n: number, png: ImageSource) => Promise<boolean>;
  onSave: (n: number, png: ImageSource) => void;
  /** «Send til CAS og grafikk»; mangler når figuren ikke har noen linjer eller punkter. */
  onSend?: () => void;
  /** Vises foran Kopier og Lagre, for eksempel «Vis ferdig» mens en tegning animeres. */
  children?: JSX.Element;
}) {
  const [copied, setCopied] = createSignal<"yes" | "no" | null>(null);
  let timer: ReturnType<typeof setTimeout> | undefined;
  // Feiler kopieringen på noen måte, viser knappen «Kopiering feilet»; avvisningen forsvinner ikke.
  const copy = async () => {
    const ok = await props.onCopy(props.n, props.png).catch(() => false);
    setCopied(ok ? "yes" : "no");
    clearTimeout(timer);
    timer = setTimeout(() => setCopied(null), 2500);
  };
  const figure = () => <span class="visually-hidden"> {t("python.figure", { n: props.n })}</span>;
  return (
    <div class="knapperad python-figure-actions">
      {props.children}
      <button type="button" class="tekstknapp" onClick={() => void copy()}>
        <Icon d="M8 8h12v12H8zM16 8V6a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v8a2 2 0 0 0 2 2h2" />
        {copied() === "yes"
          ? t("python.copied")
          : copied() === "no"
            ? t("python.copyFailed")
            : t("python.copy")}
        {figure()}
      </button>
      <button type="button" class="tekstknapp" onClick={() => props.onSave(props.n, props.png)}>
        <Icon d="M12 4v11M7 10l5 5 5-5M5 20h14" />
        {t("python.saveFigure")}
        {figure()}
      </button>
      {props.onSend && (
        <button type="button" class="tekstknapp" aria-haspopup="dialog" onClick={props.onSend}>
          <Icon d="M5 12h14M13 6l6 6-6 6" />
          {t("python.send.button")}
          {figure()}
        </button>
      )}
    </div>
  );
}
