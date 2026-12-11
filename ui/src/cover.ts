// En visning som dekker appen uten å være en `<dialog>`, f.eks. utskrift: fokus flyttes dit, alt
// utenfor tas ut av tastaturrekkefølgen og skjermleseren, og fokus gis tilbake etterpå.
import { onCleanup, onSettled } from "solid-js";

export function useCover(view: () => HTMLElement) {
  const before = document.activeElement;
  const covered: HTMLElement[] = [];
  onSettled(() => {
    // Søsknene på hvert nivå opp til appen.
    for (
      let node = view();
      node.parentElement && !node.matches(".app");
      node = node.parentElement
    ) {
      for (const other of node.parentElement.children) {
        if (other !== node && other instanceof HTMLElement && !other.inert) covered.push(other);
      }
    }
    covered.forEach((e) => (e.inert = true));
    view().querySelector("button")?.focus();
  });
  onCleanup(() => {
    covered.forEach((e) => (e.inert = false));
    if (before instanceof HTMLElement && before.isConnected) before.focus();
  });
}
