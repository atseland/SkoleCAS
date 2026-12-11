// Dialogene «Lag nytt verktøy» og «Administrer verktøy».
import { createSignal, For, Match, onSettled, Show, Switch } from "solid-js";
import { dialog, setDialog } from "../commands";
import { changeTools, ICONS, kindKey, loadTools, PREFIX, shelves } from "../customTools";
import { customToolsApi, type Candidate, type CustomTool, type Scope } from "../customToolsApi";
import { t, type Key } from "../i18n";
import { setTool } from "../layout";
import { marked } from "../selection";
import { latest, objects } from "../state";
import Dialog from "./Dialog";
import Icon, { iconOr } from "./Icon";
import { Check } from "./SettingsPreferences";
import { ariaBool } from "../aria";

const kindName = (kind: string) => t(`tools.kind.${kindKey(kind)}` as Key);
const reason = (e: unknown) => (typeof e === "string" ? e : String(e));

function IconChoice(props: { value: string; onChange: (icon: string) => void }) {
  return (
    <fieldset class="export-group">
      <legend>{t("tools.icon")}</legend>
      <div class="icon-choice">
        <For each={ICONS}>
          {(name) => (
            <label title={t(`tool.${name}` as Key)}>
              <input
                type="radio"
                name="tool-icon"
                class="visually-hidden"
                aria-label={t(`tool.${name}` as Key)}
                checked={props.value === name}
                onChange={() => props.onChange(name)}
              />
              <span aria-hidden="true">
                <Icon name={name} />
              </span>
            </label>
          )}
        </For>
      </div>
    </fieldset>
  );
}

function CreateDialog(props: { onClose: () => void }) {
  const [name, setName] = createSignal("");
  const [help, setHelp] = createSignal("");
  const [icon, setIcon] = createSignal<string>(ICONS[0]);
  const [outputs, setOutputs] = createSignal<number[]>([]);
  const [candidates, setCandidates] = createSignal<Candidate[]>([]);
  /** Inndataene i den rekkefølgen de skal velges. */
  const [inputs, setInputs] = createSignal<number[]>([]);
  const [library, setLibrary] = createSignal(false);
  const [problem, setProblem] = createSignal<string>();
  /** Veiviseren: 1 utdata, 2 inndata, 3 navn og ikon. */
  const [step, setStep] = createSignal(1);

  const dependent = () => objects().filter((o) => o.name !== null);

  const propose = latest(async (chosen: number[]) => {
    const found = chosen.length > 0 ? await customToolsApi.candidates(chosen) : [];
    setCandidates(found);
    setInputs(found.filter((c) => c.proposed).map((c) => c.id));
  });

  function choose(id: number, on: boolean) {
    const next = on ? [...outputs(), id] : outputs().filter((x) => x !== id);
    setOutputs(next);
    setProblem(undefined);
    void propose(next);
  }

  onSettled(() => {
    const chosen = dependent()
      .filter((o) => marked().has(o.id))
      .map((o) => o.id);
    if (chosen.length > 0) {
      setOutputs(chosen);
      void propose(chosen);
    }
  });

  const candidate = (id: number) => candidates().find((c) => c.id === id);

  function shift(at: number, delta: number) {
    const next = [...inputs()];
    const to = at + delta;
    if (to < 0 || to >= next.length) return;
    [next[at], next[to]] = [next[to], next[at]];
    setInputs(next);
  }

  const canNext = () =>
    step() === 1 ? outputs().length > 0 : step() === 2 ? inputs().length > 0 : false;

  async function create(event: Event) {
    event.preventDefault();
    // Enter før siste steg går videre, den lager ikke verktøyet.
    if (step() < 3) {
      if (canNext()) setStep(step() + 1);
      return;
    }
    setProblem(undefined);
    try {
      await propose.idle();
      const chosen = name().trim();
      await changeTools(
        customToolsApi.create({
          name: chosen,
          help: help(),
          icon: icon(),
          inputs: inputs(),
          outputs: outputs(),
          library: library(),
        }),
      );
      setTool(PREFIX + chosen);
      props.onClose();
    } catch (e) {
      setProblem(reason(e));
    }
  }

  const STEPS: Key[] = ["tools.step.1", "tools.step.2", "tools.step.3"];

  return (
    <Dialog
      title={t("tools.create.title")}
      subtitle={<p class="hjelp">{t("tools.create.intro")}</p>}
      class="lag-verktoy"
      closeLabel={t("common.close")}
      onCancel={props.onClose}
    >
      <form class="wide-form" onSubmit={(e) => void create(e)}>
        <ol class="tool-steps" aria-label={t("tools.steps")}>
          <For each={STEPS}>
            {(label, at) => (
              <li
                aria-current={step() === at() + 1 ? "step" : undefined}
                class={{ ferdig: step() > at() + 1 }}
              >
                <span class="tool-step-merke">
                  {step() > at() + 1 ? (
                    <svg class="ik ik-s" viewBox="0 0 24 24" aria-hidden="true">
                      <path d="m5 12 5 5 9-10" />
                    </svg>
                  ) : (
                    at() + 1
                  )}
                </span>
                {t(label)}
              </li>
            )}
          </For>
        </ol>
        <Show when={step() === 1}>
          <fieldset class="tool-step">
            <legend>{t("tools.outputs")}</legend>
            <p class="hint">{t("tools.outputs.help")}</p>
            <div class="tool-objects">
              <For each={dependent()} fallback={<p class="hint">{t("tools.outputs.none")}</p>}>
                {(o) => (
                  <Check
                    label={o.text.startsWith(o.name ?? "") ? o.text : `${o.name}: ${o.text}`}
                    checked={outputs().includes(o.id)}
                    onChange={(on) => choose(o.id, on)}
                  />
                )}
              </For>
            </div>
          </fieldset>
        </Show>
        <Show when={step() === 2}>
          <fieldset class="tool-step">
            <legend>{t("tools.inputs")}</legend>
            <p class="hint">{t("tools.inputs.help")}</p>
            <ol class="tool-order" aria-label={t("tools.inputs.order")}>
              <For each={inputs()}>
                {(id, at) => (
                  <li>
                    <span class="mono dempet">{at() + 1}.</span>
                    <span class="tool-order-navn">
                      <i class="mat">{candidate(id)?.name}</i>{" "}
                      <span class="liten dempet">{kindName(candidate(id)?.kind ?? "")}</span>
                    </span>
                    <button
                      type="button"
                      class="ikonknapp kant"
                      aria-label={t("tools.up", { name: candidate(id)?.name ?? "" })}
                      disabled={at() === 0}
                      onClick={() => shift(at(), -1)}
                    >
                      <svg class="ik" viewBox="0 0 24 24" aria-hidden="true">
                        <path d="M12 19V5M6 11l6-6 6 6" />
                      </svg>
                    </button>
                    <button
                      type="button"
                      class="ikonknapp kant"
                      aria-label={t("tools.down", { name: candidate(id)?.name ?? "" })}
                      disabled={at() === inputs().length - 1}
                      onClick={() => shift(at(), 1)}
                    >
                      <svg class="ik" viewBox="0 0 24 24" aria-hidden="true">
                        <path d="M12 5v14M6 13l6 6 6-6" />
                      </svg>
                    </button>
                  </li>
                )}
              </For>
            </ol>
            <div class="tool-objects">
              <For each={candidates()}>
                {(c) => (
                  <Check
                    label={t("tools.inputs.use", { name: c.name, kind: kindName(c.kind) })}
                    checked={inputs().includes(c.id)}
                    onChange={(on) =>
                      setInputs(on ? [...inputs(), c.id] : inputs().filter((x) => x !== c.id))
                    }
                  />
                )}
              </For>
            </div>
          </fieldset>
        </Show>
        <Show when={step() === 3}>
          <div class="tool-step">
            <label class="field-row">
              <span>{t("tools.name")}</span>
              <input
                type="text"
                required
                maxlength={40}
                spellcheck="false"
                autocomplete="off"
                value={name()}
                onInput={(e) => setName(e.currentTarget.value)}
              />
            </label>
            <label class="field-row">
              <span>{t("tools.help")}</span>
              <textarea
                rows={2}
                maxlength={500}
                value={help()}
                onInput={(e) => setHelp(e.currentTarget.value)}
              />
            </label>
            <IconChoice value={icon()} onChange={setIcon} />
            <Show when={!shelves().libraryHidden}>
              <Check label={t("tools.toLibrary")} checked={library()} onChange={setLibrary} />
            </Show>
          </div>
        </Show>
        <Show when={problem()}>
          <p class="error" role="alert">
            {problem()}
          </p>
        </Show>
        <div class="actions">
          <Show when={step() > 1}>
            <button type="button" class="leading tekstknapp" onClick={() => setStep(step() - 1)}>
              <svg class="ik" viewBox="0 0 24 24" aria-hidden="true">
                <path d="M15 6l-6 6 6 6" />
              </svg>
              {t("tools.back")}
            </button>
          </Show>
          <button type="button" onClick={() => props.onClose()}>
            {t("common.cancel")}
          </button>
          <Show
            when={step() < 3}
            fallback={
              <button type="submit" class="primary" disabled={name().trim() === ""}>
                {t("tools.create.confirm")}
              </button>
            }
          >
            <button type="submit" class="primary" disabled={!canNext()}>
              {t("tools.next")}
            </button>
          </Show>
        </div>
      </form>
    </Dialog>
  );
}

function ToolRow(props: {
  tool: CustomTool;
  scope: Scope;
  first: boolean;
  last: boolean;
  run: (action: () => Promise<void>) => Promise<boolean>;
  onUse: () => void;
}) {
  const [editing, setEditing] = createSignal(false);
  // oxlint-disable-next-line solid/reactivity -- utkastet starter fra raden; `For` er nøklet på verktøyet, så en lagret endring gir ny rad
  const { name: savedName, help: savedHelp, icon: savedIcon } = props.tool;
  const [name, setName] = createSignal(savedName);
  const [help, setHelp] = createSignal(savedHelp);
  const [icon, setIcon] = createSignal(savedIcon);
  const own = () => props.tool.name;
  const label = (key: Key) => t(key, { name: own() });

  async function save(event: Event) {
    event.preventDefault();
    const changes = { newName: name().trim(), help: help(), icon: icon() };
    if (await props.run(() => changeTools(customToolsApi.update(props.scope, own(), changes)))) {
      setEditing(false);
    }
  }

  return (
    <li class="tool-row">
      <div class="tool-row-head">
        <Icon name={iconOr(props.tool.icon, "tools")} />
        <strong>{props.tool.signature}</strong>
      </div>
      <Show when={props.tool.help}>
        <p class="hint">{props.tool.help}</p>
      </Show>
      <div class="export-buttons">
        <button type="button" aria-label={label("tools.use.named")} onClick={() => props.onUse()}>
          {t("tools.use")}
        </button>
        <button
          type="button"
          aria-label={label("tools.edit.named")}
          aria-expanded={ariaBool(editing())}
          onClick={() => setEditing(!editing())}
        >
          {t("tools.edit")}
        </button>
        <button
          type="button"
          aria-label={label("tools.up")}
          disabled={props.first}
          onClick={() =>
            void props.run(() => changeTools(customToolsApi.move(props.scope, own(), -1)))
          }
        >
          ↑
        </button>
        <button
          type="button"
          aria-label={label("tools.down")}
          disabled={props.last}
          onClick={() =>
            void props.run(() => changeTools(customToolsApi.move(props.scope, own(), 1)))
          }
        >
          ↓
        </button>
        <Show when={!shelves().libraryHidden}>
          <button
            type="button"
            aria-label={label(
              props.scope === "document"
                ? "tools.copyToLibrary.named"
                : "tools.copyToDocument.named",
            )}
            onClick={() =>
              void props.run(() => changeTools(customToolsApi.copy(props.scope, own())))
            }
          >
            {t(props.scope === "document" ? "tools.copyToLibrary" : "tools.copyToDocument")}
          </button>
        </Show>
        <button
          type="button"
          aria-label={label("tools.export.named")}
          onClick={() =>
            void props.run(async () => {
              await customToolsApi.exportTools(props.scope, [own()]);
            })
          }
        >
          {t("tools.export")}
        </button>
        <button
          type="button"
          aria-label={label("tools.delete.named")}
          onClick={() =>
            void props.run(() => changeTools(customToolsApi.remove(props.scope, own())))
          }
        >
          {t("tools.delete")}
        </button>
      </div>
      <Show when={editing()}>
        <form class="wide-form" onSubmit={(e) => void save(e)}>
          <label class="field-row">
            <span>{t("tools.name")}</span>
            <input
              type="text"
              required
              maxlength={40}
              value={name()}
              onInput={(e) => setName(e.currentTarget.value)}
            />
          </label>
          <label class="field-row">
            <span>{t("tools.help")}</span>
            <textarea
              rows={2}
              maxlength={500}
              value={help()}
              onInput={(e) => setHelp(e.currentTarget.value)}
            />
          </label>
          <IconChoice value={icon()} onChange={setIcon} />
          <div class="actions">
            <button type="submit" class="primary">
              {t("tools.save")}
            </button>
          </div>
        </form>
      </Show>
    </li>
  );
}

function ManageDialog(props: { onClose: () => void }) {
  const [problem, setProblem] = createSignal<string>();
  const [status, setStatus] = createSignal<string>();
  onSettled(() => void loadTools());

  async function run(action: () => Promise<void>): Promise<boolean> {
    setProblem(undefined);
    setStatus(undefined);
    try {
      await action();
      return true;
    } catch (e) {
      setProblem(reason(e));
      return false;
    }
  }

  const importInto = (scope: Scope) =>
    run(async () => {
      const result = await customToolsApi.importTools(scope);
      if (!result.done) return;
      await changeTools(customToolsApi.list());
      setStatus(
        t("tools.imported", { count: result.added?.length ?? 0, skipped: result.skipped ?? 0 }),
      );
    });

  function Section(own: { scope: Scope }) {
    const list = () => shelves()[own.scope];
    return (
      <section class="tool-shelf" aria-label={t(`tools.scope.${own.scope}`)}>
        <h3>{t(`tools.scope.${own.scope}`)}</h3>
        <Show when={list().length > 0} fallback={<p class="hint">{t("tools.empty")}</p>}>
          <ul>
            <For each={list()}>
              {(item, at) => (
                <ToolRow
                  tool={item}
                  scope={own.scope}
                  first={at() === 0}
                  last={at() === list().length - 1}
                  run={run}
                  onUse={() => {
                    props.onClose();
                    setTool(PREFIX + item.name);
                  }}
                />
              )}
            </For>
          </ul>
        </Show>
        <div class="export-buttons">
          <Show when={!shelves().libraryHidden}>
            <button type="button" onClick={() => void importInto(own.scope)}>
              {t(`tools.import.${own.scope}`)}
            </button>
          </Show>
          <Show when={list().length > 1}>
            <button
              type="button"
              onClick={() =>
                void run(async () => {
                  await customToolsApi.exportTools(
                    own.scope,
                    list().map((x) => x.name),
                  );
                })
              }
            >
              {t(`tools.exportAll.${own.scope}`)}
            </button>
          </Show>
        </div>
      </section>
    );
  }

  return (
    <Dialog title={t("tools.manage.title")} onCancel={props.onClose}>
      <div class="wide-form">
        <Section scope="document" />
        <Show
          when={!shelves().libraryHidden}
          fallback={<p class="hint">{t("tools.examHidden")}</p>}
        >
          <Section scope="library" />
        </Show>
        <Show when={status()}>
          <p class="hint" role="status">
            {status()}
          </p>
        </Show>
        <Show when={problem()}>
          <p class="error" role="alert">
            {problem()}
          </p>
        </Show>
        <div class="actions">
          <button type="button" onClick={() => setDialog("toolCreate")}>
            {t("tools.menu.create")}
          </button>
          <button type="button" class="primary" onClick={() => props.onClose()}>
            {t("common.close")}
          </button>
        </div>
      </div>
    </Dialog>
  );
}

export default function CustomToolDialogs() {
  const close = () => setDialog(undefined);
  return (
    <Switch>
      <Match when={dialog() === "toolCreate"}>
        <CreateDialog onClose={close} />
      </Match>
      <Match when={dialog() === "toolManage"}>
        <ManageDialog onClose={close} />
      </Match>
    </Switch>
  );
}
