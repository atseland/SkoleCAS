# Grafer og figurer

## 2D-grafikk (2D, Regneark)

- **Bakgrunn og rutenett:** grafikken ligger på `flate`. Rutenettet (`.g-rute`) er `linje` med 1px for hver andre enhet. Aksene (`.g-akse`) er `blekk` 1,5px, og akseverdiene er HTML-tekst i `mono` 14px `blekk-dempet`.
- **Kurver** (`.g-kurve`) er 3px med runde ender:
  - første kurve heltrukket i `matte`
  - andre kurve stiplet i `fysikk` (`stroke-dasharray="10 7"`)
  - flere kurver får egne strektyper, aldri bare ny farge
- **Navn:** hver kurve har navnet sitt (*f*, *g*) i kursiv `matte` ved enden, i samme farge som kurven og på en liten `flate`-lapp.
- **Punkter:** fylte sirkler i `blekk` med `flate`-kant (`.g-punkt`). Navnet (*A*, *B*) står i kursiv STIX 21px (`.g-punkt-h`).
- **Merket i CAS-loggen** (`.pattern-badge` ved øyet på raden) viser det samme som tegnes: en kort strek med samme strektype, et punkt eller en liten flate.

## 3D

- **Kamera:** 22° dreiing og 1,22 : 0,71 skalering (sett ovenfra og på skrå). Ikke bruk 45°: da kollapser flater som sadelflaten til en linje.
- **Navn:** flater heter *f* og skrives «*f*(*x*, *y*) = …» i CAS-loggen. Bare aksen heter *z*.
- **Flater:** svakt gjennomsiktig `matte`-fyll i seks trinn (7–22 %), etter hvor mye hver bit vender mot lyset. Nettet på flaten er `matte` 1,5px.
- **Rekkefølge:** først fyllet, så gulvrutenettet, så nettet på flaten, aksene og til slutt legemene.
- **Legemer** er gjennomsiktige:
  - Kuben har `blekk`-fyll på 5, 11 og 16 % på de tre synlige sidene.
  - Kula har et radialt `fysikk`-fyll fra 14 til 42 %, så den ser rund ut og skiller seg fra bakgrunnen.
- **Skjulte kanter** er stiplet (5 5). Det gjelder både kantene bak på kuben og bakre halvdel av ekvator på kula.
- **Aksene** har små streker og tallene 2 og 4 i `mono` 14px `blekk-dempet`.

## Python-figurer

### «Som i Python» (standard)

Figuren tegnes nøyaktig slik matplotlib gjør det, uten pynt:
- hvit `py-bakgrunn`, ramme rundt hele plottet og akseverdiene matplotlib velger (for eksempel −2.0 … 2.0)
- seriefargene `py-c0` og `py-c1`, heltrukket
- forklaringsboks bare hvis koden kaller `plt.legend()`
- ingen rutenett, ingen akser gjennom origo og ingen navn ved kurvene
- figuren er hvit også i mørkt tema

### «Lettlest»

Lettlest velges under Visning → Figurer fra Python, eller i Innstillinger → Python. Data, aksegrenser, akseverdier og tittel er de samme som i «Som i Python». Det som endres:
- tykkere linjer (4px)
- seriefargene `py-lettlest-1` og `py-lettlest-2` (`py-lettlest-2-tekst` er en mørkere variant av den andre, brukt til tekst, siden den under 4,5:1 mot hvitt)
- egen strektype og egne merker per serie (rund og heltrukket, firkant og stiplet)
- større tekst
- navnet ved enden av hver kurve, i tillegg til forklaringsboksen

Under figuren står alltid merknaden (`.tilpasset`):

> **Tilpasset av SkoleCAS.** Figuren ser annerledes ut enn det koden din tegner. Vi har lagt til tykkere linjer, merker, andre farger og større tekst for å gjøre den lettere å lese. Tallene og kurvene er de samme.
> [Slik gjør du det selv i koden] [Slå av under Visning]

«Kopier» og «Lagre» gir originalen.

### Figurkortet

Kortet har «Figur *n*» og «Laget av plt.show() på linje *n*» øverst, figuren i midten og tekstknappene Kopier, Lagre … og Send til CAS og grafikk nederst. Figuren har en tekstbeskrivelse for skjermleser i begge visningene.
