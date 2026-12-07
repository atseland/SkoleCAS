// Alt Python-delappen lagrer eller henter utenfra: elevens filer (som hører til dokumentet i Rust),
// filvelgere og eksport (Rust åpner systemets dialoger), og bildekopiering. Panelet bruker bare
// denne modulen; visningsvalgene ligger i `AppSettings.python` (se components/pythonSettings.ts).
// Ingenting havner i `localStorage`: kode og filer bor bare i dokumentet, så eksamensmodus og
// «Ny» virker som for resten av appen.
import { onNewDocument, onPendingEdits } from "../documentScope";
import type { Done, PythonFile, PythonFiles, PythonOpened } from "../generated/dto";
import { coalescing } from "../queue";
import { refresh } from "../state";
import { call } from "../transport";
import type { UserFile } from "./runner";

/** Programmet ligger i filen med dette navnet, de andre filene ved siden av. */
export const MAIN_FILE = "main.py";

/** Programmet og de andre filene, slik de lagres med dokumentet. */
export interface PythonProgram {
  /** `null` når dokumentet ikke har noe program ennå. */
  main: string | null;
  files: UserFile[];
}

const api = {
  files: () => call<PythonFiles>("python_files"),
  setFiles: (files: PythonFile[]) => call<Record<string, never>>("python_set_files", { files }),
  open: (purpose: "program" | "data") => call<PythonOpened>("python_open_file", { purpose }),
  exportFile: (name: string, text: string) => call<Done>("python_export_file", { name, text }),
  saveBytes: (name: string, base64: string) => call<Done>("python_save_bytes", { name, base64 }),
};

// -- Filene ------------------------------------------------------------------------------------

/** Programmet og filene i dokumentet. Tomt når dokumentet ikke har Python. */
export async function loadPython(): Promise<PythonProgram> {
  const { files } = await api.files();
  const main = files.find((f) => f.name === MAIN_FILE);
  return { main: main?.text ?? null, files: files.filter((f) => f.name !== MAIN_FILE) };
}

const send = coalescing(async (files: PythonFile[]) => {
  await api.setFiles(files);
  // Dokumentet er blitt ulagret; vis det i topplinjen.
  await refresh();
});

/** Lagre hele settet. Samles, så bare det nyeste sendes når flere kommer tett. */
export function savePython(program: { main: string; files: UserFile[] }): Promise<void> {
  return send([{ name: MAIN_FILE, text: program.main }, ...program.files.map((f) => ({ ...f }))]);
}

/** Løses når alt som er bedt lagret, er lagret. */
export const pythonSaved = () => send.idle();

// Lagring, åpning og lukking venter på det som er sendt; et nytt dokument kaster det som står i kø.
onPendingEdits(pythonSaved);
onNewDocument(() => send.drop());

// -- Filvelger og eksport ----------------------------------------------------------------------

export interface OpenedFile {
  name: string;
  text: string;
}

/** Be eleven velge en fil i systemets dialog. `null` når valget avbrytes. Feiler med en melding
 * når fila ikke kan brukes (navn, størrelse, ikke tekst). */
export async function openFile(purpose: "program" | "data"): Promise<OpenedFile | null> {
  const opened = await api.open(purpose);
  return opened.cancelled ? null : { name: opened.name, text: opened.text };
}

/** Lagre en tekstfil (programmet eller en av filene) der eleven velger. */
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
