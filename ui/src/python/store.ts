// Alt Python-delappen lagrer eller henter utenfra: programmet i den valgte oppgaven (som hører til
// dokumentet i Rust; ett per oppgave), filvelgere og eksport (Rust åpner systemets dialoger), og
// bildekopiering. Panelet bruker bare denne modulen; visningsvalgene ligger i
// `AppSettings.python` (se components/pythonSettings.ts). Ingenting havner i `localStorage`: koden
// bor bare i dokumentet, så eksamensmodus og «Ny» virker som for resten av appen.
import { onNewDocument, onPendingEdits } from "../documentScope";
import type { Done, PythonCode, PythonOpened } from "../generated/dto";
import { coalescing } from "../queue";
import { refresh } from "../state";
import { call, logError } from "../transport";

/** Navnet programmet har når det eksporteres. */
export const MAIN_FILE = "main.py";

const api = {
  code: () => call<PythonCode>("python_code"),
  setCode: (text: string) => call<Record<string, never>>("python_set_code", { text }),
  open: () => call<PythonOpened>("python_open_file"),
  exportFile: (name: string, text: string) => call<Done>("python_export_file", { name, text }),
  saveBytes: (name: string, base64: string) => call<Done>("python_save_bytes", { name, base64 }),
};

// -- Programmet ---------------------------------------------------------------------------------

/** Programmet Rust avviste sist (og avvisningen), til et nyere er lagret. Programmet i panelet er
 * da nyere enn dokumentet: det ligger her så det ikke går tapt om panelet bygges opp på nytt. */
let rejected: { text: string; reason: unknown } | null = null;

/** Programmet i oppgaven; `null` når den ikke har Python ennå. Et avvist utkast går foran. */
export async function loadPython(): Promise<string | null> {
  if (rejected) return rejected.text;
  const text = (await api.code()).text;
  return text === "" ? null : text;
}

/** Er det et utkast Rust har avvist, som ikke er lagret i dokumentet? */
export const pythonRejected = () => rejected !== null;

// -- Lukking ----------------------------------------------------------------------------------
// Rust avgjør alene om vinduet kan lukkes uten spørsmål, og ser bare sitt eget dokument. Panelet
// sender endringene litt etter at eleven skrev dem, så når panelet har vært i bruk, skal skallet
// la grensesnittet sende det som venter og sjekke før vinduet lukkes (se CloseDialog).

let closeCheck: "off" | "asking" | "on" = "off";

/** Be skallet sjekke grensesnittet før lukking. Prøver igjen til skallet har fått det. */
export function checkBeforeClosing() {
  if (closeCheck !== "off") return;
  closeCheck = "asking";
  call("check_before_closing").then(
    () => void (closeCheck = "on"),
    (reason) => {
      logError(reason);
      closeCheck = "off";
      setTimeout(checkBeforeClosing, 1000);
    },
  );
}

const send = coalescing(async (text: string) => {
  try {
    await api.setCode(text);
  } catch (reason) {
    // Utkastet beholdes; feilen leveres til den som ba om lagringen og til alle som venter på den.
    rejected = { text, reason };
    return;
  }
  rejected = null;
  // Dokumentet er blitt ulagret; vis det i topplinjen.
  await refresh();
});

/** Lagre programmet. Samles, så bare det nyeste sendes når flere kommer tett. Feiler med Rusts
 * melding når programmet avvises (for stort). */
export async function savePython(text: string): Promise<void> {
  await send(text);
  if (rejected) throw rejected.reason;
}

/** Løses når alt som er bedt lagret, er lagret. Feiler så lenge det nyeste utkastet er avvist. */
export async function pythonSaved(): Promise<void> {
  await send.idle();
  if (rejected) throw rejected.reason;
}

// Lagring, åpning og lukking venter på det som er sendt; et nytt dokument kaster det som står i kø.
onPendingEdits(pythonSaved);
onNewDocument(() => {
  send.drop();
  rejected = null;
});

// -- Filvelger og eksport ----------------------------------------------------------------------

export interface OpenedFile {
  name: string;
  text: string;
}

/** Be eleven velge et program i systemets dialog. `null` når valget avbrytes. Feiler med en
 * melding når fila ikke kan brukes (størrelse, ikke tekst). */
export async function openFile(): Promise<OpenedFile | null> {
  const opened = await api.open();
  return opened.cancelled ? null : { name: opened.name, text: opened.text };
}

/** Lagre programmet som tekstfil der eleven velger. */
export async function exportFile(name: string, text: string): Promise<boolean> {
  return (await api.exportFile(name, text)).done;
}

/** Lagre en binærfil, for eksempel et bilde programmet har laget. */
export async function saveBytes(name: string, bytes: Uint8Array | Blob): Promise<boolean> {
  const data = bytes instanceof Blob ? new Uint8Array(await bytes.arrayBuffer()) : bytes;
  let binary = "";
  for (let i = 0; i < data.length; i += 0x8000)
    binary += String.fromCharCode(...data.subarray(i, i + 0x8000));
  return (await api.saveBytes(name, btoa(binary))).done;
}

/** Legg et PNG-bilde på utklippstavla. Gir false når nettleseren eller webviewen ikke tillater det. */
export async function copyImage(png: Blob | Promise<Blob>): Promise<boolean> {
  try {
    // Løftet sendes rett inn, så Safari/WebKit regner kopieringen som en del av klikket.
    await navigator.clipboard.write([new ClipboardItem({ "image/png": png })]);
    return true;
  } catch {
    return false;
  }
}
