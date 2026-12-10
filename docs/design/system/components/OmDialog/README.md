Kode: ui/src/components/AboutDialog.tsx, ui/src/components/SettingsDialogs.tsx, ui/src/styles/dialog.css

# Om-dialog

«Om SkoleCAS» er en vanlig modal dialog (se Dialog) med `class="about-dialog"`. Den åpnes fra Arkiv-menyen («Om SkoleCAS»). Apache 2.0 krever at NOTICE vises der appen viser tredjepartsmerknader, og det er her.

- **Tittel og lukking:** «Om SkoleCAS» med lukkeknapp («Lukk Om SkoleCAS»), og «Lukk» som hovedknapp nederst.
- **Øverst:** «SkoleCAS» med «versjon *x*» (fra `package.json`) og «av Lektor Seland».
- **Opphav** (`.about-notice`): linjene fra `NOTICE` i repoet, med nettadresser som lenker. I appen åpnes lenkene i systemets nettleser.
- **Lisens:** Apache License 2.0 som en sammenleggbar tekst (`.about-license`) som kan rulles og få fokus med tastaturet.
- **Tredjepartslisenser:** grupper (skrifter, Python-delen) med en sammenleggbar lisenstekst per del.
- **Kilde:** tekstene leses fra `LICENSE`, `NOTICE`, `docs/lisenser-skrifter.md`, `docs/lisenser-python.md` og `docs/lisenser/` og bakes inn når appen bygges, så dialogen virker uten nett og kan ikke komme ut av takt med filene.
