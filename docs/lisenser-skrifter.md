# Skrifter i eksporterte bilder

Animasjonseksporten tegner bildene i Rust og trenger egne skrifter, så bildene blir like på alle
plattformer. De kommer fra pakken `epaint_default_fonts` (versjon 0.38.0, fastlåst i
`crates/skolecas-api/Cargo.toml`) og bakes inn i programmet. Ingen av dem er hentet fra
referanseappene.

| Skrift | Brukes til | Lisens | Lisensfil |
|---|---|---|---|
| Ubuntu Light | all vanlig tekst | Ubuntu Font Licence 1.0 | `lisenser/UFL.txt` |
| Hack Regular | tegn Ubuntu mangler | MIT og Bitstream Vera-lisensen | `lisenser/Hack-Regular.txt` |
| Noto Emoji Regular | symboler ingen av de andre har | SIL Open Font License 1.1 | `lisenser/OFL.txt` |

Skriftene fordeles uendret. Lisenstekstene må følge med når appen distribueres.
