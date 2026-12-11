// Besvarelsen som PDF (docs/besvarelse.md, fase 4): «Arbeid / Forhåndsvis PDF» (K10, U3),
// toppteksten (K11, U4), CAS-loggen som vedlegg (Q8) og eksporten. Motoren eier innholdet
// (`delivery_view`, crates/skolecas-api/src/delivery.rs); her ligger bare visningsvalget og
// toppteksten som ikke er sendt ennå. Sidene lages av components/DeliveryPages.tsx, og den samme
// komponenten med samme CSS gir forhåndsvisningen og PDF-en.
import { createSignal } from "solid-js";
import { flushEdits, leavingDocument, onNewDocument, onPendingEdits } from "./documentScope";
import type { DeliveryHeader, DeliveryView } from "./generated/dto";
import { t } from "./i18n";
import { checkBeforeClosing } from "./python/store";
import { change, refresh, stopAnimations } from "./state";
import { inform, warnUser } from "./toast";
import { call, logError, reasonText } from "./transport";

export type DeliveryMode = "work" | "pdf";
/** «Arbeid» eller «Forhåndsvis PDF». */
export const [deliveryMode, setDeliveryMode] = createSignal<DeliveryMode>("work");

export const deliveryApi = {
  view: () => call<DeliveryView>("delivery_view"),
  setHeader: (header: DeliveryHeader) => call<Record<string, never>>("delivery_set_header", header),
  setLog: (attached: boolean) => call<Record<string, never>>("delivery_set_log", { attached }),
};

/** Hvor lenge feltet venter etter siste tastetrykk før toppteksten sendes. */
const SEND_MS = 400;

/** Toppteksten som er skrevet, men ikke bekreftet av motoren. */
const [draft, setDraft] = createSignal<DeliveryHeader>();
/**
 * Den motoren sist bekreftet. Visningen (`saved`) kan ennå være eldre, så et nytt utkast bygger på
 * denne; ellers kunne et felt som nettopp ble sendt, blitt skrevet tilbake til det gamle.
 */
const [confirmed, setConfirmed] = createSignal<DeliveryHeader>();
/** Motoren avviste sist (f.eks. for langt); utkastet står til eleven endrer det. */
const [failure, setFailure] = createSignal<unknown>();
export { failure as headerFailure };
let timer: ReturnType<typeof setTimeout> | undefined;
let sending: Promise<void> | undefined;

/** Toppteksten som vises: utkastet, ellers den motoren sist bekreftet, ellers den fra visningen. */
export const shownHeader = (saved: DeliveryHeader): DeliveryHeader =>
  draft() ?? confirmed() ?? saved;

/**
 * Eleven har skrevet i et felt i toppteksten; `saved` er den visningen sist ga. Under et bytte av
 * oppgave eller dokument stenges feltene (`leavingDocument`), og det som likevel kommer, tas ikke imot.
 */
export function writeHeader(
  saved: DeliveryHeader,
  field: keyof DeliveryHeader,
  text: string,
): boolean {
  if (leavingDocument()) return false;
  checkBeforeClosing();
  setDraft({ ...shownHeader(saved), [field]: text });
  setFailure(undefined);
  clearTimeout(timer);
  timer = setTimeout(() => void flushHeader().catch(() => undefined), SEND_MS);
  return true;
}

/** Send toppteksten nå og vent til motoren har den. Feiler når den avvises; da står den igjen. */
export async function flushHeader(): Promise<void> {
  clearTimeout(timer);
  timer = undefined;
  if (sending) await sending.catch(() => undefined);
  const header = draft();
  if (!header) return;
  sending = deliveryApi.setHeader(header).then(() => undefined);
  try {
    await sending;
  } catch (reason) {
    if (draft() === header) setFailure(reason);
    throw reason;
  } finally {
    sending = undefined;
  }
  setConfirmed(header);
  // Skrev eleven videre underveis, står det nyere utkastet og sendes for seg.
  // oxlint-disable-next-line typescript/no-unnecessary-condition -- `timer` kan være satt på nytt under `await`
  if (draft() === header && !timer) setDraft(undefined);
  void refresh();
}

/** Legg CAS-loggen ved PDF-en, eller ta den bort (Q8). */
export const attachLog = (attached: boolean) => change(deliveryApi.setLog(attached));

// Lagring, åpning, oppgavebytte, eksport og lukking venter på toppteksten; et nytt dokument starter
// uten utkast.
onPendingEdits(flushHeader);
onNewDocument(() => {
  clearTimeout(timer);
  timer = undefined;
  setDraft(undefined);
  setConfirmed(undefined);
  setFailure(undefined);
});

/**
 * Besvarelsen som skrives ut nå. Sidene monteres utenfor appen (`DeliveryPrint`), og `ready` kalles
 * når de er delt i sider.
 */
export const [printing, setPrinting] = createSignal<{
  view: DeliveryView;
  ready: (pages: number) => void;
}>();

let exporting = false;

/** «Eksporter PDF …»: det siste eleven skrev, delt i sider som i forhåndsvisningen, til en fil. */
export async function exportPdf(): Promise<void> {
  if (exporting) return;
  exporting = true;
  try {
    // Glidere som går, stoppes, og det siste de sendte er med; det samme med svar og topptekst
    // som ikke er sendt. Ellers kunne dokumentet endre seg under utskriften (`export.pdfOutdated`).
    await stopAnimations();
    await flushEdits();
    const view = await deliveryApi.view();
    const pages = await new Promise<number>((ready) => setPrinting({ view, ready }));
    // Bare under utskriften: A4 uten marger (sidene har egne marger), og bare sidene vises.
    const page = document.createElement("style");
    page.textContent = "@page { size: A4; margin: 0 }";
    document.head.append(page);
    document.documentElement.classList.add("delivery-printing");
    try {
      const { done } = await call<{ done: boolean }>("export_pdf", {
        revision: view.revision,
        pages,
      });
      if (done) inform(() => t("delivery.exported"));
    } finally {
      page.remove();
      document.documentElement.classList.remove("delivery-printing");
    }
  } catch (reason) {
    logError(reason);
    warnUser(() => t("delivery.exportFailed", { reason: reasonText(reason) }));
  } finally {
    setPrinting(undefined);
    exporting = false;
  }
}
