# Kjøremiljøet for elevens kode i Pyodide. Lastes én gang når workeren starter.
#
# Hver kjøring får et nytt navnerom. Tracebacks viser bare linjer fra elevens kode, og plott fra
# matplotlib sendes til grensesnittet når eleven kaller show(), eller når koden er ferdig.
import builtins
import json
import os
import sys
import traceback
import warnings

import js
from pyodide.ffi import JsException

FILENAME = "main.py"
# Arbeidsmappen: elevens andre filer (moduler og data) skrives hit før hver kjøring, og
# programmet leser og skriver filer her (open("data.csv")).
WORKDIR = "/home/pyodide/skolepy"

# Egen matplotlib-backend (se _skolepy_mpl.py). Må settes før matplotlib importeres.
os.environ["MPLBACKEND"] = "module://_skolepy_mpl"
# matplotlib 3.10 advarer om sin egen tekstutskrift (draw_text_image) hver gang en figur med tekst
# lagres med savefig(). Det er ikke noe eleven har gjort, så advarselen skjules.
warnings.filterwarnings("ignore", message=r"The [xy] parameter as float was deprecated", category=DeprecationWarning)

_stdout = sys.stdout
_stderr = sys.stderr


def _turtle():
    """Vår turtle-modul, hvis eleven har importert den."""
    module = sys.modules.get("turtle")
    return module if hasattr(module, "_flush") else None


def _input(prompt=""):
    # Det som er tegnet, skal vises før programmet spør.
    if _turtle():
        _turtle()._flush()
    if prompt != "":
        sys.stdout.write(str(prompt))
        sys.stdout.flush()
    try:
        line = js.skolepyReadLine()
    except JsException as exc:
        raise RuntimeError(str(exc.message)) from None
    if line is None:
        # Eleven trykket Stopp mens programmet ventet på svar.
        raise KeyboardInterrupt
    return str(line)


builtins.input = _input
# Elevens moduler endres hele tiden; mellomlagret bytekode kunne gitt gammel kode.
sys.dont_write_bytecode = True


def _reset_matplotlib():
    if "matplotlib" in sys.modules:
        import matplotlib
        import matplotlib.pyplot as plt

        plt.close("all")
        matplotlib.rcdefaults()


def _flush_figures(safe=False):
    """Send det som er tegnet. Med `safe` svelges feil, fordi en feil allerede er på vei ut."""
    if _turtle():
        _turtle()._flush()
    if "matplotlib.pyplot" in sys.modules:
        import matplotlib.pyplot as plt

        try:
            plt.show()
        except Exception:
            # Noen feil kommer først når figuren tegnes (for eksempel ugyldig $…$ i en tittel).
            plt.close("all")
            if not safe:
                raise


def _own(filename):
    """Hører linjen til elevens kode: hovedprogrammet eller en av elevens egne moduler?"""
    return filename == FILENAME or os.path.dirname(filename) == WORKDIR


def _file_of(filename):
    """Navnet på elevens fil, eller None for hovedprogrammet."""
    return None if not filename or filename == FILENAME else os.path.basename(filename)


def _error(exc, syntax=False):
    te = traceback.TracebackException.from_exception(exc)
    frames = [f for f in te.stack if _own(f.filename)]
    te.stack = traceback.StackSummary.from_list(frames)
    line = frames[-1].lineno if frames else None
    file = _file_of(frames[-1].filename) if frames else None
    if syntax and getattr(exc, "lineno", None):
        line = exc.lineno
        file = _file_of(getattr(exc, "filename", None))
    text = "".join(te.format())
    if not frames and not syntax:
        # Feilen oppsto ikke i elevens kode (for eksempel inne i numpy): vis bare selve feilen.
        text = "".join(te.format_exception_only())
    # Siste linje er selve meldingen, for eksempel «NameError: name 'x' is not defined».
    message = "".join(te.format_exception_only()).strip().splitlines()[-1]
    detail = exc.msg if isinstance(exc, SyntaxError) and exc.msg else str(exc)
    name = getattr(exc, "name", None)
    return {
        "kind": type(exc).__name__,
        "message": message,
        "detail": detail,
        "name": name if isinstance(name, str) else None,
        "line": line,
        "file": file,
        "frames": len(frames),
        "traceback": text,
    }


def _last_line(exc):
    """Linjen i elevens kode som kjørte da unntaket kom."""
    frames = [f for f in traceback.extract_tb(exc.__traceback__) if _own(f.filename)]
    return frames[-1].lineno if frames else None


def _forget_modules(names):
    """Elevens egne moduler lastes på nytt ved hver kjøring, så endringer i dem gjelder."""
    if WORKDIR not in sys.path:
        sys.path.insert(0, WORKDIR)
    for name in names:
        sys.modules.pop(name, None)
    import importlib

    importlib.invalidate_caches()


def run(code, modules=()):
    """Kjør elevens kode i et nytt navnerom. Gir JSON: {interrupted, stoppedAt, error}."""
    _forget_modules(list(modules))
    try:
        return _run(code)
    except KeyboardInterrupt:
        # Et nytt avbrudd mens det forrige ble behandlet (Stopp skriver signalet på nytt).
        sys.stdout = _stdout
        sys.stderr = _stderr
        return json.dumps({"interrupted": True, "stoppedAt": None, "error": None})


def _run(code):
    _reset_matplotlib()
    if _turtle():
        _turtle()._reset()
    namespace = {"__name__": "__main__", "__builtins__": builtins}
    result = {"interrupted": False, "stoppedAt": None, "error": None}
    try:
        compiled = compile(code, FILENAME, "exec")
    except SyntaxError as exc:
        result["error"] = _error(exc, syntax=True)
        return json.dumps(result)
    try:
        exec(compiled, namespace)
        _flush_figures()
    except KeyboardInterrupt as exc:
        if _turtle():
            _turtle()._flush()
        result["interrupted"] = True
        result["stoppedAt"] = _last_line(exc)
    except SystemExit:
        _flush_figures(safe=True)
    except BaseException as exc:
        _flush_figures(safe=True)
        result["error"] = _error(exc)
    finally:
        sys.stdout = _stdout
        sys.stderr = _stderr
        sys.stdout.flush()
    return json.dumps(result)
