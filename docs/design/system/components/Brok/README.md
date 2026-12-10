Kode: ui/src/design/components.css, ui/src/components/CalculatorPanel.tsx, ui/src/components/Formula.tsx

# Brok

Stablet brøk med vannrett brøkstrek. Den eneste måten å vise en brøk på i SkoleCAS.

- Vist matematikk (CAS-svar, formler, regneark) lages som MathML i `ui/src/components/Formula.tsx` og settes av nettleseren i `matte`. Der stables brøker av MathML selv.
- `.brok` er for markup vi skriver selv, og brukes på kalkulatorens taster og i kalkulatorhistorikken: `<span class="brok"><span>teller</span><span>nevner</span></span>` inne i `.mat`. Den fungerer i eksponenter (`sup .brok` blir mindre) og på taster (`.kalk-tast .brok`).
- Gi brøken et uttalt navn på raden eller formelen: «pi fjerdedeler», «15 delt på 128».
- Bruk aldri skråstrek (/ eller ⁄) i vist matematikk.
