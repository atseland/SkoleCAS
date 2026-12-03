// Dialogene for innstillinger, egenskaper, eksport, utskrift og eksamensmodus.
import { Match, Show, Switch } from "solid-js";
import { dialog, setDialog } from "../commands";
import { propertiesFor, renaming, setPropertiesFor, setRenaming } from "../selection";
import RenameDialog from "./RenameDialog";
import { ExamEndDialog, ExamStartDialog, ExamSummaryDialog } from "./ExamDialogs";
import SettingsExport from "./SettingsExport";
import SettingsPreferences from "./SettingsPreferences";
import SettingsPrint from "./SettingsPrint";
import SettingsProperties from "./SettingsProperties";

export default function SettingsDialogs() {
  const close = () => setDialog(undefined);
  return (
    <>
      <Switch>
        <Match when={dialog() === "settings"}>
          <SettingsPreferences onClose={close} />
        </Match>
        <Match when={dialog() === "export"}>
          <SettingsExport onClose={close} />
        </Match>
        <Match when={dialog() === "print"}>
          <SettingsPrint onClose={close} />
        </Match>
        <Match when={dialog() === "examStart"}>
          <ExamStartDialog onClose={close} />
        </Match>
        <Match when={dialog() === "examEnd"}>
          <ExamEndDialog onClose={close} />
        </Match>
      </Switch>
      <Show when={propertiesFor()} keyed>
        {(ids) => <SettingsProperties ids={ids} onClose={() => setPropertiesFor(undefined)} />}
      </Show>
      {/* --- layout-ux --- */}
      <Show when={renaming()} keyed>
        {(id) => <RenameDialog id={id} onClose={() => setRenaming(undefined)} />}
      </Show>
      <ExamSummaryDialog />
    </>
  );
}
