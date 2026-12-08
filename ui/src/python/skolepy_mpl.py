# matplotlib-backend som sender figurene til grensesnittet som PNG i stedet for å åpne et vindu.
# Hver figur får også en språknøytral beskrivelse (type, titler, akser), som grensesnittet gjør om
# til alt-tekst på elevens språk.
import io
import json
import math
import os
import sys

from matplotlib._pylab_helpers import Gcf
from matplotlib.backend_bases import FigureManagerBase as FigureManager  # noqa: F401
from matplotlib.backends.backend_agg import FigureCanvasAgg as FigureCanvas  # noqa: F401
from matplotlib.collections import PathCollection
from matplotlib.container import BarContainer
from matplotlib.patches import Rectangle, Wedge

import js
from pyodide.ffi import to_js

# Tegnes med dobbel oppløsning og vises i halv størrelse, så plottet er skarpt på skjermer med høy
# pikseltetthet.
SCALE = 2


def _label(artist):
    label = artist.get_label()
    return label if label and not label.startswith("_") else None


def _number(value):
    value = float(value)
    return float(f"{value:.3g}")


def _axes(ax):
    lines = [line for line in ax.get_lines() if len(line.get_xdata()) > 0]
    # axhline/axvline er linjer på tvers av hele aksen; de telles som hjelpelinjer, ikke kurver.
    guides = [line for line in lines if line.get_transform() != ax.transData]
    curves = [line for line in lines if line not in guides]
    scatters = [c for c in ax.collections if isinstance(c, PathCollection)]
    bars = [c for c in ax.containers if isinstance(c, BarContainer)]
    in_bars = {id(patch) for container in bars for patch in container}
    loose = [p for p in ax.patches if isinstance(p, Rectangle) and id(p) not in in_bars]
    wedges = [p for p in ax.patches if isinstance(p, Wedge)]
    x0, x1 = ax.get_xlim()
    y0, y1 = ax.get_ylim()
    return {
        "title": ax.get_title() or None,
        "xlabel": ax.get_xlabel() or None,
        "ylabel": ax.get_ylabel() or None,
        "xlim": [_number(x0), _number(x1)],
        "ylim": [_number(y0), _number(y1)],
        # Akseskalaen («linear», «log» …), eller navnet på koordinatsystemet (f.eks. «polar»).
        "xscale": ax.get_xscale() if ax.name == "rectilinear" else ax.name,
        "yscale": ax.get_yscale() if ax.name == "rectilinear" else ax.name,
        "curves": len(curves),
        "guides": len(guides),
        "points": sum(len(c.get_offsets()) for c in scatters),
        "bars": sum(len(c) for c in bars) + len(loose),
        "wedges": len(wedges),
        "labels": [label for label in map(_label, curves + scatters + bars) if label][:6],
        "legend": ax.get_legend() is not None,
    }


def describe(figure):
    title = figure._suptitle.get_text() if figure._suptitle else None
    axes = [ax for ax in figure.get_axes() if ax.get_visible() and (ax.axison or ax.patches)]
    return json.dumps({"title": title or None, "axes": [_axes(ax) for ax in axes]})


def _points(xs, ys, keep_breaks):
    """Punktene som [x, y]-par. NaN og uendelige hoppes over, eller blir `None` (et brudd i linjen)
    når `keep_breaks`; bruddet står aldri først, sist eller dobbelt."""
    points = []
    for x, y in zip(xs, ys):
        x, y = float(x), float(y)
        if math.isfinite(x) and math.isfinite(y):
            points.append([x, y])
        elif keep_breaks and points and points[-1] is not None:
            points.append(None)
    if points and points[-1] is None:
        points.pop()
    return points


def _series(axes):
    """Linjene (plot) og punktsettene (scatter) i figuren, til «Send til grafikk»."""
    found = []
    for ax in axes:
        items = [("line", line, line.get_xdata(), line.get_ydata()) for line in ax.get_lines()
                 # axhline og axvline følger ikke dataene; de er ikke en serie.
                 if line.get_transform() == ax.transData]
        items += [("points", c, *zip(*c.get_offsets())) for c in ax.collections
                  if isinstance(c, PathCollection) and len(c.get_offsets()) > 0]
        for kind, artist, xs, ys in items:
            try:
                points = _points(xs, ys, kind == "line")
            except (TypeError, ValueError):
                continue  # Tekstakser, datoer og lignende kan ikke til grafikken.
            if points:
                found.append({"name": _label(artist) or "", "kind": kind, "points": points})
    return found


def data(figure):
    """Dataene til «Send til grafikk» som JSON, eller «null» når figuren ikke har noen serier."""
    axes = [ax for ax in figure.get_axes() if ax.get_visible()]
    series = _series(axes)
    if not series:
        return "null"
    x0, x1 = axes[0].get_xlim()
    y0, y1 = axes[0].get_ylim()
    view = {"xmin": min(x0, x1), "xmax": max(x0, x1), "ymin": min(y0, y1), "ymax": max(y0, y1)}
    if not all(math.isfinite(v) for v in view.values()):
        view = None
    return json.dumps({"series": series, "view": view})


def _caller():
    """Linjen i elevens kode som kalte show(), og fila (tom for main.py); (0, "") hvis ukjent."""
    frame = sys._getframe(1)
    while frame is not None:
        name = frame.f_code.co_filename
        if name == "main.py":
            return frame.f_lineno, ""
        if os.path.dirname(name) == "/home/pyodide/skolepy":
            return frame.f_lineno, os.path.basename(name)
        frame = frame.f_back
    return 0, ""


def show(*args, **kwargs):
    line, file = _caller()
    for manager in Gcf.get_all_fig_managers():
        figure = manager.canvas.figure
        buffer = io.BytesIO()
        figure.savefig(buffer, format="png", dpi=figure.dpi * SCALE)
        width, height = figure.get_size_inches() * figure.dpi
        try:
            description = describe(figure)
        except Exception:
            # Beskrivelsen er et tillegg; figuren skal vises selv om den feiler.
            description = "null"
        try:
            series = data(figure)
        except Exception:
            series = "null"
        js.skolepyFigure(to_js(buffer.getvalue()), float(width), float(height), description, series, line, file)
    Gcf.destroy_all()
