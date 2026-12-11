// Skriver src/components/pythonMembers.json: de offentlige navnene i modulene elevene bruker, så
// editoren kan foreslå `np.linspace` etter `np.lin`. Fila sjekkes inn og lages på nytt bare når
// Pyodide eller pakkene oppgraderes (`pnpm members`).
//
// Pyodide kjøres i Node fra public/pyodide/ (lages av `pnpm pyodide`), så ingenting hentes fra nett.
// Navnene sorteres og deles i function, class, module og constant. Utelatt: navn med _ foran,
// moduler som bare er importert inn (typing, numpy i pyplot …), gamle mellomledd uten docstring, navn som er merket som foreldet,
// og navn som peker inn i en annen pakke enn modulen selv (pyplot sin `Figure` er med, `cycler` ikke).
import { existsSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { loadPyodide } from "pyodide";

/** Modulene editoren kjenner. Undermoduler (numpy.random) får egne lister. */
export const MODULES = [
  "math",
  "random",
  "statistics",
  "numpy",
  "numpy.linalg",
  "numpy.random",
  "matplotlib.pyplot",
  "scipy.integrate",
  "scipy.optimize",
  "scipy.stats",
];

/** Offentlige navn som likevel ikke hører hjemme i en elevs navneforslag. */
const SKIP = {
  numpy: ["core", "ctypeslib", "f2py", "testing", "typing"],
  "numpy.random": ["random_integers", "ranf"],
  "matplotlib.pyplot": ["TYPE_CHECKING", "annotations"],
};

const ui = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const indexURL = join(ui, "public", "pyodide") + "/";
const out = join(ui, "src", "components", "pythonMembers.json");

if (!existsSync(join(indexURL, "pyodide-lock.json"))) {
  console.error("Fant ikke public/pyodide/. Kjør `pnpm pyodide` først.");
  process.exit(1);
}

const pyodide = await loadPyodide({ indexURL, stdout: () => {}, stderr: () => {} });
await pyodide.loadPackage(["numpy", "matplotlib", "scipy"], { messageCallback: () => {} });

const result = pyodide.runPython(`
import importlib, inspect, json, warnings

def kind(value):
    if inspect.ismodule(value):
        return "module"
    if inspect.isclass(value):
        return "class"
    if callable(value):
        return "function"
    return "constant"

def deprecated(value):
    if getattr(value, "__deprecated__", None):
        return True
    doc = getattr(value, "__doc__", None) if callable(value) or inspect.ismodule(value) else None
    if not isinstance(doc, str):
        return False
    head = doc.lstrip()[:400].lower()
    return head.startswith("deprecated") or ".. deprecated::" in head or "is deprecated" in head

def members(name, skip):
    module = importlib.import_module(name)
    package = name.split(".")[0]
    public = getattr(module, "__all__", None)
    names = public if public is not None else dir(module)
    found = {"function": [], "class": [], "module": [], "constant": []}
    for member in sorted(set(names)):
        if member.startswith("_") or member in skip:
            continue
        with warnings.catch_warnings():
            warnings.simplefilter("ignore")
            try:
                value = getattr(module, member)
            except Exception:
                continue
        k = kind(value)
        if k == "module":
            # Bare undermoduler av pakken selv, ikke det modulen har importert (np i pyplot).
            # Moduler uten docstring er gamle mellomledd (scipy.optimize.minpack).
            if not value.__name__.startswith(name + ".") or not (value.__doc__ or "").strip():
                continue
        elif public is None and k in ("function", "class"):
            origin = getattr(value, "__module__", None) or ""
            if origin and origin.split(".")[0] not in (package, "builtins"):
                continue
        if deprecated(value):
            continue
        found[k].append(member)
    return {k: v for k, v in found.items() if v}

skip = json.loads(${JSON.stringify(JSON.stringify(SKIP))})
json.dumps({name: members(name, skip.get(name, [])) for name in json.loads(${JSON.stringify(JSON.stringify(MODULES))})})
`);

const data = JSON.parse(result);
// Én linje per modul og type: lett å lese i en diff, og liten.
const lines = Object.entries(data).map(
  ([module, kinds]) =>
    `  ${JSON.stringify(module)}: {\n` +
    Object.entries(kinds)
      .map(([k, names]) => `    ${JSON.stringify(k)}: ${JSON.stringify(names)}`)
      .join(",\n") +
    "\n  }",
);
const text = `{\n${lines.join(",\n")}\n}\n`;
writeFileSync(out, text);

const counts = Object.entries(data).map(
  ([module, kinds]) =>
    `${module} ${Object.values(kinds).reduce((n, names) => n + names.length, 0)}`,
);
console.log(`pythonMembers.json: ${(text.length / 1024).toFixed(1)} kB (${counts.join(", ")})`);
