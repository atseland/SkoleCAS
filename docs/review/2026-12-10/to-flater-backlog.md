# To flater: kjente kappløp etter Codex-review runde 2 (spor E)

Flettet med kjente begrensninger etter brukerens valg O1 (2026-12-10). F9 og F10 er rettet; resten
krever to handlinger innen få millisekunder og er ikke verre enn `main` før grenen. Felles årsak:
grensesnittet viser til CAS-rader med radnummer, og svarene fra motoren kommer asynkront. En fast
id per rad i stedet for radnummer ville fjerne hele klassen (O2, ikke valgt nå).

| Kode | Funn | Fil | Merk |
|---|---|---|---|
| F2 | Angre-hurtigtasten midt i et fanebytte kan angre på flaten fra forrige øyeblikksbilde; ved rask retur til 2D kan arbeidsflaten åpnes før siste bytte er bekreftet. | `ui/src/App.tsx`, `ui/src/layout.ts` | Sperr Angre/Gjør om til siste valg er bekreftet. |
| F3 | Slipp etter draging (`end_gesture`) sendes etter en `await` og kan få flaten som vises, ikke flaten draget startet på. | `ui/src/state.ts` | Krever fanebytte midt i en draging. |
| F6 | Tre hentefeil på rad etter et bytte setter fanen tilbake uten at motoren bekrefter tilbakerullingen. | `ui/src/layout.ts` | Bare ved gjentatte motorfeil. |
| F11 | «Mente du» klikket før svaret på en sletting kan skrive om en annen rad. | `ui/src/components/CasController.ts` | Bruk samme kontroll av forventet radtekst som `cas_check`. |
| F12 | Et sent svar på «Flytt til 3D» bytter til 3D selv om eleven har valgt en annen fane i mellomtiden. | `ui/src/components/CasController.ts` | Behold nyeste fanevalg. |

Ikke verifisert: e2e-testen for F10 (dobbeltklikk) er ikke sjekket rød på koden før rettingen.
