# Én flate: backlog etter review 2026-12-09

Fra Codex-reviewen av `integrasjon/en-flate` (motor og UI), agentrapportene og orkestratorens
gjennomgang. Funnene som ble rettet, står i `crates/skolecas-api/tests/en_flate_review.rs` og
`ui/e2e/cas-review.test.mjs`. Det som står her, er bevisst ikke rettet ennå. Samlet liste over alle åpne punkter: [gjenstar.md](../../gjenstar.md).
(M14: nye rader med eget verktøy som tekst virker siden `fee6435`; bare redigering av en rad til et verktøykall gir fortsatt `tool.inputOnly`.)

## Ikke rettet (orkestratorens vurdering)
- **F14:** et eldre dokument med over 10 000 objekter uten CAS-rader får én rad per objekt ved
  åpning, og kan da ikke lagres (`file.tooManyRows`). Brukeren har sagt at ingen gamle filer finnes.
- **F16:** eierskapsoppslag (`companions`) går gjennom hele loggen for hver rad og kan vokse kubisk.
  Glider-drag ble målt til under 2 ms per drag med 21 rader før review-rettingene; motoragenten så
  at full `sync` per drag tok 120 s i én test, og lot derfor drag synkronisere bare `$n`-rader.
  Ikke målt med 50 rader etter rettingene.
- **H3:** en rad med feil som senere blir gyldig, vises ikke av seg selv. Krever et lagret «ønsket
  vist» per rad, altså en endring i filformatet.
- **R2 gjennom flere ledd:** en definisjonsrad viser glidernavn som symboler bare når glideren
  brukes direkte. `g(x) := f(x) + 1` viser verdien satt inn.
- **Mønstervalget** overstyrer en strek eleven selv har valgt på funksjoner, likninger, kurver og
  kjeglesnitt, fordi motorens egen strek ikke kan skilles fra en valgt.
- **Objekter uten rad i eldre filer** får rader nederst ved åpning, så CAS-rader over dem ser dem
  som frie symboler (følge av Q10 R-b).
- **M14:** et eget verktøy skrevet som tekst virker bare i en ny rad; redigeres en rad til et
  verktøykall, gir det `tool.inputOnly`.
- **Rad 1 som bruker navn fra rader under** er nå løst av Q10 (frie symboler).
- `docs/screenshots/3d.png` viser fortsatt Utforsk. Skriptet `ui/e2e/space-screenshot.mjs` er oppdatert til CAS-loggen i 3D; lag bildet på nytt med `pnpm -C ui build` og så `node e2e/space-screenshot.mjs` fra `ui/` (se P6 i [gjenstar.md](../../gjenstar.md)).

## Fjernet fordi det fantes bare i Utforsk (agentenes valg, ikke vedtatt av brukeren)
- Forklaringene under raden for tom mengde og komplekse løsninger (2F).
- Feilen «Ukjent funksjon «Q»» (2F).
- Formelen under tittelen i Egenskaper (2F).
- Tegnet i kanten av lange rader (`.clip-mark`) og merknaden om CAS-definisjoner (2F).
- Prikken med form (44 px) og fokusrammen på raden i 3D; øyet på CAS-raden er 28×24 px (3D).
- `ytelse.test.mjs` sjekker ikke lenger at forslag hentes etter et slipp, fordi CAS bare henter
  dem når «Flere» er åpen (2F).

## Agentenes UX-valg som brukeren ikke har tatt stilling til
- Ctrl/Cmd+Skift+mellomrom merker en rad (Ctrl/Cmd+mellomrom er forslagslista og Spotlight).
- En graf som bruker et navn definert under raden, gir feil i stedet for å tilby «Lag glidere» (M1).
- Linjestykke med fast lengde skrives `Linjestykke(A, PunktIAvstand(A, 3, 0))` (M7).
- «Integral …» settes inn ved markøren når feltet nederst har tekst (U6).
- Egenskaper er alltid en dialog, også i 3D (3D).
- Punkter får mønstermerke etter tur og beholder det per id; punktene får ikke palettfarge (Q9, U10).

## Ikke sett i appen
Ingen har prøvd dette for hånd: «Lag glidere» som setter rader over, «Gå til rad n»,
slettemeldingen med angre, 3D med CAS-panelet, og størrelsen på mønstermerket ved øyet.
Disse er siden sett i skjermbilder fra den ekte appen (`ui/e2e-app/gjennomgang.test.mjs`), ikke for hånd.

## Fra gjennomgangen i den ekte appen (A1–A5), ikke rettet
- F3: lappen «Likning» på påstandsrader er borte med Q13 (påstander finnes ikke lenger med `=`).
- F4: angremeldingen etter sletting dekker sendeknappen og «Alle verktøy» mens den vises.
- F5: i 3D-panelet (440 px) bryter «Likning i z» ned på egen linje under «Mente du:».
- F6: strek-merket for f(x) er bare ca. 1,75 px tykt i en 24×14-boks.

## Fra Codex-review av Q11/Q13 før push, utsatt eller avvist (orkestratorens vurdering)
- Utsatt: `B = A` der A er et punkt spør «Mente du», fordi `Locals` bare vet om et navn er en
  funksjon, ikke verditypen. Det samme gjelder `L := {1,2}` og `a = L`.
- Utsatt: skriver eleven i raden mens «Sjekk i stedet» venter på svar, kan det nye utkastet slettes
  (`CasController.check`); vinduet er svært kort.
- Utsatt: `(a == 3)` i parentes som hele raden blir lest som en definisjon av a.
- Avvist: en lagret Likning-rad `a = 3` under `a := b + 1` nektes nå. Det følger brukerens regel om at
  et navn definert over ikke kan stå på venstresiden med `=`.
- Avvist: et brukernavn som begynner med `Zref` kan bli lest som en radreferanse (`$n`); prefikset er
  internt og treffes ikke i vanlig bruk.
- Avvist: `2 = Hvis(1 = 1, 2, ":=")` svarer sann fordi `:=` i en tekst slår av regelen; ikke vanlig bruk.

## Fra Codex-review av e2e-webdriver før push (orkestratorens vurdering)
- Rettet i `8f3c913`: egen testbinær (`skolecas-app-e2e`), opprydding før appstart, strammere vaktunntak.
- Avvist: `compile_error!` stopper ikke et bevisst `--debug`-bygg med featuren som pakkes og deles ut,
  eller `--all-features`. Ingen skript i repoet gjør det.
- Avvist: porten kan i teorien tas av en annen testkjøring mellom valg og binding; da møtes bare to
  testapper med midlertidige data.
