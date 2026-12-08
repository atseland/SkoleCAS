/* @ds-bundle: {"format": 4, "namespace": "SkoleCAS", "components": [{"name": "Toppfelt"}, {"name": "Panelhode"}, {"name": "Kort"}, {"name": "Knapp"}, {"name": "Ikonknapp"}, {"name": "Inntasting"}, {"name": "Lenkeknapp"}, {"name": "Segment"}, {"name": "Bryter"}, {"name": "Avkrysning"}, {"name": "Felt"}, {"name": "Objektrad"}, {"name": "CASrad"}, {"name": "Historikkrad"}, {"name": "Meny"}, {"name": "Dialog"}, {"name": "Varsel"}, {"name": "Hjelpepille"}, {"name": "Statuschip"}, {"name": "Feilkort"}, {"name": "Tilpasset"}, {"name": "Tomtilstand"}, {"name": "Brok"}, {"name": "Kalkulatortast"}, {"name": "Verktoykolonne"}, {"name": "Figurkort"}, {"name": "Kodeeditor"}, {"name": "Delelinje"}]} */
(function () {
  var arbeidsomrader = ['CAS', 'Graf', 'Geometri', '3D', 'Regneark', 'Python', 'Sannsynlighet', 'Kalkulator'];
  // [windows, mac, chromebook, aria (windows og chromebook), aria (mac), aria (chromebook) der den er en annen]
  var snarveier = {
    ny: ['Ctrl+N', '⌘N', 'Ctrl+N', 'Control+N', 'Meta+N'],
    apne: ['Ctrl+O', '⌘O', 'Ctrl+O', 'Control+O', 'Meta+O'],
    lagre: ['Ctrl+S', '⌘S', 'Ctrl+S', 'Control+S', 'Meta+S'],
    lagreSom: ['Ctrl+Shift+S', '⇧⌘S', 'Ctrl+Shift+S', 'Control+Shift+S', 'Meta+Shift+S'],
    eksporter: ['Ctrl+E', '⌘E', 'Ctrl+E', 'Control+E', 'Meta+E'],
    skrivUt: ['Ctrl+P', '⌘P', 'Ctrl+P', 'Control+P', 'Meta+P'],
    innstillinger: ['Ctrl+,', '⌘,', 'Ctrl+,', 'Control+,', 'Meta+,'],
    hjelp: ['F1', '⇧⌘?', 'Søk+1', 'F1', 'Meta+Shift+?', 'Meta+1'],
    angre: ['Ctrl+Z', '⌘Z', 'Ctrl+Z', 'Control+Z', 'Meta+Z'],
    gjorOm: ['Ctrl+Y', '⇧⌘Z', 'Ctrl+Shift+Z', 'Control+Y', 'Meta+Shift+Z'],
    giNyttNavn: ['F2', '↩', 'Søk+2', 'F2', 'Enter', 'Meta+2'],
    dupliser: ['Ctrl+D', '⌘D', 'Ctrl+D', 'Control+D', 'Meta+D'],
    egenskaper: ['Ctrl+I', '⌘I', 'Ctrl+I', 'Control+I', 'Meta+I'],
    slett: ['Delete', '⌫', 'Alt+Backspace', 'Delete', 'Backspace', 'Alt+Backspace'],
    kjor: ['Ctrl + Enter', '⌘ + Enter', 'Ctrl + Enter', 'Control+Enter', 'Meta+Enter'],
    stopp: ['Ctrl + .', '⌘ + .', 'Ctrl + .', 'Control+.', 'Meta+.']
  };
  function plattform() {
    var n = '';
    if (typeof navigator !== 'undefined') n = (navigator.userAgentData && navigator.userAgentData.platform) || navigator.platform || navigator.userAgent || '';
    if (/CrOS|Chrome OS/i.test(n)) return 'chromebook';
    if (/Mac|iPhone|iPad/i.test(n)) return 'mac';
    return 'windows';
  }
  function snarvei(kommando, p) {
    var s = snarveier[kommando];
    if (!s) return null;
    p = p || plattform();
    var i = p === 'mac' ? 1 : p === 'chromebook' ? 2 : 0;
    return { tekst: s[i], aria: p === 'mac' ? s[4] : (p === 'chromebook' && s[5]) ? s[5] : s[3] };
  }
  var ns = window.SkoleCAS || {};
  ns.arbeidsomrader = arbeidsomrader;
  ns.snarveier = snarveier;
  ns.plattform = plattform;
  ns.snarvei = snarvei;
  window.SkoleCAS = ns;
})();
