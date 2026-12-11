// «Om SkoleCAS»: versjon, NOTICE, Apache-lisensen og lisensene til skriftene og Python-delen.
// Apache 2.0 4(d) krever at NOTICE vises der appen viser tredjepartsmerknader; det er her.
// Tekstene leses fra filene i repoet (eneste kilde) og bakes inn når appen bygges.
import { For, Show } from "solid-js";
import { version } from "../../package.json";
import LICENSE from "../../../LICENSE?raw";
import NOTICE from "../../../NOTICE?raw";
import fontsTable from "../../../docs/lisenser-skrifter.md?raw";
import pythonTable from "../../../docs/lisenser-python.md?raw";
import { examActive } from "../exam";
import { t } from "../i18n";
import { fail } from "../state";
import { inApp, openNoticeLink } from "../transport";
import Dialog from "./Dialog";

/** Lisenstekstene i `docs/lisenser/`, etter filnavn. */
const texts: Partial<Record<string, string>> = Object.fromEntries(
  Object.entries(
    import.meta.glob<string>("../../../docs/lisenser/*.txt", {
      query: "?raw",
      import: "default",
      eager: true,
    }),
  ).map(([path, text]) => [path.slice(path.lastIndexOf("/") + 1), text]),
);

type Part = { name: string; license: string; text: string };

/** Radene i lisenstabellen i en av `docs/lisenser-*.md`: navn (1. kolonne), lisens (3.) og
 * lisensfilen (4., `lisenser/<fil>`). */
function parts(table: string): Part[] {
  const rows = table
    .split("\n")
    .filter((line) => line.startsWith("|"))
    .map((line) =>
      line
        .slice(1, -1)
        .split("|")
        .map((cell) => cell.trim().replaceAll("`", "")),
    );
  // Overskriftsraden og skillelinjen først.
  return rows.slice(2).map(([name, , license, file]) => {
    const text = texts[file.replace(/^lisenser\//, "")];
    // Tabellen viser til en lisensfil som mangler: en feil i repoet, ikke noe brukeren kan rette.
    if (text === undefined) throw new Error(`docs/${file}`);
    return { name, license, text };
  });
}

const groups = [
  { title: "about.fonts", parts: parts(fontsTable) },
  { title: "about.python", parts: parts(pythonTable) },
] as const;

/** En adresse fra NOTICE. Under eksamen bare som tekst; i appen åpner skallet den i nettleseren. */
function Link(props: { href: string }) {
  return (
    <Show when={!examActive()} fallback={<span class="about-url">{props.href}</span>}>
      <a
        href={props.href}
        target="_blank"
        rel="noopener noreferrer"
        onClick={(event) => {
          if (!inApp) return;
          event.preventDefault();
          openNoticeLink(props.href).catch(fail);
        }}
      >
        {props.href}
      </a>
    </Show>
  );
}

/** Én linje fra NOTICE, med adressene som lenker. */
function NoticeLine(props: { line: string }) {
  // `split` med en gruppe gir annenhver tekst og adresse.
  const pieces = () => props.line.split(/(https:\/\/\S+)/);
  return (
    <p>
      <For keyed={false} each={pieces()}>
        {(piece, i) => (i % 2 ? <Link href={piece()} /> : <>{piece()}</>)}
      </For>
    </p>
  );
}

/** En sammenleggbar lisenstekst. Teksten kan rulles og få fokus med tastaturet. */
function LicenseText(props: { summary: string; text: string }) {
  return (
    <details class="about-license">
      <summary>{props.summary}</summary>
      <pre tabindex="0">{props.text}</pre>
    </details>
  );
}

export default function AboutDialog(props: { onClose: () => void }) {
  const lines = NOTICE.split("\n").filter((line) => line.trim() !== "");
  return (
    <Dialog
      title={t("about.title")}
      onCancel={props.onClose}
      closeLabel={t("about.close")}
      class="about-dialog"
    >
      <div class="wide-form">
        <p class="about-app">
          <strong>SkoleCAS</strong> {t("about.version", { version })}
          <br />
          {t("about.byline")}
        </p>
        <section class="about-notice" aria-label={t("about.notice")}>
          <For each={lines}>{(line) => <NoticeLine line={line} />}</For>
        </section>
        <section>
          <h3>{t("about.license")}</h3>
          <LicenseText summary="Apache License 2.0" text={LICENSE} />
        </section>
        <section>
          <h3>{t("about.thirdParty")}</h3>
          <For each={groups}>
            {(group) => (
              <>
                <h4>{t(group.title)}</h4>
                <For each={group.parts}>
                  {(part) => (
                    <LicenseText summary={`${part.name}: ${part.license}`} text={part.text} />
                  )}
                </For>
              </>
            )}
          </For>
        </section>
        <div class="actions">
          <button type="button" class="primary" onClick={() => props.onClose()}>
            {t("common.close")}
          </button>
        </div>
      </div>
    </Dialog>
  );
}
