// Alt Python-delappen lagrer eller henter utenfra: elevens filer (som hører til dokumentet),
// filvelgere, eksport og bildekopiering, og visningsvalgene. Panelet og innstillingene bruker bare
// denne modulen.
//
// Status: Rust-kommandoene `python_files`, `python_set_files`, `python_open_file`,
// `python_export_file` og `python_save_bytes` og `AppSettings.python` (se docs/python.md) finnes
// ikke i `generated/` ennå. Til de kommer holdes filene i minnet (de følger ikke dokumentet, og
// ingenting havner i `localStorage`), filvelger og nedlasting går gjennom nettleseren, og
// visningsvalgene huskes som resten av valgene i grensesnittet. Funksjonene og typene under er de
// samme når de koples til Rust; bare innmaten byttes.
import { onNewDocument } from "../documentScope";
import { coalescing } from "../queue";
import type { UserFile } from "./runner";

/** Programmet ligger i filen med dette navnet, de andre filene ved siden av. */
export const MAIN_FILE = "main.py";

/** Programmet og de andre filene, slik de lagres med dokumentet. */
export interface PythonProgram {
  /** `null` når dokumentet ikke har noe program ennå. */
  main: string | null;
  files: UserFile[];
}

// -- Filene ------------------------------------------------------------------------------------

let memory: UserFile[] = [];

// Et nytt dokument (Ny, Åpne, gjenoppretting, eksamen) starter uten Python-filer.
onNewDocument(() => {
  memory = [];
});

/** Programmet og filene i dokumentet. Tomt når dokumentet ikke har Python. */
export async function loadPython(): Promise<PythonProgram> {
  const main = memory.find((f) => f.name === MAIN_FILE);
  return { main: main?.text ?? null, files: memory.filter((f) => f.name !== MAIN_FILE) };
}

const send = coalescing(async (files: UserFile[]) => {
  memory = files;
});

/** Lagre hele settet. Samles, så bare det nyeste sendes når flere kommer tett. */
export function savePython(program: { main: string; files: UserFile[] }): Promise<void> {
  return send([{ name: MAIN_FILE, text: program.main }, ...program.files.map((f) => ({ ...f }))]);
}

/** Løses når alt som er bedt lagret, er lagret. */
export const pythonSaved = () => send.idle();

// -- Filvelger, eksport og bilder --------------------------------------------------------------

export interface OpenedFile {
  name: string;
  text: string;
}

/** Be eleven velge en fil. `null` når valget avbrytes. */
export function openFile(purpose: "program" | "data", accept?: string): Promise<OpenedFile | null> {
  const types = accept ?? (purpose === "program" ? ".py,.txt,text/x-python,text/plain" : ".py,.csv,.txt,.tsv,.json,.dat");
  return new Promise((resolve) => {
    const input = document.createElement("input");
    input.type = "file";
    input.accept = types;
    input.addEventListener("change", async () => {
      const file = input.files?.[0];
      resolve(file ? { name: file.name, text: await file.text() } : null);
    });
    input.addEventListener("cancel", () => resolve(null));
    input.click();
  });
}

function download(name: string, blob: Blob) {
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url;
  link.download = name;
  link.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

/** Lagre en tekstfil (programmet eller en av filene) der eleven velger. */
export async function exportFile(name: string, text: string): Promise<void> {
  download(name, new Blob([text], { type: "text/plain" }));
}

/** Lagre en binærfil, for eksempel et bilde programmet har laget. */
export async function saveBytes(name: string, bytes: Uint8Array | Blob): Promise<void> {
  download(name, bytes instanceof Blob ? bytes : new Blob([bytes as Uint8Array<ArrayBuffer>]));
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

// -- Visningsvalg ------------------------------------------------------------------------------

const PREFIX = "skolecas.python.";

/** Et visningsvalg. Lagringen kan være stengt, så alt tåler at den svikter. */
export function recall(key: string, valid: (value: string) => boolean, fallback: string): string {
  try {
    const value = localStorage.getItem(PREFIX + key);
    return value !== null && valid(value) ? value : fallback;
  } catch {
    return fallback;
  }
}

export function remember(key: string, value: string) {
  try {
    localStorage.setItem(PREFIX + key, value);
  } catch {
    // Valget gjelder bare denne økten.
  }
}
