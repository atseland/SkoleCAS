/** Plattformene SkoleCAS skriver hurtigtaster for. */
export type Plattform = 'windows' | 'mac' | 'chromebook';
/** Kommandoer med hurtigtast. Se seksjonen «Hurtigtaster». */
export type Kommando = 'ny' | 'apne' | 'lagre' | 'lagreSom' | 'eksporter' | 'skrivUt' | 'innstillinger' | 'hjelp' | 'angre' | 'gjorOm' | 'giNyttNavn' | 'dupliser' | 'egenskaper' | 'slett' | 'kjor' | 'stopp';
export interface Snarvei {
  /** Slik tasten vises for plattformen, f.eks. «Ctrl+N» eller «⌘N». */
  tekst: string;
  /** Verdien til aria-keyshortcuts. */
  aria: string;
}
declare global {
  interface Window {
    SkoleCAS: {
      /** De åtte arbeidsområdene i fast rekkefølge, slik de står i toppfeltet. */
      arbeidsomrader: string[];
      /** [Windows, Mac, Chromebook, aria Windows/Chromebook, aria Mac, aria Chromebook (valgfri)] per kommando. */
      snarveier: Record<Kommando, string[]>;
      /** Finner plattformen fra nettleseren. */
      plattform(): Plattform;
      /** Hurtigtasten for en kommando, for gitt plattform eller den som er funnet. */
      snarvei(kommando: Kommando, plattform?: Plattform): Snarvei | null;
    };
  }
}
