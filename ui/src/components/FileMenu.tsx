import { createSignal, Show } from "solid-js";
import type { AppDialog } from "../commands";
import { EXAM_MODE_ENABLED, type MenuAction } from "../generated/contract";
import type { RecentFile } from "../api";
import { fileCommand, openDocument, recentFiles } from "../files";
import { exam, examActive, examRules, showLastLog } from "../exam";
import { t, type Key } from "../i18n";
import ContextMenu, { type MenuItem, type MenuSection } from "./ContextMenu";

export default function FileMenu() {
  const [menu, setMenu] = createSignal<{ x: number; y: number; recent: RecentFile[] }>();

  async function show(button: HTMLElement) {
    // WebKit gir ikke knapper fokus ved klikk; det menyen åpner, skal gi fokus tilbake hit.
    button.focus();
    const box = button.getBoundingClientRect();
    setMenu({ x: box.left, y: box.bottom + 4, recent: await recentFiles() });
  }

  // Gruppene i menyen, med hurtigtastene `App.tsx` tar.
  const mac = navigator.platform.startsWith("Mac");
  const shortcut = (key: string, shift = false) => ({
    shown: mac ? `${shift ? "⇧" : ""}⌘${key}` : `Ctrl+${shift ? `${t("filemenu.shift")}+` : ""}${key}`,
    keys: `${mac ? "Meta" : "Control"}+${shift ? "Shift+" : ""}${key}`,
  });
  const command = (id: MenuAction | AppDialog, label: Key, keys?: MenuItem["shortcut"]): MenuItem => ({
    label: t(label),
    run: () => fileCommand(id),
    shortcut: keys,
  });
  /** Mappen filen ligger i, så filer med samme navn kan skilles. */
  const folder = (path: string) => path.replace(/[/\\][^/\\]*$/, "");

  const sections = (recent: RecentFile[]): MenuSection[] => [
    {
      items: [
        command("new", "file.new", shortcut("N")),
        ...(examRules().readFiles ? [command("open", "file.open", shortcut("O"))] : []),
        command("save", "file.save", shortcut("S")),
        command("saveAs", "file.saveAs", shortcut("S", true)),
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
        command("export", "prefs.menu.export", shortcut("E")),
        command("animation", "animation.menu"),
        command("print", "prefs.menu.print", shortcut("P")),
      ],
    },
    {
      // Samme overskrift og valg som nederst i verktøypanelet.
      heading: t("tools.custom"),
      items: [
        command("toolCreate", "tools.menu.create"),
        command("toolManage", "tools.menu.manage"),
      ],
    },
    // Eksamensmodus er bevisst avskrudd (brukerens beslutning 2026-12-07); se EXAM_MODE_ENABLED.
    ...(!EXAM_MODE_ENABLED && !examActive()
      ? []
      : [{
      items: [
        examActive()
          ? command("examEnd", "prefs.menu.examEnd")
          : command("examStart", "prefs.menu.examStart"),
        ...(exam().log
          ? [{ label: t("exam.lastLog"), run: () => void showLastLog() }]
          : []),
      ],
    }]),
    { items: [command("settings", "prefs.menu.settings", shortcut(","))] },
  ];

  return (
    <>
      <button type="button" aria-haspopup="menu" onClick={(e) => void show(e.currentTarget)}>
        {t("file.menu")}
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
