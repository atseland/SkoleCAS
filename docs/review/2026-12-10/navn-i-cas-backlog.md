# Backlog: navnene fra grafikken i CAS-radene (2026-12-10)

Grenen `worktree-agent-a97a0d29e68176d83` er flettet etter to rettingsrunder og to Codex-runder.
Brukerens krav: et objekt som har navn i grafikken, har det samme navnet i CAS-raden. Funnene under
står igjen. Ingen av dem er verre enn `main` før grenen.

| Kode | Funn | Fil | Merk |
|---|---|---|---|
| F5 | Sletting av en rad bruker `companions`, men visningen bruker `own_companions`. Med to like `Skjæring(c, l)`-rader kan slettingen ta med et punkt som vises under den andre raden. | `crates/skolecas-api/src/cas_rows.rs`, `cas_names.rs` | Fantes på `main`. La slettingen bruke samme eierskap som visningen. |
| F1b | Det lagrede `output`-feltet og Markdown-eksporten beholder koordinatene fra før panoreringen for punkter fra `Skjæring`/`Nullpunkt`. Visningen er rettet. | `crates/skolecas-api/src/document.rs` | Fantes på `main`. |
| F3 | Koordinatene til et punkt i en konstruert kurve (`Sirkel`, `Linje`) som er skrevet med en målefunksjon (`A := (x(M), 1)`) blir målt som f64 av `symbolic::expand`, og kan da stå som eksakt (`=`) i `cas_points`. | `crates/skolecas-api/src/cas_points.rs` (`read`, `point`), `crates/skolecas-geo/src/symbolic/state.rs` (`hook`), `crates/skolecas-geo/src/expression.rs` (`is_hook`) | Ny fra runde 2 (V2). Rettes ikke her: `symbolic`/`state` vet ikke at en verdi er målt. Oppskrift: gjør `is_hook` offentlig (eller la `StateLookup::hook` sette et merke som `lookup` kan spørre om), og la `cas_points::read` gi `None` (≈) når uttrykket, eller et `Number`-objekt det setter inn, kaller en målefunksjon. |

Agentens valg (V1/V2 er senere avgjort av brukeren 2026-12-10, se `docs/ARCHITECTURE.md`; de to første
punktene under gjelder ikke lenger):
- ~~Navnet i raden følger navnelappen.~~ Navnet står alltid i raden.
- ~~Punkter fra løsninger av en likning står alltid med ≈.~~ De står eksakt når motoren gir en
  strukturert eksakt løsning (`cas_points.rs`), ellers med ≈.
- `follows_text` gjenkjenner kommandoomskrivinger via registeret. Kjente: `Skjæring` til
  `GrafSkjæring`, og løsningsnummer eller søkevindu til slutt. En ukjent omskriving gir i verste
  fall et punkt uten navn i raden, ikke feil navn.
