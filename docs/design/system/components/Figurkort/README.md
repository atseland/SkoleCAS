Kode: ui/src/components/PythonFigure.tsx, ui/src/components/PythonFigureActions.tsx, ui/src/design/components.css

# Figurkort

Rammen rundt en figur fra Python i Resultat (`figure.figurkort.python-figure`).

- Øverst «Figur *n*» og hvilken linje som laget den («Laget av plt.show() på linje *n*», og filnavnet når det er kjent). I midten figuren, alltid på hvit `py-bakgrunn`. Nederst tekstknapper uten kant: Kopier, Lagre … og Send til CAS og grafikk. Den siste står bare når figuren har linjer eller punkter å sende.
- «Send til CAS og grafikk» åpner dialogen «Send figur *n* til grafikk», der eleven velger linjer og punktsett. De blir objekter i dokumentet og tegnes i grafikken.
- Figuren vises «Som i Python» som standard. Med «Lettlest» står merknaden `Tilpasset` mellom figuren og knappene.
- Figuren har en tekstbeskrivelse for skjermleser, laget fra det som er tegnet.
- «Kopier» og «Lagre» gir alltid originalen.
