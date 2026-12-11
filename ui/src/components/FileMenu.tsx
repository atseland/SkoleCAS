// Filknappen i toppfeltet: dokumentnavn og status, og Arkiv-menyen med gruppene fra designet.
import { createSignal, Show } from "solid-js";
import type { AppDialog } from "../commands";
import type { MenuAction } from "../generated/contract";
import type { RecentFile } from "../api";
import { CUSTOM_TOOLS_ENABLED } from "../flags";
import { fileCommand, openDocument, recentFiles } from "../files";
import { openHelp } from "../help";
import { t, type Key } from "../i18n";
import { shortcut, type ShortcutId } from "../shortcuts";
import { documentState } from "../state";
import ContextMenu, { type MenuItem, type MenuSection } from "./ContextMenu";
import { ariaBool } from "../aria";

/** Én meny for to knapper: filnavnet og menyknappen helt til høyre (brukerens valg 2026-12-08). */
const [menu, setMenu] = createSignal<{ x: number; y: number; recent: RecentFile[] }>();

/** Åpne menyen under knappen; `right` legger den inntil høyre kant (menyen holdes inne i vinduet). */
async function show(button: HTMLElement, right = false) {
  // WebKit gir ikke knapper fokus ved klikk; det menyen åpner, skal gi fokus tilbake hit.
  button.focus();
  const box = button.getBoundingClientRect();
  setMenu({ x: right ? box.right : box.left, y: box.bottom + 4, recent: await recentFiles() });
}

/** Menyknappen (☰) ytterst til høyre i toppfeltet. Åpner samme meny som filnavnet. */
export function MenuButton() {
  return (
    <button
      type="button"
      class="ikonknapp"
      aria-label={t("filemenu.button")}
      title={t("filemenu.button")}
      aria-haspopup="menu"
      aria-expanded={ariaBool(menu() !== undefined)}
      onClick={(e) => void show(e.currentTarget, true)}
    >
      <svg class="ik" viewBox="0 0 24 24" aria-hidden="true">
        <path d="M4 7h16M4 12h16M4 17h16" />
      </svg>
    </button>
  );
}

export default function FileMenu() {
  const command = (id: MenuAction | AppDialog, label: Key, keys?: ShortcutId): MenuItem => ({
    label: t(label),
    run: () => fileCommand(id),
    shortcut: keys ? shortcut(keys) : undefined,
  });
  /** Mappen filen ligger i, så filer med samme navn kan skilles. */
  const folder = (path: string) => path.replace(/[/\\][^/\\]*$/, "");

  const sections = (recent: RecentFile[]): MenuSection[] => [
    {
      items: [
        command("new", "file.new", "new"),
        command("open", "file.open", "open"),
        command("save", "file.save", "save"),
        command("saveAs", "file.saveAs", "saveAs"),
      ],
    },
    {
      heading: t("filemenu.recent"),
      items: recent.map((f) => ({
        label: t("file.recent", { name: f.name }),
        short: f.name,
        detail: folder(f.path),
        run: () => openDocument(f.path),
      })),
    },
    {
      items: [
        command("export", "prefs.menu.export", "export"),
        command("animation", "animation.menu"),
        command("print", "prefs.menu.print", "print"),
      ],
    },
    // Egne verktøy er koblet ut (brukerens beslutning 2026-12-08); se CUSTOM_TOOLS_ENABLED.
    ...(CUSTOM_TOOLS_ENABLED
      ? [
          {
            // Samme overskrift og valg som nederst i verktøypanelet.
            heading: t("tools.custom"),
            items: [
              command("toolCreate", "tools.menu.create"),
              command("toolManage", "tools.menu.manage"),
            ],
          },
        ]
      : []),
    {
      items: [
        command("settings", "prefs.menu.settings", "settings"),
        {
          label: t("file.help"),
          run: () => void openHelp(),
          shortcut: shortcut("help"),
        },
        command("about", "about.menu"),
      ],
    },
  ];

  const status = () => {
    const { name, dirty } = documentState();
    return name !== null && !dirty ? t("document.saved") : t("document.notSaved");
  };
  const name = () => documentState().name ?? t("document.untitled");

  return (
    <>
      <button
        type="button"
        class="filknapp"
        title={`${name()}. ${status()}`}
        aria-haspopup="menu"
        aria-expanded={ariaBool(menu() !== undefined)}
        onClick={(e) => void show(e.currentTarget)}
      >
        <span class="filtekst">
          <span class="visually-hidden">{t("file.menu")}: </span>
          <span class="filnavn">{name()}</span>
          <span class="filstatus">{status()}</span>
        </span>
        <svg class="ik ik-s" viewBox="0 0 24 24" aria-hidden="true">
          <path d="m6 9 6 6 6-6" />
        </svg>
      </button>
      <Show when={menu()}>
        {(m) => (
          <ContextMenu
            x={m().x}
            y={m().y}
            label={t("file.menu")}
            sections={sections(m().recent)}
            onClose={() => setMenu(undefined)}
          />
        )}
      </Show>
    </>
  );
}
