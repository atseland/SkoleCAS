// Dokumentlinjen over koden: filnavn, lagringstilstand, Program (åpne og eksporter .py),
// skriftstørrelse og Visning. Ny, Åpne og Lagre av selve dokumentet hører til Arkiv-menyen.
import type { JSX } from "solid-js";
import { t } from "../i18n";
import { FONT_SIZES } from "./pythonSettings";
import PythonFileMenu from "./PythonFileMenu";
import PythonViewMenu from "./PythonViewMenu";

export default function PythonDocumentBar(props: {
  /** Fanene med programmet og de andre filene, med lagringstilstanden. */
  files: JSX.Element;
  fontSize: number;
  onFontSize: (size: number) => void;
  canOpen: boolean;
  onOpen: () => void;
  onExport: () => void;
}) {
  const index = () => FONT_SIZES.indexOf(props.fontSize);
  const step = (delta: number) => {
    const next = FONT_SIZES[index() + delta];
    if (next !== undefined) props.onFontSize(next);
  };
  return (
    <div class="python-docbar">
      <div class="python-file">{props.files}</div>
      <PythonFileMenu canOpen={props.canOpen} onOpen={props.onOpen} onExport={props.onExport} />
      <span class="python-font" role="group" aria-label={t("python.fontSize", { size: props.fontSize })}>
        <button
          type="button"
          aria-describedby="python-font-size"
          aria-disabled={index() <= 0}
          onClick={() => step(-1)}
        >
          <span aria-hidden="true">A−</span>
          <span class="visually-hidden">{t("python.fontSmaller")}</span>
        </button>
        <span id="python-font-size" class="python-font-size">
          {t("python.fontSize", { size: props.fontSize })}
        </span>
        <button
          type="button"
          aria-describedby="python-font-size"
          aria-disabled={index() >= FONT_SIZES.length - 1}
          onClick={() => step(1)}
        >
          <span aria-hidden="true">A+</span>
          <span class="visually-hidden">{t("python.fontLarger")}</span>
        </button>
        <PythonViewMenu />
      </span>
    </div>
  );
}
