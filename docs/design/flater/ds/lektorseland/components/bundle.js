/* @ds-bundle: {"format":4,"namespace":"LektorSeland","components":[{"name":"Knapp"},{"name":"Ikon"},{"name":"Etikett"},{"name":"Sokefelt"},{"name":"Segmentvalg"},{"name":"Brikke"},{"name":"Filtergruppe"},{"name":"Fagmerke"},{"name":"Statusmerke"},{"name":"Produktkort"},{"name":"Ressursrad"},{"name":"Ressursgruppe"},{"name":"Notat"},{"name":"Understrek"},{"name":"Agentsteg"},{"name":"Melding"},{"name":"Formel"},{"name":"Hintliste"},{"name":"Kilder"},{"name":"Graf"},{"name":"Bildeopplasting"},{"name":"Lesemodus"}]} */
(function () {
  var React = window.React;
  var h = React.createElement;

  function cx() {
    return Array.prototype.filter.call(arguments, Boolean).join(' ');
  }
  function omit(obj, keys) {
    var out = {};
    for (var k in obj) {
      if (Object.prototype.hasOwnProperty.call(obj, k) && keys.indexOf(k) === -1) out[k] = obj[k];
    }
    return out;
  }
  function tall(v) {
    return String(Math.round(v * 100) / 100).replace('.', ',').replace('-', '−');
  }

  /* ---------- Ikon ---------- */
  var IKONER = {
    sok: [['circle', { cx: 11, cy: 11, r: 7 }], ['path', { d: 'M20 20 L16.2 16.2' }]],
    pil: [['path', { d: 'M5 12 H19' }], ['path', { d: 'M13 6 L19 12 L13 18' }]],
    hake: [['path', { d: 'M5 12.5 L10 17.5 L19 7' }]],
    pagar: [['path', { d: 'M12 3 A9 9 0 1 1 3 12' }]],
    venter: [['circle', { cx: 12, cy: 12, r: 8, strokeDasharray: '3 4' }]],
    kamera: [['path', { d: 'M4 8 H7.5 L9.5 5 H14.5 L16.5 8 H20 V19 H4 Z' }], ['circle', { cx: 12, cy: 13, r: 3.5 }]],
    bok: [['path', { d: 'M4 5 H10 A2 2 0 0 1 12 7 V20 A2 2 0 0 0 10 18 H4 Z' }], ['path', { d: 'M20 5 H14 A2 2 0 0 0 12 7 V20 A2 2 0 0 1 14 18 H20 Z' }]],
    lukk: [['path', { d: 'M6 6 L18 18' }], ['path', { d: 'M18 6 L6 18' }]],
    pluss: [['path', { d: 'M12 5 V19' }], ['path', { d: 'M5 12 H19' }]]
  };
  function Ikon(p) {
    var size = p.storrelse || 20;
    var deler = IKONER[p.navn] || [];
    return h('svg', {
      className: cx('ls-ikon', p.className),
      width: size, height: size, viewBox: '0 0 24 24',
      fill: 'none', stroke: 'currentColor', strokeWidth: p.strek || 2,
      strokeLinecap: 'round', strokeLinejoin: 'round',
      'aria-hidden': p.etikett ? undefined : 'true',
      role: p.etikett ? 'img' : undefined,
      'aria-label': p.etikett
    }, deler.map(function (d, i) { return h(d[0], Object.assign({ key: i }, d[1])); }));
  }

  /* ---------- Knapp ---------- */
  function Knapp(p) {
    var variant = p.variant || 'primar';
    var innhold = [h(React.Fragment, { key: 't' }, p.children)];
    if (p.pil) innhold.push(h(Ikon, { key: 'pil', navn: 'pil', storrelse: 18, strek: 2.4 }));
    var cls = cx('ls-knapp', 'ls-knapp-' + variant, p.className);
    var rest = omit(p, ['variant', 'pil', 'children', 'className', 'href']);
    if (p.href) return h('a', Object.assign({ className: cls, href: p.href }, rest), innhold);
    return h('button', Object.assign({ type: 'button', className: cls }, rest), innhold);
  }

  /* ---------- Etikett ---------- */
  function Etikett(p) {
    return h('span', { className: cx('ls-etikett', p.className) }, p.children);
  }

  /* ---------- Fagmerke ---------- */
  function Fagmerke(p) {
    var fag = p.fag || 'matte';
    var deler = fag === 'begge' ? ['matte', 'fysikk'] : [fag];
    return h('span', { 'aria-hidden': 'true', className: cx('ls-fagmerke', p.className) },
      deler.map(function (f) { return h('span', { key: f, className: 'ls-merke ls-merke-' + f }); }));
  }

  /* ---------- Sokefelt ---------- */
  function Sokefelt(p) {
    var id = p.id || 'ls-sok';
    var styrt = p.verdi !== undefined && typeof p.vedEndring === 'function';
    var input = {
      id: id, type: 'search', className: 'ls-sokefelt-input',
      placeholder: p.plassholder, autoComplete: 'off'
    };
    if (styrt) {
      input.value = p.verdi;
      input.onChange = function (e) { p.vedEndring(e.target.value); };
    } else {
      input.defaultValue = p.verdi;
      if (p.vedEndring) input.onChange = function (e) { p.vedEndring(e.target.value); };
    }
    return h('div', { className: cx('ls-sokefelt', p.className) },
      h('label', { htmlFor: id, className: 'ls-felt-etikett' }, p.etikett || 'Søk'),
      h('div', { className: 'ls-sokefelt-boks' },
        h(Ikon, { navn: 'sok', storrelse: 22, className: 'ls-sokefelt-ikon' }),
        h('input', input)));
  }

  /* ---------- Segmentvalg ---------- */
  function Segmentvalg(p) {
    return h('div', { role: 'group', 'aria-label': p.etikett, className: cx('ls-segment', p.className) },
      (p.valg || []).map(function (v) {
        var valgt = v.verdi === p.verdi;
        return h('button', {
          key: v.verdi, type: 'button', 'aria-pressed': valgt,
          className: cx('ls-segment-knapp', valgt && 'er-valgt'),
          onClick: function () { if (p.vedEndring) p.vedEndring(v.verdi); }
        }, v.etikett);
      }));
  }

  /* ---------- Brikke ---------- */
  function Brikke(p) {
    return h('button', {
      type: 'button', 'aria-pressed': !!p.valgt,
      className: cx('ls-brikke', p.valgt && 'er-valgt', p.className),
      onClick: p.onClick
    },
      p.fag ? h(Fagmerke, { fag: p.fag }) : null,
      h('span', null, p.children),
      p.antall != null ? h('span', { className: 'ls-brikke-antall' }, p.antall, h('span', { className: 'ls-skjult' }, ' treff')) : null);
  }

  /* ---------- Filtergruppe ---------- */
  var filterTeller = 0;
  function Filtergruppe(p) {
    var idRef = React.useRef(null);
    if (idRef.current === null) idRef.current = 'ls-filter-' + (++filterTeller);
    return h('div', { role: 'group', 'aria-labelledby': idRef.current, className: cx('ls-filtergruppe', p.className) },
      h('div', { className: 'ls-filtergruppe-topp' },
        h('span', { id: idRef.current, className: 'ls-filtergruppe-tittel' }, p.tittel),
        p.notat ? h(Notat, { vinkel: -3, className: 'ls-filtergruppe-notat' }, p.notat) : null),
      p.undertittel ? h('span', { className: 'ls-filtergruppe-under' }, p.undertittel) : null,
      h('div', { className: cx('ls-filtergruppe-innhold', p.liste && 'er-liste') }, p.children));
  }

  /* ---------- Statusmerke ---------- */
  var STATUS = { na: 'Kan brukes nå', snart: 'Kommer snart', planlagt: 'Planlagt' };
  function Statusmerke(p) {
    var s = p.status || 'na';
    return h('span', { className: cx('ls-status', 'ls-status-' + s, p.className) }, p.children || STATUS[s]);
  }

  /* ---------- Produktkort ---------- */
  function Produktkort(p) {
    var fag = p.fag || 'matte';
    return h('a', { href: p.href || '#', className: cx('ls-produktkort', p.className) },
      h('div', { className: 'ls-produktkort-topp' },
        h(Fagmerke, { fag: fag }),
        h(Etikett, null, p.type),
        p.status ? h(Statusmerke, { status: p.status, className: 'ls-produktkort-status' }) : null),
      h('h3', { className: 'ls-produktkort-tittel' }, p.tittel),
      h('p', { className: 'ls-produktkort-tekst' }, p.beskrivelse),
      h('div', { className: 'ls-produktkort-bunn' },
        h('span', { className: 'ls-fagkode ls-farge-' + fag }, p.fagkoder),
        h('span', { className: 'ls-dempet' }, p.for)));
  }

  /* ---------- Ressursrad ---------- */
  function Ressursrad(p) {
    return h('a', { href: p.href || '#', className: cx('ls-rad', p.className) },
      h('span', { className: 'ls-rad-type' }, h(Fagmerke, { fag: p.fag || 'matte' }), h(Etikett, null, p.type)),
      h('span', { className: 'ls-rad-tittel' }, p.tittel),
      p.detalj ? h('span', { className: 'ls-rad-detalj' }, p.detalj) : null,
      p.for ? h('span', { className: 'ls-rad-for' }, p.for) : null);
  }

  /* ---------- Ressursgruppe ---------- */
  function Ressursgruppe(p) {
    return h('section', { className: cx('ls-gruppe', p.className), 'aria-label': p.tittel },
      h('div', { className: 'ls-gruppe-topp' },
        h('h3', { className: 'ls-gruppe-tittel' }, p.fag ? h(Fagmerke, { fag: p.fag }) : null, h('span', null, p.tittel)),
        p.meta ? h('span', { className: 'ls-gruppe-meta' }, p.meta) : null),
      p.children,
      p.merTekst ? h('button', { type: 'button', className: 'ls-gruppe-mer', onClick: p.vedMer },
        p.merTekst, h(Ikon, { navn: 'pil', storrelse: 18, strek: 2.4 })) : null);
  }

  /* ---------- Notat ---------- */
  function PilNedVenstre() {
    return h('svg', { width: 44, height: 44, viewBox: '0 0 44 44', fill: 'none', stroke: 'currentColor', strokeWidth: 2.4, strokeLinecap: 'round', strokeLinejoin: 'round' },
      h('path', { d: 'M40 8 C 24 6, 10 16, 8 36' }), h('path', { d: 'M2 27 L8 37 L17 30' }));
  }
  function PilVenstre() {
    return h('svg', { width: 44, height: 24, viewBox: '0 0 44 24', fill: 'none', stroke: 'currentColor', strokeWidth: 2.4, strokeLinecap: 'round', strokeLinejoin: 'round' },
      h('path', { d: 'M42 14 C 30 6, 16 8, 4 13' }), h('path', { d: 'M12 5 L4 13 L13 19' }));
  }
  function Notat(p) {
    var vinkel = p.vinkel == null ? -3 : p.vinkel;
    var stil = Object.assign({ transform: 'rotate(' + vinkel + 'deg)' }, p.style);
    return h('span', { 'aria-hidden': 'true', className: cx('ls-notat', p.className), style: stil },
      p.pil === 'ned-venstre' ? h(PilNedVenstre) : null,
      p.pil === 'venstre' ? h(PilVenstre) : null,
      h('span', null, p.children));
  }

  /* ---------- Understrek ---------- */
  function Understrek(p) {
    return h('span', { className: cx('ls-understrek', p.className) }, p.children);
  }

  /* ---------- Agentsteg ---------- */
  var TILSTAND = { ferdig: 'Ferdig', pagar: 'Pågår', venter: 'Venter' };
  function Agentsteg(p) {
    return h('div', { className: cx('ls-agent', p.className) },
      h('div', { className: 'ls-agent-topp' },
        h('span', null, p.tittel),
        p.fremdrift ? h('span', null, p.fremdrift) : null),
      h('ol', { className: 'ls-agent-liste' }, (p.steg || []).map(function (s, i) {
        var t = s.tilstand || 'venter';
        return h('li', { key: i, className: cx('ls-agent-steg', 'er-' + t), 'aria-current': t === 'pagar' ? 'step' : undefined },
          h(Ikon, { navn: t === 'ferdig' ? 'hake' : (t === 'pagar' ? 'pagar' : 'venter'), strek: t === 'venter' ? 2 : 2.6 }),
          h('span', { className: 'ls-agent-tekst' }, s.tekst),
          h('span', { className: 'ls-agent-tilstand' }, s.statustekst || TILSTAND[t]));
      })));
  }

  /* ---------- Formel ---------- */
  function Formel(p) {
    var ref = React.useRef(null);
    React.useEffect(function () {
      var el = ref.current;
      if (!el) return;
      if (window.katex) {
        try {
          window.katex.render(p.tex, el, { displayMode: !!p.blokk, throwOnError: false, output: 'htmlAndMathml' });
          return;
        } catch (e) { /* vis som tekst */ }
      }
      el.textContent = p.tekst || p.tex;
    }, [p.tex, p.tekst, p.blokk]);
    var cls = cx('ls-formel', p.blokk && 'ls-formel-blokk', p.markert && 'er-markert', p.className);
    var innhold = h('span', { ref: ref, className: 'ls-formel-uttrykk' });
    if (p.vedTrykk) {
      return h('button', {
        type: 'button', className: cx(cls, 'ls-formel-knapp'), onClick: p.vedTrykk,
        title: p.etikett || 'Spør om denne formelen'
      }, innhold, h('span', { className: 'ls-skjult' }, ', ' + (p.etikett || 'spør om denne formelen')));
    }
    return h('span', { className: cls }, innhold);
  }

  /* ---------- Kilder ---------- */
  function Kilder(p) {
    return h('div', { className: cx('ls-kilder', p.className) },
      h(Etikett, null, p.tittel || 'Kilder'),
      h('ul', null, (p.kilder || []).map(function (k, i) {
        return h('li', { key: i },
          h(Ikon, { navn: 'bok', storrelse: 16 }),
          h('a', { href: k.href || '#' }, k.tittel),
          k.kilde ? h('span', { className: 'ls-dempet' }, k.kilde) : null);
      })));
  }

  /* ---------- Melding ---------- */
  function Melding(p) {
    var rolle = p.rolle || 'agent';
    var fot = (p.kontrollert || (p.kilder && p.kilder.length)) ? h('div', { className: 'ls-melding-fot' },
      p.kontrollert ? h('span', { className: 'ls-kontrollert' }, h(Ikon, { navn: 'hake', storrelse: 16, strek: 2.6 }), 'Kontrollregnet med CAS') : null,
      p.kilder && p.kilder.length ? h(Kilder, { kilder: p.kilder }) : null) : null;
    return h('div', { className: cx('ls-melding', 'ls-melding-' + rolle, p.className) },
      h('span', { className: 'ls-melding-avsender' }, p.avsender || (rolle === 'agent' ? 'Matteo' : 'Deg')),
      h('div', { className: 'ls-melding-innhold' }, p.children),
      fot);
  }

  /* ---------- Hintliste ---------- */
  function Hintliste(p) {
    var hint = p.hint || [];
    var total = hint.length;
    var vist = p.vist == null ? 1 : p.vist;
    var losningVist = vist > total && !!p.losning;
    var kanNeste = vist < total || (vist === total && !!p.losning);
    var rader = hint.map(function (innhold, i) {
      var n = i + 1;
      if (n <= vist) {
        return h('li', { key: i, className: 'ls-hint' }, h('span', { className: 'ls-hint-nr' }, 'Hint ' + n), h('div', { className: 'ls-hint-tekst' }, innhold));
      }
      return h('li', { key: i, className: 'ls-hint er-skjult' }, h('span', { className: 'ls-hint-nr' }, 'Hint ' + n), h('span', null, 'Skjult til du ber om det.'));
    });
    if (losningVist) {
      rader.push(h('li', { key: 'losning', className: 'ls-hint er-losning' }, h(Etikett, null, 'Løsning'), h('div', { className: 'ls-hint-tekst' }, p.losning)));
    }
    var fremdrift = losningVist ? 'Løsningen er vist' : Math.min(vist, total) + ' av ' + total + ' hint vist';
    return h('section', { className: cx('ls-hintliste', p.className), 'aria-label': p.tittel || 'Hint' },
      h('div', { className: 'ls-hintliste-topp' },
        h('h2', { className: 'ls-hintliste-tittel' }, p.tittel || 'Hint'),
        h('span', { className: 'ls-hintliste-fremdrift', 'aria-live': 'polite' }, fremdrift)),
      h('ol', { className: 'ls-hintliste-liste' }, rader),
      h('div', { className: 'ls-hintliste-knapper' },
        kanNeste ? h(Knapp, { onClick: p.vedNeste }, vist < total ? 'Vis neste hint' : 'Vis løsningen') : null,
        h(Knapp, { variant: 'sekundar', onClick: p.vedNullstill }, 'Start på nytt')));
  }

  /* ---------- Graf ---------- */
  var grafTeller = 0;
  function Graf(p) {
    var W = p.bredde || 480, H = p.hoyde || 300, pad = 28;
    var x0 = p.x ? p.x[0] : -5, x1 = p.x ? p.x[1] : 5;
    var y0 = p.y ? p.y[0] : -5, y1 = p.y ? p.y[1] : 5;
    var steg = p.steg || 1;
    var idRef = React.useRef(null);
    if (idRef.current === null) idRef.current = 'ls-graf-klipp-' + (++grafTeller);
    function sx(x) { return pad + (x - x0) / (x1 - x0) * (W - 2 * pad); }
    function sy(y) { return H - pad - (y - y0) / (y1 - y0) * (H - 2 * pad); }
    var deler = [];
    deler.push(h('defs', { key: 'defs' }, h('clipPath', { id: idRef.current }, h('rect', { x: pad, y: pad, width: W - 2 * pad, height: H - 2 * pad }))));
    var prikker = [];
    for (var gx = Math.ceil(x0 / steg) * steg; gx <= x1 + 1e-9; gx += steg) {
      for (var gy = Math.ceil(y0 / steg) * steg; gy <= y1 + 1e-9; gy += steg) {
        prikker.push(h('circle', { key: gx + '_' + gy, cx: sx(gx), cy: sy(gy), r: 1.4, className: 'ls-graf-rute' }));
      }
    }
    deler.push(h('g', { key: 'rute' }, prikker));
    if (y0 <= 0 && y1 >= 0) {
      deler.push(h('path', { key: 'xa', d: 'M' + pad + ' ' + sy(0) + ' H' + (W - pad + 8), className: 'ls-graf-akse' }));
      deler.push(h('text', { key: 'xt', x: W - pad + 2, y: sy(0) + 18, className: 'ls-graf-tekst' }, 'x'));
    }
    if (x0 <= 0 && x1 >= 0) {
      deler.push(h('path', { key: 'ya', d: 'M' + sx(0) + ' ' + (H - pad) + ' V' + (pad - 8), className: 'ls-graf-akse' }));
      deler.push(h('text', { key: 'yt', x: sx(0) - 16, y: pad - 6, className: 'ls-graf-tekst' }, 'y'));
    }
    var innhold = [];
    (p.asymptoter || []).forEach(function (a, i) {
      if (a.x != null) innhold.push(h('path', { key: 'ax' + i, d: 'M' + sx(a.x) + ' ' + pad + ' V' + (H - pad), className: 'ls-graf-asymptote' }));
      if (a.y != null) innhold.push(h('path', { key: 'ay' + i, d: 'M' + pad + ' ' + sy(a.y) + ' H' + (W - pad), className: 'ls-graf-asymptote' }));
    });
    var spenn = y1 - y0;
    (p.kurver || []).forEach(function (k, i) {
      var d = '', penn = false, n = 320;
      for (var j = 0; j <= n; j++) {
        var x = x0 + (x1 - x0) * j / n;
        var y = k.f(x);
        if (!isFinite(y) || y < y0 - spenn || y > y1 + spenn) { penn = false; continue; }
        d += (penn ? 'L' : 'M') + sx(x).toFixed(1) + ' ' + sy(y).toFixed(1) + ' ';
        penn = true;
      }
      innhold.push(h('path', { key: 'k' + i, d: d, className: 'ls-graf-kurve ls-graf-' + (k.farge || 'matte') }));
    });
    deler.push(h('g', { key: 'innhold', clipPath: 'url(#' + idRef.current + ')' }, innhold));
    (p.kurver || []).forEach(function (k, i) {
      if (k.navn == null || k.navnVed == null) return;
      var yv = k.f(k.navnVed);
      deler.push(h('text', { key: 'kn' + i, x: sx(k.navnVed) + 8, y: sy(yv) - 8, className: 'ls-graf-kurvenavn ls-graf-' + (k.farge || 'matte') }, k.navn));
    });
    var svg = h('svg', { viewBox: '0 0 ' + W + ' ' + H, role: 'img', 'aria-label': p.beskrivelse || 'Graf' }, deler);
    var punkter = (p.punkter || []).map(function (pt, i) {
      var left = (sx(pt.x) / W * 100) + '%';
      var top = (sy(pt.y) / H * 100) + '%';
      var valgt = p.valgt === i;
      var navn = (pt.etikett || 'Punkt') + ' (' + tall(pt.x) + ', ' + tall(pt.y) + ')' + (pt.hull ? ', ikke definert her' : '');
      return h(React.Fragment, { key: i },
        h('button', {
          type: 'button', className: cx('ls-graf-punkt', pt.hull && 'er-hull', valgt && 'er-valgt'),
          style: { left: left, top: top }, 'aria-pressed': valgt, 'aria-label': navn,
          onClick: function () { if (p.vedValg) p.vedValg(i, pt); }
        }, h('span', { 'aria-hidden': 'true' })),
        pt.etikett ? h('span', { className: 'ls-graf-etikett', style: { left: left, top: top }, 'aria-hidden': 'true' }, pt.etikett) : null);
    });
    return h('div', { className: cx('ls-graf', p.className), style: { maxWidth: W + 'px' } }, svg, punkter);
  }

  /* ---------- Bildeopplasting ---------- */
  var opplastingTeller = 0;
  function Bildeopplasting(p) {
    var idRef = React.useRef(null);
    if (idRef.current === null) idRef.current = p.id || ('ls-bilde-' + (++opplastingTeller));
    var st = React.useState(null), fil = st[0], settFil = st[1];
    return h('div', { className: cx('ls-opplasting', p.className) },
      h('input', {
        id: idRef.current, type: 'file', accept: 'image/*', capture: 'environment', className: 'ls-skjult-input',
        onChange: function (e) {
          var f = e.target.files && e.target.files[0];
          settFil(f ? f.name : null);
          if (p.vedValg) p.vedValg(f || null);
        }
      }),
      h('label', { htmlFor: idRef.current, className: 'ls-opplasting-sone' },
        h(Ikon, { navn: 'kamera', storrelse: 28 }),
        h('span', { className: 'ls-opplasting-tittel' }, p.etikett || 'Ta bilde av utregningen'),
        h('span', { className: 'ls-dempet', 'aria-live': 'polite' }, fil ? 'Valgt: ' + fil : (p.hjelpetekst || 'Eller velg et bilde fra mobilen eller PC-en.'))));
  }

  /* ---------- Lesemodus ---------- */
  var LAGRET = 'ls-lesemodus';
  function hentLesemodus() {
    if (document.documentElement.getAttribute('data-lesemodus') === 'dysleksi') return true;
    try { return window.localStorage.getItem(LAGRET) === 'dysleksi'; } catch (e) { return false; }
  }
  function settLesemodus(pa) {
    var el = document.documentElement;
    if (pa) el.setAttribute('data-lesemodus', 'dysleksi');
    else el.removeAttribute('data-lesemodus');
    try { window.localStorage.setItem(LAGRET, pa ? 'dysleksi' : ''); } catch (e) { /* lagres ikke */ }
  }
  function Lesemodus(p) {
    var st = React.useState(hentLesemodus), pa = st[0], settPa = st[1];
    React.useEffect(function () { settLesemodus(pa); }, [pa]);
    return h('button', {
      type: 'button', role: 'switch', 'aria-checked': pa,
      className: cx('ls-bryter', pa && 'er-pa', p.className),
      onClick: function () { settPa(!pa); if (p.vedEndring) p.vedEndring(!pa); }
    },
      h('span', { className: 'ls-bryter-spor', 'aria-hidden': 'true' }, h('span', { className: 'ls-bryter-knott' })),
      h('span', { className: 'ls-bryter-tekst' }, p.etikett || 'Dysleksivennlig skrift'),
      h('span', { className: 'ls-bryter-tilstand', 'aria-hidden': 'true' }, pa ? 'På' : 'Av'));
  }

  var eksport = {
    Knapp: Knapp, Ikon: Ikon, Etikett: Etikett, Sokefelt: Sokefelt, Segmentvalg: Segmentvalg,
    Brikke: Brikke, Filtergruppe: Filtergruppe, Fagmerke: Fagmerke, Statusmerke: Statusmerke,
    Produktkort: Produktkort, Ressursrad: Ressursrad, Ressursgruppe: Ressursgruppe,
    Notat: Notat, Understrek: Understrek, Agentsteg: Agentsteg, Melding: Melding,
    Formel: Formel, Hintliste: Hintliste, Kilder: Kilder, Graf: Graf, Bildeopplasting: Bildeopplasting,
    Lesemodus: Lesemodus, hentLesemodus: hentLesemodus, settLesemodus: settLesemodus
  };
  window.LektorSeland = Object.assign(window.LektorSeland || {}, eksport);
})();
