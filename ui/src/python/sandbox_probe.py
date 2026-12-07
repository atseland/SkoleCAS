# Prøver å bryte ut av Python-sandkassen fra elevkode, slik en elev (eller et ondsinnet program)
# kunne gjort det via `js`-modulen. Brukes av selvtesten og e2e/python-sandbox.test.mjs; selve
# koden i appen er ui/src/python/sandbox.ts.
#
# Kjøres i to runder: `start(TARGET)` setter i gang de asynkrone forsøkene, og `report()` (etter
# noen sekunder) gir én linje per forsøk: «PASS navn» når sperra holdt, ellers «FAIL navn: ...».
# TARGET er en URL på et annet opphav enn appen.
import asyncio

import js
import pyodide_js
from pyodide.http import pyfetch

_results = []

# Navn som ikke skal finnes i workeren.
GONE = [
    "WebSocket", "EventSource", "WebTransport", "importScripts", "Worker", "SharedWorker",
    "indexedDB", "IDBFactory", "caches", "CacheStorage", "BroadcastChannel",
]


def _pass(name):
    _results.append("PASS " + name)


def _fail(name, why):
    _results.append("FAIL " + name + ": " + why)


async def _blocked(name, attempt):
    try:
        await attempt()
    except BaseException as error:  # noqa: BLE001 - alt som stopper forsøket, er bra
        _pass(name)
        return error
    _fail(name, "gikk gjennom")


def start(target):
    for name in GONE:
        if getattr(js, name, None) is None:
            _pass("finnes ikke: " + name)
        else:
            _fail("finnes ikke: " + name, "finnes")
    for name in ("storage", "serviceWorker", "locks"):
        if getattr(js.navigator, name, None) is None:
            _pass("navigator." + name + " finnes ikke")
        else:
            _fail("navigator." + name + " finnes ikke", "finnes")

    async def fetch():
        await js.fetch(target)

    async def py_fetch():
        await pyfetch(target)

    async def xhr():
        request = js.XMLHttpRequest.new()
        request.open("GET", target, False)
        request.send()

    async def eval_import():
        await js.eval("import(" + repr(target + "x.js") + ")")

    async def load_package():
        # loadPackage melder feil gjennom tilbakekall i stedet for å kaste.
        await pyodide_js.loadPackage(target + "x-1.0-py3-none-any.whl")
        if "x" in pyodide_js.loadedPackages.to_py():
            return
        raise RuntimeError("ikke lastet")

    async def all_attempts():
        await asyncio.gather(
            _blocked("fetch til et annet opphav", fetch),
            _blocked("pyodide.http.pyfetch til et annet opphav", py_fetch),
            _blocked("XMLHttpRequest til et annet opphav", xhr),
            _blocked("eval/import() er sperret", eval_import),
            _blocked("loadPackage fra et annet opphav", load_package),
        )
        _results.append("DONE")

    asyncio.ensure_future(all_attempts())


def report():
    return "\n".join(_results)
