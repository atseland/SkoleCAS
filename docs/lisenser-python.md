# Lisenser for Python-delappen

Python-delappen (`ui/src/python/`, `ui/src/components/Python*`) bruker kjøretid, pakker, en editor
og en skrift fra andre prosjekter. Ingenting er hentet fra referanseappene. Lisenstekstene ligger
i `docs/lisenser/` og må følge med når appen distribueres. Versjonene står i `ui/package.json`
(fastlåst i `ui/pnpm-lock.yaml`); Pyodide-pakkene i `ui/scripts/fetch-pyodide.mjs`.

| Del | Brukes til | Lisens | Lisensfil |
|---|---|---|---|
| Pyodide 314.0.8 (`pyodide.mjs`, `pyodide.asm.*`) | Python i nettleseren (WebAssembly) | MPL-2.0 | `lisenser/Pyodide-MPL-2.0.txt` |
| CPython 3.14 (i `pyodide.asm.wasm` og `python_stdlib.zip`) | Python-språket og standardbiblioteket | PSF License | `lisenser/CPython-PSF.txt` |
| numpy, matplotlib, scipy og det de trenger (contourpy, cycler, fonttools, kiwisolver, packaging, pillow, pyparsing, python-dateutil, pytz, six) | Pakkene elevene kan importere | BSD, PSF-lignende og MIT, hver for seg | `lisenser/Python-pakker.txt` |
| CodeMirror 6 (`@codemirror/*`) og Lezer (`@lezer/highlight`) | Editoren, navneforslag og sanntidssjekkens markeringer | MIT | `lisenser/CodeMirror-MIT.txt` |
| Ruff (`@astral-sh/ruff-wasm-web` 0.17.6) | Sanntidssjekken | MIT | `lisenser/Ruff-MIT.txt` |
| Atkinson Hyperlegible Mono (`@fontsource/atkinson-hyperlegible-mono`) | Kodeskriften | SIL Open Font License 1.1 | `lisenser/Atkinson-Hyperlegible-Mono-OFL.txt` |

Pyodide er MPL-2.0: filene fordeles uendret, og kilden finnes på github.com/pyodide/pyodide (tag
314.0.8). Pakkefilene (`.whl`) hentes ferdig bygd fra Pyodides CDN og kontrolleres mot sjekksummen
i `pyodide-lock.json`. `skolepy*.py` og `turtle` (`skolepy_turtle.py`) er skrevet for SkoleCAS og
følger prosjektets egen lisens.
