// Besvarelsen som PDF (docs/besvarelse.md, fase 4): «Arbeid / Forhåndsvis PDF» (K10, U3),
// toppteksten (K11, U4), CAS-loggen som vedlegg (Q8) og eksporten. Motoren eier innholdet
// (`delivery_view`, crates/skolecas-api/src/delivery.rs); her ligger bare visningsvalget og
// toppteksten som ikke er sendt ennå. Sidene lages av components/DeliveryPages.tsx, og den samme
// komponenten med samme CSS gir forhåndsvisningen og PDF-en.
import { createSignal } from "solid-js";
import { flushEdits, onNewDocument, onPendingEdits } from "./documentScope";
import type { DeliveryHeader, DeliveryView } from "./generated/dto";
import { t } from "./i18n";
import { checkBeforeClosing } from "./python/store";
import { change, refresh } from "./state";
import { inform, warnUser } from "./toast";
import { call, logError } from "./transport";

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
/** Motoren avviste sist (f.eks. for langt); utkastet står til eleven endrer det. */
const [failure, setFailure] = createSignal<unknown>();
export { failure as headerFailure };
let timer: ReturnType<typeof setTimeout> | undefined;
let sending: Promise<void> | undefined;

/** Toppteksten som vises: utkastet, ellers den fra motoren. */
export const shownHeader = (saved: DeliveryHeader): DeliveryHeader => draft() ?? saved;

/** Eleven har skrevet i et felt i toppteksten; `saved` er den motoren sist ga. */
export function writeHeader(saved: DeliveryHeader, field: keyof DeliveryHeader, text: string) {
  checkBeforeClosing();
  setDraft({ ...(draft() ?? saved), [field]: text });
  setFailure(undefined);
  clearTimeout(timer);
  timer = setTimeout(() => void flushHeader().catch(() => undefined), SEND_MS);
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
  // Skrev eleven videre underveis, står det nyere utkastet og sendes for seg.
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
  setFailure(undefined);
});

/**
 * Besvarelsen som skrives ut nå. Sidene monteres utenfor appen (`DeliveryPrint`), og `ready` kalles
 * når de er delt i sider.
 */
export const [printing, setPrinting] = createSignal<{ view: DeliveryView; ready: () => void }>();

let exporting = false;

/** «Eksporter PDF …»: det siste eleven skrev, delt i sider som i forhåndsvisningen, til en fil. */
export async function exportPdf(): Promise<void> {
  if (exporting) return;
  exporting = true;
  try {
    // Svar og topptekst som ikke er sendt, skal være med.
    await flushEdits();
    const view = await deliveryApi.view();
    await new Promise<void>((ready) => setPrinting({ view, ready }));
    // Bare under utskriften: A4 uten marger (sidene har egne marger), og bare sidene vises.
    const page = document.createElement("style");
    page.textContent = "@page { size: A4; margin: 0 }";
    document.head.append(page);
    document.documentElement.classList.add("delivery-printing");
    try {
      const { done } = await call<{ done: boolean }>("export_pdf", { revision: view.revision });
      if (done) inform(() => t("delivery.exported"));
    } finally {
      page.remove();
      document.documentElement.classList.remove("delivery-printing");
    }
  } catch (reason) {
    logError(reason);
    warnUser(() => t("delivery.exportFailed", { reason: String(reason) }));
  } finally {
    setPrinting(undefined);
    exporting = false;
  }
}
