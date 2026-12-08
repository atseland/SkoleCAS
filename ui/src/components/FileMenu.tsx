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

export default function FileMenu() {
  const [menu, setMenu] = createSignal<{ x: number; y: number; recent: RecentFile[] }>();

  async function show(button: HTMLElement) {
    // WebKit gir ikke knapper fokus ved klikk; det menyen åpner, skal gi fokus tilbake hit.
    button.focus();
    const box = button.getBoundingClientRect();
    setMenu({ x: box.left, y: box.bottom + 4, recent: await recentFiles() });
  }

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
            items: [command("toolCreate", "tools.menu.create"), command("toolManage", "tools.menu.manage")],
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
        aria-expanded={menu() !== undefined}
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
