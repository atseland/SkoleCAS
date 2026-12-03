import { createSignal, Show } from "solid-js";
import type { RecentFile } from "../api";
import { fileCommand, openDocument, recentFiles } from "../files";
import { exam, examActive, showLastLog } from "../exam";
import { t } from "../i18n";
import ContextMenu from "./ContextMenu";

export default function FileMenu() {
  const [menu, setMenu] = createSignal<{ x: number; y: number; recent: RecentFile[] }>();

  async function show(button: HTMLElement) {
    const box = button.getBoundingClientRect();
    setMenu({ x: box.left, y: box.bottom + 4, recent: await recentFiles() });
  }

  const items = (recent: RecentFile[]) => [
    ...(["new", "open", "save", "saveAs"] as const)
      .filter((id) => id !== "open" || !examActive())
      .map((id) => ({
        label: t(`file.${id}`),
        run: () => fileCommand(id),
      })),
    // --- settings/export/exam ---
    ...(["settings", "export", "print", examActive() ? "examEnd" : "examStart"] as const).map(
      (id) => ({ label: t(`prefs.menu.${id}`), run: () => fileCommand(id) }),
    ),
    // --- /settings/export/exam ---
    // --- skall ---
    ...(exam().log && !examActive()
      ? [{ label: t("exam.lastLog"), run: () => void showLastLog() }]
      : []),
    // --- custom tools ---
    { label: t("tools.menu.create"), run: () => fileCommand("toolCreate") },
    { label: t("tools.menu.manage"), run: () => fileCommand("toolManage") },
    // --- animation export ---
    { label: t("animation.menu"), run: () => fileCommand("animation") },
    ...recent.map((f) => ({
      label: t("file.recent", { name: f.name }),
      run: () => openDocument(f.path),
    })),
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
            items={items(m().recent)}
            onClose={() => setMenu(undefined)}
          />
        )}
      </Show>
    </>
  );
}
