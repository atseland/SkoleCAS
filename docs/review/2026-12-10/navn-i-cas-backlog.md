# Backlog: navnene fra grafikken i CAS-radene (2026-12-10)

Grenen `worktree-agent-a97a0d29e68176d83` er flettet etter to rettingsrunder og to Codex-runder.
Brukerens krav: et objekt som har navn i grafikken, har det samme navnet i CAS-raden. Funnene under
står igjen. Ingen av dem er verre enn `main` før grenen.

| Kode | Funn | Fil | Merk |
|---|---|---|---|
| F5 | Sletting av en rad bruker `companions`, men visningen bruker `own_companions`. Med to like `Skjæring(c, l)`-rader kan slettingen ta med et punkt som vises under den andre raden. | `crates/skolecas-api/src/cas_rows.rs`, `cas_names.rs` | Fantes på `main`. La slettingen bruke samme eierskap som visningen. |
| F1b | Det lagrede `output`-feltet og Markdown-eksporten beholder koordinatene fra før panoreringen for punkter fra `Skjæring`/`Nullpunkt`. Visningen er rettet. | `crates/skolecas-api/src/document.rs` | Fantes på `main`. |

Agentens valg (forslag, ikke bekreftet av brukeren):
- Navnet i raden følger navnelappen. Skjules navnelappen, står ikke navnet i raden.
- Punkter fra løsninger av en likning (`Nullpunkt`, `Skjæring`) står med ≈, også når verdien er
  et heltall (`A ≈ (-1, 0)`), fordi motoren ikke gir en strukturert eksakt verdi for punktene.
- `follows_text` gjenkjenner kommandoomskrivinger via registeret. Kjente: `Skjæring` til
  `GrafSkjæring`, og løsningsnummer eller søkevindu til slutt. En ukjent omskriving gir i verste
  fall et punkt uten navn i raden, ikke feil navn.
