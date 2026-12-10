Kode: ui/src/components/CasRow.tsx, ui/src/components/CasComposer.tsx, ui/src/styles/cas.css, crates/skolecas-api/src/subtasks.rs

# Deloppgavemerke

Merket for en deloppgave, som `a)`, `b)` eller `c)`, skrevet som en vanlig rad i CAS-loggen. Reglene står i `crates/skolecas-api/src/subtasks.rs`; frontend viser bare det motoren har bestemt.

- **Regelen:** en rad som bare er én bokstav (a–z, store eller små) og `)` er et merke. Raden tolkes aldri som uttrykk og får ikke svar. Radene under, fram til neste merke, hører til deloppgaven. Bokstaven gis som liten. Skissen for reglene ligger i `docs/design/besvarelse/p3-merker.html`.
- **Utseende i loggen:** raden får klassen `.cas-merke`: fet bokstav i `matte`, en tynn `matte`-strek under feltet og litt luft over. Den har ingen svarlinje og ingen skillelinje til raden under. Inndataene er vanlig tekst som kan redigeres.
- **Skjermleser:** feltet får beskrivelsen «Deloppgave *b*)».
- **Samme bokstav to ganger:** står bokstaven alt over i loggen, får merket en kort merknad (`.cas-subtask-again`) om at radene under også hører til den deloppgaven.
- **Ny deloppgave:** over inntastingsfeltet i CAS står knappen «Ny deloppgave *d*)» (`.cas-new-subtask`, Alt+D) med neste ledige bokstav. Den legger merket nederst.
- **Videre:** besvarelsen (se Besvarelse) har en seksjon per bokstav, og oppgavefanen får en prikk når en deloppgave mangler svar.
