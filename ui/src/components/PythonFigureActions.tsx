// Figurlinjen under plott og turtle-tegninger: nummer, Kopier og Lagre.
import { createSignal, type JSX } from "solid-js";
import { t } from "../i18n";

/** Bildet til en figur eller tegning, til Kopier og Lagre. */
export type ImageSource = () => Blob | Promise<Blob>;

/** Figurlinjen: «Figur 1 · Kopier · Lagre». Kopier viser «Kopiert» en liten stund. */
export function FigureActions(props: {
  n: number;
  png: ImageSource;
  onCopy: (n: number, png: ImageSource) => Promise<boolean>;
  onSave: (n: number, png: ImageSource) => void;
  /** «Send til grafikk»; mangler når figuren ikke har noen linjer eller punkter. */
  onSend?: () => void;
  /** Vises foran Kopier og Lagre, for eksempel «Vis ferdig» mens en tegning animeres. */
  children?: JSX.Element;
}) {
  const [copied, setCopied] = createSignal<"yes" | "no" | null>(null);
  let timer: ReturnType<typeof setTimeout> | undefined;
  const copy = async () => {
    const ok = await props.onCopy(props.n, props.png);
    setCopied(ok ? "yes" : "no");
    clearTimeout(timer);
    timer = setTimeout(() => setCopied(null), 2500);
  };
  return (
    <figcaption>
      <span>{t("python.figure", { n: props.n })}</span>
      {props.children}
      <button type="button" class="python-link" onClick={copy}>
        {copied() === "yes" ? t("python.copied") : copied() === "no" ? t("python.copyFailed") : t("python.copy")}
        <span class="visually-hidden"> {t("python.figure", { n: props.n })}</span>
      </button>
      <button type="button" class="python-link" onClick={() => props.onSave(props.n, props.png)}>
        {t("python.saveFigure")}
        <span class="visually-hidden"> {t("python.figure", { n: props.n })}</span>
      </button>
      {props.onSend && (
        <button type="button" class="python-link" onClick={props.onSend}>
          {t("python.send.button")}
          <span class="visually-hidden"> {t("python.figure", { n: props.n })}</span>
        </button>
      )}
    </figcaption>
  );
}
