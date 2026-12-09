// Vindusbytte (alt-tab, Cmd-Tab, klikk i et annet program) skal ikke sende inn halvferdig inntasting.
//
// Målt i den ekte appen (WKWebView, macOS, ui/e2e-app/fokus.test.mjs): når vinduet mister fokus,
// kommer `change` og så `blur` på selve feltet, og `document.activeElement` er fortsatt feltet. Så
// kommer `blur` på `window`. Ingen `focusout` og ingen `visibilitychange`. Når vinduet får fokus
// igjen, kommer `focus` på `window` og på feltet, som aldri mistet plassen sin.
// Når fokus flytter seg i appen (klikk, Tab, `blur()`), er aktivt element derimot `body` når `blur`
// kommer. Det skiller de to, uten at vi trenger `document.hasFocus()`, som er `false` også i
// bakgrunnsvinduet til e2e-testene.

/** Kom denne `blur`- eller `change`-hendelsen av at vinduet mistet fokus, ikke av at fokus flyttet seg i appen? */
export function leftWithWindow(event: Event): boolean {
  return event.target instanceof Element && event.target === document.activeElement;
}

type TextField = HTMLInputElement | HTMLTextAreaElement;

const TEXT_TYPES = new Set(["text", "search", "url", "tel", "email", "password", "number"]);

function isTextField(target: EventTarget | null): target is TextField {
  if (target instanceof HTMLTextAreaElement) return true;
  return target instanceof HTMLInputElement && TEXT_TYPES.has(target.type);
}

/** Felt der vindusbyttet slukte `change`: teksten står i feltet, men er ikke sendt inn ennå. */
const held = new WeakSet<EventTarget>();
let releasing = false;
/** Enter er nede: en `change` nå er en bevisst innsending, ikke et vindusbytte. */
let enterDown = false;

/** Send inn det som ble holdt tilbake, som om feltet nettopp hadde sendt `change` selv. */
function release(field: TextField) {
  if (!held.delete(field)) return;
  releasing = true;
  try {
    field.dispatchEvent(new Event("change", { bubbles: true }));
  } finally {
    releasing = false;
  }
}

/**
 * Nettleseren sender `change` fra et tekstfelt når det mister fokus, også når det er vinduet som
 * mister det. Der er `change` en innsending (sannsynlighetsparametre, egenskaper m.fl.), så den
 * holdes tilbake til eleven gjør noe bevisst: Enter, eller at fokus flytter seg i appen. Nettleseren
 * husker bare den siste verdien den sendte `change` for, så den sender ikke på nytt av seg selv.
 */
export function holdChangeOnWindowSwitch(): () => void {
  const change = (event: Event) => {
    const target = event.target;
    if (!isTextField(target)) return;
    if (releasing) return;
    if (leftWithWindow(event) && !enterDown) {
      held.add(target);
      event.stopImmediatePropagation();
    } else {
      // Nettleseren sendte selv (mer er skrevet siden sist), og den sender hele verdien.
      held.delete(target);
    }
  };
  const key = (event: KeyboardEvent) => {
    if (event.key === "Enter") enterDown = true;
  };
  // Enter sender `change` før `keyup`. Kom ingen, er det fordi verdien er lik den nettleseren sist
  // sendte for, så det holdte slippes her.
  const keyup = (event: KeyboardEvent) => {
    if (event.key !== "Enter") return;
    enterDown = false;
    if (isTextField(event.target)) release(event.target);
  };
  // Mistet vinduet fokus mens Enter var nede, kommer ikke `keyup`; nytt fokus nullstiller.
  const focus = () => {
    enterDown = false;
  };
  // Fokus flyttet seg i appen: det holdte slippes før feltets egne `blur`-behandlere.
  const blur = (event: Event) => {
    if (isTextField(event.target) && !leftWithWindow(event)) release(event.target);
  };
  window.addEventListener("change", change, true);
  window.addEventListener("keydown", key, true);
  window.addEventListener("keyup", keyup, true);
  window.addEventListener("blur", blur, true);
  window.addEventListener("focus", focus, true);
  return () => {
    window.removeEventListener("focus", focus, true);
    window.removeEventListener("change", change, true);
    window.removeEventListener("keydown", key, true);
    window.removeEventListener("keyup", keyup, true);
    window.removeEventListener("blur", blur, true);
  };
}
