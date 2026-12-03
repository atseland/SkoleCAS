import { createSignal, For } from "solid-js";
import AlgebraPanel from "./components/AlgebraPanel";
import GraphicsView from "./components/GraphicsView";

const APPS = ["Graf", "Geometri", "3D", "CAS", "Sannsynlighet", "Kalkulator"];

export default function App() {
  const [revision, setRevision] = createSignal(0);

  return (
    <div class="app">
      <header class="topbar">
        <h1>SkoleCAS</h1>
        <nav aria-label="Velg app">
          <For each={APPS}>
            {(name, index) => (
              // Plassholder: bare grafvisningen finnes foreløpig.
              <button type="button" disabled={index() > 0} aria-current={index() === 0}>
                {name}
              </button>
            )}
          </For>
        </nav>
      </header>
      <main>
        <AlgebraPanel onChange={() => setRevision((r) => r + 1)} />
        <GraphicsView view="graphics" revision={revision()} />
      </main>
    </div>
  );
}
