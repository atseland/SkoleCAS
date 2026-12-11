// Sjekker at designsystemet (docs/design/system/) stemmer med koden i ui/src.
// Kjøres som første ledd i `pnpm build`, så en endring av UI uten oppdatert dokumentasjon stopper før commit.
//
// Regler:
//  1. Hver components/<Navn>/README.md har første linje «Kode: <sti>, <sti>», og alle stiene finnes.
//  2. Hver CSS-klasse skrevet i backticks (`.klasse`, `.a.b`, `.a[attr]`) i designdokumentene finnes i ui/src
//     (som `.klasse` i en css-fil, eller som ord i en tsx/ts-fil).
//  3. Hver sti i backticks som starter med ui/, crates/, docs/ eller src-tauri/, og hver relative lenke til en
//     fil, finnes. Stier med *, { eller < (maler) hoppes over.
// Ren Node, ingen avhengigheter.
import { readdirSync, readFileSync, existsSync, statSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const rot = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const system = join(rot, "docs/design/system");
const src = join(rot, "ui/src");

function filer(mappe, ut = []) {
  for (const navn of readdirSync(mappe)) {
    if (navn === "node_modules" || navn === "generated") continue;
    const sti = join(mappe, navn);
    if (statSync(sti).isDirectory()) filer(sti, ut);
    else ut.push(sti);
  }
  return ut;
}

const css = [];
const kode = [];
for (const f of filer(src)) {
  if (f.endsWith(".css")) css.push(readFileSync(f, "utf8"));
  else if (/\.(tsx?|jsx?)$/.test(f)) kode.push(readFileSync(f, "utf8"));
}
const cssTekst = css.join("\n");
const kodeTekst = kode.join("\n");

const klasseFinnes = new Map();
function finnesKlasse(k) {
  if (!klasseFinnes.has(k)) {
    const esc = k.replace(/[-/\\^$*+?.()|[\]{}]/g, "\\$&");
    const iCss = new RegExp(`\\.${esc}(?![\\w-])`).test(cssTekst);
    const iKode = new RegExp(`(?<![\\w-])${esc}(?![\\w-])`).test(kodeTekst);
    klasseFinnes.set(k, iCss || iKode);
  }
  return klasseFinnes.get(k);
}

const dokumenter = readdirSync(system)
  .filter((n) => n.endsWith(".md"))
  .map((n) => join(system, n));
const komponenter = join(system, "components");
const mapper = readdirSync(komponenter).filter((n) => statSync(join(komponenter, n)).isDirectory());
for (const m of mapper) {
  const readme = join(komponenter, m, "README.md");
  dokumenter.push(readme);
}

const feil = [];
const vis = (f) => f.slice(rot.length + 1);

function sjekkSti(dok, sti, hvor) {
  if (/[*{<]/.test(sti)) return;
  const ren = sti.replace(/[#:].*$/, "").replace(/\/$/, "");
  if (!existsSync(join(rot, ren))) feil.push(`${vis(dok)}: stien «${sti}» ${hvor} finnes ikke.`);
}

for (const dok of dokumenter) {
  if (!existsSync(dok)) {
    feil.push(`${vis(dok)}: README.md mangler i komponentmappen.`);
    continue;
  }
  const tekst = readFileSync(dok, "utf8");
  const erKomponent = dok.includes("/components/");

  if (erKomponent) {
    const forste = tekst.split("\n")[0];
    const m = /^Kode: (.+)$/.exec(forste);
    if (!m) {
      feil.push(
        `${vis(dok)}: første linje må være «Kode: <sti>, <sti>» med filene som bygger komponenten.`,
      );
    } else {
      for (const sti of m[1]
        .split(",")
        .map((s) => s.trim())
        .filter(Boolean)) {
        if (!existsSync(join(rot, sti)))
          feil.push(`${vis(dok)}: stien «${sti}» i Kode-linjen finnes ikke.`);
      }
    }
  }

  const utenKode = tekst.replace(/^Kode: .*$/m, "");
  for (const [, innhold] of utenKode.matchAll(/`([^`\n]+)`/g)) {
    const kl = /^((?:\.[A-Za-z_][\w-]*)+)(\[[^\]]*\])?$/.exec(innhold);
    if (kl) {
      for (const k of kl[1].split(".").filter(Boolean)) {
        if (!finnesKlasse(k))
          feil.push(`${vis(dok)}: klassen «.${k}» (i \`${innhold}\`) finnes ikke i ui/src.`);
      }
    } else if (/^(ui|crates|docs|src-tauri)\//.test(innhold)) {
      sjekkSti(dok, innhold, "i backticks");
    }
  }
  for (const [, mal] of utenKode.matchAll(/\]\(([^)\s]+)\)/g)) {
    if (/^(https?:|mailto:|#)/.test(mal)) continue;
    const ren = mal.replace(/#.*$/, "");
    if (ren && !existsSync(resolve(dirname(dok), ren)))
      feil.push(`${vis(dok)}: lenken «${mal}» peker på en fil som ikke finnes.`);
  }
}

if (feil.length > 0) {
  console.error("Designsystemet stemmer ikke med koden:");
  for (const f of feil) console.error(`  - ${f}`);
  console.error(
    "Oppdater komponentbeskrivelsen i docs/design/system/ i samme commit som UI-endringen.",
  );
  process.exit(1);
}
console.log(`check-design: ${dokumenter.length} dokumenter OK.`);
