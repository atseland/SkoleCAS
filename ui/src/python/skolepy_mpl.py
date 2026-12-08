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
from matplotlib.text import Annotation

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


def _view(ax):
    x0, x1 = ax.get_xlim()
    y0, y1 = ax.get_ylim()
    return [float(x0), float(x1)], [float(y0), float(y1)]


def _ticks(axis, lo, hi, minor):
    """Tallene på en akse slik matplotlib satte dem: [verdi, tekst]. Tekstene finnes først etter en tegning."""
    ticks = axis.get_minor_ticks() if minor else axis.get_major_ticks()
    locs = axis.get_minorticklocs() if minor else axis.get_majorticklocs()
    found = []
    for tick, loc in zip(ticks, locs):
        loc = float(loc)
        if not math.isfinite(loc) or not min(lo, hi) <= loc <= max(lo, hi):
            continue
        label = tick.label1 if tick.label1.get_visible() else tick.label2
        text = label.get_text() if label.get_visible() else ""
        found.append([loc, text])
    return found


def _grid(axis):
    return any(tick.gridline.get_visible() for tick in axis.get_major_ticks())


def _legend(legend, renderer, height):
    box = legend.get_window_extent(renderer)
    return {
        "box": [float(box.x0), float(height - box.y1), float(box.x1), float(height - box.y0)],
        "labels": [t.get_text() for t in legend.get_texts()],
    }


def _scatter_style(collection):
    """Gjennomsiktigheten matplotlib satte, og om alle punktene ser like ut. Med fargekart eller ulike
    farger og størrelser per punkt mister «Lettlest» data ved å bruke én farge; da vises originalen."""
    colors = {tuple(round(float(v), 4) for v in row) for row in collection.get_facecolors()}
    sizes = {round(float(v), 4) for v in collection.get_sizes()}
    alpha = collection.get_alpha()
    if alpha is None:
        alpha = next(iter(colors))[3] if len(colors) == 1 else 1.0
    # Kanten i samme farge som fyllet (edgecolors="face") gjør punktet linjebredden større; «none» gir ingen kant.
    widths = collection.get_linewidths()
    edge = float(widths[0]) if len(widths) and len(collection.get_edgecolors()) else 0.0
    return {"alpha": float(alpha), "edge": edge, "uniform": collection.get_array() is None and len(colors) <= 1 and len(sizes) <= 1}


def _marker(collection):
    """Formen på punktene i et scatter, normalisert (diameter 1) som banen matplotlib bruker."""
    path = collection.get_paths()[0]
    return {
        "vertices": [[round(float(x), 4), round(float(y), 4)] for x, y in path.vertices],
        "codes": [int(c) for c in path.codes] if path.codes is not None else None,
    }


def _axes_layout(ax, renderer, width, height):
    xlim, ylim = _view(ax)
    pos = ax.get_position()
    frame = ax.get_frame_on()
    in_bars = set()
    bars = []
    for container in ax.containers:
        if not isinstance(container, BarContainer):
            continue
        rects = []
        for patch in container:
            in_bars.add(id(patch))
            rects.append([float(patch.get_x()), float(patch.get_y()), float(patch.get_width()), float(patch.get_height())])
        bars.append({"name": _label(container), "rects": rects})
    loose = [p for p in ax.patches if isinstance(p, Rectangle) and id(p) not in in_bars]
    if loose:
        bars.append({"name": None, "rects": [[float(p.get_x()), float(p.get_y()), float(p.get_width()), float(p.get_height())] for p in loose]})
    wedges = []
    for patch in ax.patches:
        if isinstance(patch, Wedge):
            wedges.append({
                "center": [float(patch.center[0]), float(patch.center[1])],
                "r": float(patch.r),
                "width": float(patch.width) if patch.width is not None else None,
                "theta1": float(patch.theta1),
                "theta2": float(patch.theta2),
            })
    lines = []
    for line in ax.get_lines():
        if line.get_transform() != ax.transData:
            continue  # axhline og axvline følger ikke dataene.
        try:
            points = _points(line.get_xdata(), line.get_ydata(), True)
        except (TypeError, ValueError):
            raise ValueError("tekstakse") from None
        if points:
            lines.append({"name": _label(line), "points": points})
    scatters = []
    for c in ax.collections:
        if not isinstance(c, PathCollection) or len(c.get_offsets()) == 0:
            continue
        points = []
        sizes = c.get_sizes()
        for i, (x, y) in enumerate(c.get_offsets()):
            x, y = float(x), float(y)
            if math.isfinite(x) and math.isfinite(y):
                points.append([round(x, 6), round(y, 6), float(sizes[i % len(sizes)]) if len(sizes) else 36.0])
        if points:
            scatters.append({"name": _label(c), "points": points, "marker": _marker(c), **_scatter_style(c)})
    texts = []
    for text in ax.texts:
        if isinstance(text, Annotation) or not text.get_text():
            continue
        x, y = text.get_position()
        texts.append({"x": float(x), "y": float(y), "text": text.get_text(), "ha": text.get_ha(), "va": text.get_va()})
    spines = {name: bool(frame and spine.get_visible()) for name, spine in ax.spines.items()}
    return {
        "box": [pos.x0 * width, (1 - pos.y1) * height, pos.x1 * width, (1 - pos.y0) * height],
        "xlim": xlim,
        "ylim": ylim,
        "xscale": ax.get_xscale(),
        "yscale": ax.get_yscale(),
        "title": ax.get_title() or None,
        "xlabel": ax.get_xlabel() or None,
        "ylabel": ax.get_ylabel() or None,
        "xticks": _ticks(ax.xaxis, *xlim, False),
        "yticks": _ticks(ax.yaxis, *ylim, False),
        "xminor": _ticks(ax.xaxis, *xlim, True),
        "yminor": _ticks(ax.yaxis, *ylim, True),
        "xoffset": ax.xaxis.get_offset_text().get_text(),
        "yoffset": ax.yaxis.get_offset_text().get_text(),
        "xtop": ax.xaxis.get_ticks_position() == "top",
        "yright": ax.yaxis.get_ticks_position() == "right",
        "xgrid": _grid(ax.xaxis),
        "ygrid": _grid(ax.yaxis),
        "spines": spines,
        "lines": lines,
        "scatters": scatters,
        "bars": bars,
        "wedges": wedges,
        "texts": texts,
        "legend": ax.get_legend() and _legend(ax.get_legend(), renderer, height),
    }


def layout(figure):
    """Det grensesnittet trenger for å tegne figuren på nytt som «Lettlest»: aksenes plassering, tall og
    seriene slik matplotlib har dem. «null» for figurer med flere uavhengige akser og for polare akser;
    de vises som originalen. Én akse og to y-akser (twinx) støttes."""
    axes = [ax for ax in figure.get_axes() if ax.get_visible()]
    if not axes or any(ax.name != "rectilinear" for ax in axes):
        return "null"
    first = axes[0]
    twin = len(axes) == 2 and first.get_shared_x_axes().joined(first, axes[1])
    if len(axes) != 1 and not twin:
        return "null"
    figure.canvas.draw()
    renderer = figure.canvas.get_renderer()
    width, height = (float(v) for v in figure.get_size_inches() * figure.dpi)
    return json.dumps({
        "width": width,
        "height": height,
        "twin": twin,
        "dpi": float(figure.dpi),
        "axes": [_axes_layout(ax, renderer, width, height) for ax in axes],
        # Forklaringer som hører til figuren (fig.legend), ikke en akse.
        "legends": [_legend(legend, renderer, height) for legend in figure.legends],
    })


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
        try:
            readable = layout(figure)
        except Exception:
            # Uten oppsettet vises figuren som originalen i Lettlest.
            readable = "null"
        js.skolepyFigure(to_js(buffer.getvalue()), float(width), float(height), description, series, readable, line, file)
    Gcf.destroy_all()
