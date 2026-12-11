// Dialogene for innstillinger, egenskaper, eksport, utskrift, eksamensmodus og «Om SkoleCAS».
import { lazy, Match, Show, Suspense, Switch } from "solid-js";
import { dialog, setDialog } from "../commands";
import { closeProperties, propertiesFor, renaming, setRenaming } from "../selection";
import RenameDialog from "./RenameDialog";
import { ExamEndDialog, ExamStartDialog, ExamSummaryDialog } from "./ExamDialogs";
import SettingsExport from "./SettingsExport";
import SettingsPreferences from "./SettingsPreferences";
import SettingsPrint from "./SettingsPrint";
import Dialog from "./Dialog";
import SettingsProperties, { propertiesTitle } from "./SettingsProperties";

// Lisenstekstene er over 100 kB; de lastes først når visningen åpnes.
const AboutDialog = lazy(() => import("./AboutDialog"));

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
        <Match when={dialog() === "about"}>
          <Suspense>
            <AboutDialog onClose={close} />
          </Suspense>
        </Match>
      </Switch>
      <Show when={propertiesFor()} keyed>
        {(ids) => (
          <Dialog title={propertiesTitle(ids)} onCancel={closeProperties} class="dialog-egenskaper">
            <SettingsProperties ids={ids} onClose={closeProperties} />
          </Dialog>
        )}
      </Show>
      <Show when={renaming()} keyed>
        {(id) => <RenameDialog id={id} onClose={() => setRenaming(undefined)} />}
      </Show>
      <ExamSummaryDialog />
    </>
  );
}
