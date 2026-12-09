# Én flate: backlog etter review 2026-12-09

Fra Codex-reviewen av `integrasjon/en-flate` (motor og UI), agentrapportene og orkestratorens
gjennomgang. Funnene som ble rettet, står i `crates/skolecas-api/tests/en_flate_review.rs` og
`ui/e2e/cas-review.test.mjs`. Det som står her, er bevisst ikke rettet ennå.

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
- `docs/screenshots/3d.png` viser fortsatt Utforsk.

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
