# turtle for SkolePy. Pyodide har ikke tkinter, så standardmodulen virker ikke. Denne har samme navn
# og de funksjonene elevene bruker, men tegner ikke selv: den tar opp tegnekommandoene og sender dem i
# porsjoner til grensesnittet, som animerer dem på et lerret i resultatfeltet (turtleCanvas.ts).
#
# Koordinatene er som i vanlig turtle: origo midt på, y oppover, 0 grader mot øst, positive vinkler
# mot klokka. Tastatur og mus (onkey, onclick) er ikke med.
import json
import math
import re
import time

import js

__all__ = [
    "Turtle", "Pen", "RawTurtle", "Screen", "Vec2D", "TurtleGraphicsError", "Terminator",
    "forward", "fd", "backward", "bk", "back", "left", "lt", "right", "rt", "goto", "setpos",
    "setposition", "setx", "sety", "setheading", "seth", "home", "circle", "dot", "stamp", "speed",
    "position", "pos", "xcor", "ycor", "heading", "towards", "distance", "pendown", "pd", "down",
    "penup", "pu", "up", "pensize", "width", "pen", "isdown", "color", "pencolor", "fillcolor",
    "filling", "begin_fill", "end_fill", "reset", "clear", "write", "showturtle", "st",
    "hideturtle", "ht", "isvisible", "shape", "degrees", "radians", "bgcolor", "setup", "title",
    "tracer", "update", "delay", "colormode", "done", "mainloop", "exitonclick", "bye",
    "screensize", "window_width", "window_height", "clearscreen", "resetscreen", "getscreen",
    "listen", "onkey", "onkeypress", "onclick", "onscreenclick", "ontimer", "textinput",
    "numinput",
]

WIDTH, HEIGHT = 640, 480
# Ved så mange kommandoer, eller så lang tid, sendes en porsjon til grensesnittet.
BATCH_OPS = 400
BATCH_SECONDS = 0.05
# Grensesnittet tegner høyst så mange; et program som tegner i det uendelige, stoppes ikke av dette.
MAX_OPS = 200_000

SPEEDS = {"fastest": 0, "fast": 10, "normal": 6, "slow": 3, "slowest": 1}

CSS_COLORS = set(
    """aliceblue antiquewhite aqua aquamarine azure beige bisque black blanchedalmond blue blueviolet
    brown burlywood cadetblue chartreuse chocolate coral cornflowerblue cornsilk crimson cyan
    darkblue darkcyan darkgoldenrod darkgray darkgreen darkgrey darkkhaki darkmagenta
    darkolivegreen darkorange darkorchid darkred darksalmon darkseagreen darkslateblue
    darkslategray darkslategrey darkturquoise darkviolet deeppink deepskyblue dimgray dimgrey
    dodgerblue firebrick floralwhite forestgreen fuchsia gainsboro ghostwhite gold goldenrod gray
    green greenyellow grey honeydew hotpink indianred indigo ivory khaki lavender lavenderblush
    lawngreen lemonchiffon lightblue lightcoral lightcyan lightgoldenrodyellow lightgray
    lightgreen lightgrey lightpink lightsalmon lightseagreen lightskyblue lightslategray
    lightslategrey lightsteelblue lightyellow lime limegreen linen magenta maroon
    mediumaquamarine mediumblue mediumorchid mediumpurple mediumseagreen mediumslateblue
    mediumspringgreen mediumturquoise mediumvioletred midnightblue mintcream mistyrose moccasin
    navajowhite navy oldlace olive olivedrab orange orangered orchid palegoldenrod palegreen
    paleturquoise palevioletred papayawhip peachpuff peru pink plum powderblue purple
    rebeccapurple red rosybrown royalblue saddlebrown salmon sandybrown seagreen seashell sienna
    silver skyblue slateblue slategray slategrey snow springgreen steelblue tan teal thistle
    tomato turquoise violet wheat white whitesmoke yellow yellowgreen""".split()
)
HEX = re.compile(r"^#([0-9a-fA-F]{3}|[0-9a-fA-F]{6})$")

# Formene fra standardmodulen, med spissen mot +y (de roteres etter retningen).
SHAPES = {
    "classic": [(0, 0), (-5, -9), (0, -7), (5, -9)],
    "arrow": [(-10, 0), (10, 0), (0, 10)],
    "turtle": [(0, 16), (-2, 14), (-1, 10), (-4, 7), (-7, 9), (-9, 8), (-6, 5), (-7, 1), (-5, -3),
               (-8, -6), (-6, -8), (-4, -5), (0, -7), (4, -5), (6, -8), (8, -6), (5, -3), (7, 1),
               (6, 5), (9, 8), (7, 9), (4, 7), (1, 10), (2, 14)],
    "circle": [(10 * math.cos(a * math.pi / 10), 10 * math.sin(a * math.pi / 10)) for a in range(20)],
    "square": [(10, -10), (10, 10), (-10, 10), (-10, -10)],
    "triangle": [(10, -5.77), (0, 11.55), (-10, -5.77)],
}


class TurtleGraphicsError(Exception):
    pass


class Terminator(Exception):
    pass


class Vec2D(tuple):
    """Et punkt (x, y), som i standardmodulen: kan legges sammen, trekkes fra og skrives ut."""

    def __new__(cls, x, y):
        return tuple.__new__(cls, (x, y))

    def __add__(self, other):
        return Vec2D(self[0] + other[0], self[1] + other[1])

    def __sub__(self, other):
        return Vec2D(self[0] - other[0], self[1] - other[1])

    def __mul__(self, other):
        if isinstance(other, Vec2D):
            return self[0] * other[0] + self[1] * other[1]
        return Vec2D(self[0] * other, self[1] * other)

    __rmul__ = __mul__

    def __neg__(self):
        return Vec2D(-self[0], -self[1])

    def __abs__(self):
        return math.hypot(self[0], self[1])

    def __repr__(self):
        return f"({self[0]:.2f},{self[1]:.2f})"


def _round(value):
    return round(float(value), 2)


class _Recorder:
    """Samler tegnekommandoene og sender dem til grensesnittet i porsjoner."""

    def __init__(self):
        self.ops = []
        self.sent = 0
        self.last = time.monotonic()
        self.started = False

    def add(self, op):
        if self.sent + len(self.ops) >= MAX_OPS:
            return
        self.ops.append(op)
        # Den første kommandoen sendes med en gang, så lerretet havner der i utskriften turtle
        # ble tatt i bruk, og ikke etter det programmet skriver ut senere.
        first = not self.started
        self.started = True
        if first or len(self.ops) >= BATCH_OPS or time.monotonic() - self.last > BATCH_SECONDS:
            self.flush()

    def flush(self):
        self.last = time.monotonic()
        if not self.ops:
            return
        batch, self.ops = self.ops, []
        self.sent += len(batch)
        js.skolepyTurtle(json.dumps(batch, separators=(",", ":")))


class _Screen:
    def __init__(self, recorder):
        self._rec = recorder
        self._turtles = []
        self._mode = 1.0
        self._tracer = 1
        self._bg = "white"
        self._width, self._height = WIDTH, HEIGHT
        self._announced = False

    def _announce(self):
        # Lerretet legges i resultatfeltet første gang noe tegnes, med riktig størrelse og bakgrunn.
        if not self._announced:
            self._announced = True
            self._rec.add(["screen", self._width, self._height, self._bg])

    def _color(self, *args):
        if len(args) == 1:
            args = args[0]
            if isinstance(args, str):
                name = args.strip()
                if HEX.match(name):
                    return name
                key = name.lower().replace(" ", "")
                if key in CSS_COLORS:
                    return key
                raise TurtleGraphicsError(f"bad color string: {name}")
        if isinstance(args, (tuple, list)) and len(args) == 3:
            try:
                r, g, b = (float(v) for v in args)
            except (TypeError, ValueError):
                raise TurtleGraphicsError(f"bad color arguments: {args!r}") from None
            if self._mode == 1.0:
                if not all(0 <= v <= 1 for v in (r, g, b)):
                    raise TurtleGraphicsError(f"bad color sequence: {tuple(args)!r}")
                r, g, b = (round(v * 255) for v in (r, g, b))
            elif not all(0 <= v <= 255 for v in (r, g, b)):
                raise TurtleGraphicsError(f"bad color sequence: {tuple(args)!r}")
            return f"#{int(r):02x}{int(g):02x}{int(b):02x}"
        raise TurtleGraphicsError(f"bad color arguments: {args!r}")

    def bgcolor(self, *args):
        if not args:
            return self._bg
        self._bg = self._color(*args)
        if self._announced:
            self._rec.add(["bg", self._bg])
        else:
            self._announce()

    def setup(self, width=WIDTH, height=HEIGHT, startx=None, starty=None):
        if isinstance(width, float) and width <= 1:
            width = WIDTH
        if isinstance(height, float) and height <= 1:
            height = HEIGHT
        self._width = max(100, min(int(width), 2000))
        self._height = max(100, min(int(height), 2000))
        if self._announced:
            self._rec.add(["size", self._width, self._height])

    def screensize(self, canvwidth=None, canvheight=None, bg=None):
        if canvwidth is None and canvheight is None and bg is None:
            return self._width, self._height
        self.setup(canvwidth or self._width, canvheight or self._height)
        if bg is not None:
            self.bgcolor(bg)

    def window_width(self):
        return self._width

    def window_height(self):
        return self._height

    def title(self, text):
        pass

    def colormode(self, mode=None):
        if mode is None:
            return 255 if self._mode == 255 else 1.0
        if mode not in (1, 1.0, 255):
            raise TurtleGraphicsError("colormode must be 1.0 or 255")
        self._mode = 255 if mode == 255 else 1.0

    def tracer(self, n=None, delay=None):
        if n is None:
            return self._tracer
        self._tracer = int(n)
        # Med tracer(0) tegnes alt uten animasjon; update() viser det.
        if self._tracer:
            self.update()

    def update(self):
        for t in self._turtles:
            t._pose()

    def delay(self, delay=None):
        return 0 if delay is None else None

    def turtles(self):
        return list(self._turtles)

    def clear(self):
        self._rec.add(["reset"])
        self._bg = "white"
        self._rec.add(["bg", self._bg])
        for t in self._turtles:
            t._hidden_forever = True
            t._send_visible(False)
        self._turtles = []

    clearscreen = clear

    def reset(self):
        for t in self._turtles:
            t.reset()

    resetscreen = reset

    def mainloop(self):
        pass

    done = mainloop
    exitonclick = mainloop
    bye = mainloop

    def _unsupported(self, *args, **kwargs):
        raise TurtleGraphicsError("SkolePy: turtle støtter ikke tastatur, mus og tidtaker")

    listen = onkey = onkeypress = onkeyrelease = onclick = onscreenclick = ontimer = _unsupported

    def textinput(self, title, prompt):
        return input(f"{prompt} ")

    def numinput(self, title, prompt, default=None, minval=None, maxval=None):
        while True:
            text = input(f"{prompt} ")
            if text.strip() == "" and default is not None:
                return default
            try:
                value = float(text.replace(",", "."))
            except ValueError:
                continue
            if (minval is None or value >= minval) and (maxval is None or value <= maxval):
                return value


class Turtle:
    _next_id = 0

    def __init__(self, shape="classic", visible=True):
        screen = Screen()
        self._screen = screen
        self._rec = screen._rec
        self._id = Turtle._next_id
        Turtle._next_id += 1
        screen._turtles.append(self)
        self._hidden_forever = False
        self._fullcircle = 360.0
        self._init_state()
        self._shape = shape if shape in SHAPES else "classic"
        self._visible = visible
        screen._announce()
        self._rec.add(["new", self._id, self._shape, 1 if visible else 0])

    def _init_state(self):
        self._x = 0.0
        self._y = 0.0
        self._heading = 0.0  # Alltid i grader internt.
        self._down = True
        self._pencolor = "black"
        self._fillcolor = "black"
        self._width = 1.0
        self._speed = 3
        self._fill = None

    # --- sending ---

    def _anim_speed(self):
        return 0 if self._screen._tracer == 0 else self._speed

    def _pose(self):
        self._rec.add(["pose", self._id, _round(self._x), _round(self._y), _round(self._heading)])

    def _send_visible(self, visible):
        self._rec.add(["show", self._id, 1 if visible else 0])

    def _move(self, x, y):
        x, y = float(x), float(y)
        if not (math.isfinite(x) and math.isfinite(y)):
            raise TurtleGraphicsError("the turtle cannot move to infinity")
        self._rec.add([
            "move", self._id, _round(self._x), _round(self._y), _round(x), _round(y),
            1 if self._down else 0, self._pencolor, _round(self._width), self._anim_speed(),
        ])
        self._x, self._y = x, y
        if self._fill is not None:
            self._fill.append((_round(x), _round(y)))

    def _turn(self, degrees):
        start = self._heading
        self._heading = (self._heading + degrees) % 360.0
        self._rec.add(["turn", self._id, _round(start), _round(start + degrees), self._anim_speed()])

    def _angle(self, value):
        return float(value) * 360.0 / self._fullcircle

    # --- bevegelse ---

    def forward(self, distance):
        a = math.radians(self._heading)
        self._move(self._x + distance * math.cos(a), self._y + distance * math.sin(a))

    fd = forward

    def backward(self, distance):
        self.forward(-distance)

    bk = back = backward

    def left(self, angle):
        self._turn(self._angle(angle))

    lt = left

    def right(self, angle):
        self._turn(-self._angle(angle))

    rt = right

    def goto(self, x, y=None):
        if y is None:
            x, y = x
        self._move(x, y)

    setpos = setposition = goto

    def setx(self, x):
        self._move(x, self._y)

    def sety(self, y):
        self._move(self._x, y)

    def setheading(self, to_angle):
        target = self._angle(to_angle) % 360.0
        delta = (target - self._heading + 180.0) % 360.0 - 180.0
        self._turn(delta)

    seth = setheading

    def home(self):
        self.goto(0, 0)
        self.setheading(0)

    def circle(self, radius, extent=None, steps=None):
        extent = self._fullcircle if extent is None else extent
        extent = self._angle(extent)
        if steps is None:
            frac = abs(extent) / 360.0
            steps = 1 + int(min(11 + abs(radius) / 6.0, 59.0) * frac)
        w = extent / steps
        w2 = 0.5 * w
        length = 2.0 * radius * math.sin(math.radians(w2))
        if radius < 0:
            length, w, w2 = -length, -w, -w2
        self._turn(w2)
        for _ in range(steps):
            self.forward(length)
            self._turn(w)
        self._turn(-w2)

    def dot(self, size=None, *color):
        if size is not None and not isinstance(size, (int, float)):
            color = (size,) + color
            size = None
        if size is None:
            size = max(self._width + 4, self._width * 2)
        col = self._screen._color(*color) if color else self._pencolor
        self._rec.add(["dot", self._id, _round(self._x), _round(self._y), _round(size), col])

    def stamp(self):
        self._rec.add(["stamp", self._id, _round(self._x), _round(self._y), _round(self._heading),
                       self._shape, self._fillcolor, self._pencolor])
        return 0

    def speed(self, speed=None):
        if speed is None:
            return self._speed
        if isinstance(speed, str):
            speed = SPEEDS.get(speed, 6)
        speed = int(round(speed))
        self._speed = speed if 1 <= speed <= 10 else 0

    # --- tilstand ---

    def position(self):
        return Vec2D(self._x, self._y)

    pos = position

    def xcor(self):
        return self._x

    def ycor(self):
        return self._y

    def heading(self):
        return self._heading * self._fullcircle / 360.0

    def towards(self, x, y=None):
        if y is None:
            x, y = x
        angle = math.degrees(math.atan2(y - self._y, x - self._x)) % 360.0
        return angle * self._fullcircle / 360.0

    def distance(self, x, y=None):
        if y is None:
            x, y = x
        return math.hypot(x - self._x, y - self._y)

    def degrees(self, fullcircle=360.0):
        self._fullcircle = float(fullcircle)

    def radians(self):
        self._fullcircle = 2 * math.pi

    # --- penn og farge ---

    def pendown(self):
        self._down = True

    pd = down = pendown

    def penup(self):
        self._down = False

    pu = up = penup

    def isdown(self):
        return self._down

    def pensize(self, width=None):
        if width is None:
            return self._width
        self._width = max(0.0, float(width))

    width = pensize

    def pen(self, pen=None, **kwargs):
        if pen is None and not kwargs:
            return {"shown": self._visible, "pendown": self._down, "pencolor": self._pencolor,
                    "fillcolor": self._fillcolor, "pensize": self._width, "speed": self._speed}
        settings = dict(pen or {}, **kwargs)
        if "pendown" in settings:
            self._down = bool(settings["pendown"])
        if "pencolor" in settings:
            self.pencolor(settings["pencolor"])
        if "fillcolor" in settings:
            self.fillcolor(settings["fillcolor"])
        if "pensize" in settings:
            self.pensize(settings["pensize"])
        if "speed" in settings:
            self.speed(settings["speed"])
        if "shown" in settings:
            (self.showturtle if settings["shown"] else self.hideturtle)()

    def pencolor(self, *args):
        if not args:
            return self._pencolor
        self._pencolor = self._screen._color(*args)
        self._rec.add(["colors", self._id, self._pencolor, self._fillcolor])

    def fillcolor(self, *args):
        if not args:
            return self._fillcolor
        self._fillcolor = self._screen._color(*args)
        self._rec.add(["colors", self._id, self._pencolor, self._fillcolor])

    def color(self, *args):
        if not args:
            return self._pencolor, self._fillcolor
        if len(args) == 1:
            self._pencolor = self._fillcolor = self._screen._color(args[0])
        elif len(args) == 2:
            self._pencolor = self._screen._color(args[0])
            self._fillcolor = self._screen._color(args[1])
        elif len(args) == 3:
            self._pencolor = self._fillcolor = self._screen._color(args)
        else:
            raise TurtleGraphicsError(f"bad color arguments: {args!r}")
        self._rec.add(["colors", self._id, self._pencolor, self._fillcolor])

    def filling(self):
        return self._fill is not None

    def begin_fill(self):
        self._fill = [(_round(self._x), _round(self._y))]
        # Fyllet skal ligge under strekene som tegnes fra nå av, men over det som er tegnet før.
        self._rec.add(["beginfill", self._id])

    def end_fill(self):
        if self._fill is not None and len(self._fill) > 2:
            points = [v for p in self._fill for v in p]
            self._rec.add(["fill", self._id, points, self._fillcolor])
        self._fill = None

    def write(self, arg, move=False, align="left", font=("Arial", 8, "normal")):
        family, size, style = (list(font) + ["Arial", 8, "normal"][len(font):])[:3]
        css = f"{'bold ' if 'bold' in str(style) else ''}{'italic ' if 'italic' in str(style) else ''}"
        css += f"{int(size) * 4 // 3}px {family}, sans-serif"
        self._rec.add(["write", self._id, _round(self._x), _round(self._y), str(arg), str(align), css,
                       self._pencolor])
        if move:
            self._x += len(str(arg)) * int(size) * 0.6
            self._pose()

    # --- synlighet ---

    def showturtle(self):
        self._visible = True
        self._send_visible(True)

    st = showturtle

    def hideturtle(self):
        self._visible = False
        self._send_visible(False)

    ht = hideturtle

    def isvisible(self):
        return self._visible

    def shape(self, name=None):
        if name is None:
            return self._shape
        if name not in SHAPES:
            raise TurtleGraphicsError(f"There is no shape named {name}")
        self._shape = name
        self._rec.add(["shape", self._id, name])

    # --- nullstilling ---

    def clear(self):
        self._rec.add(["clear", self._id])

    def reset(self):
        self._rec.add(["clear", self._id])
        self._init_state()
        self._rec.add(["colors", self._id, self._pencolor, self._fillcolor])
        self._pose()

    def getscreen(self):
        return self._screen

    def screen(self):
        return self._screen

    # Skjermfunksjoner som også finnes på skilpadda i standardmodulen.
    def undo(self):
        raise TurtleGraphicsError("SkolePy: undo() er ikke med")


Pen = RawTurtle = Turtle

_screen = None
_turtle = None


def Screen():
    global _screen
    if _screen is None:
        _screen = _Screen(_Recorder())
    return _screen


def _default():
    global _turtle
    if _turtle is None or _turtle._hidden_forever:
        _turtle = Turtle()
    return _turtle


def _reset():
    """Kalles før hver kjøring: ny skjerm og ny skilpadde."""
    global _screen, _turtle
    _screen = None
    _turtle = None
    Turtle._next_id = 0


def _flush():
    """Kalles når koden er ferdig, før input() og ved feil: send det som er tegnet."""
    if _screen is not None:
        _screen._rec.flush()


def _make_turtle_function(name):
    def function(*args, **kwargs):
        return getattr(_default(), name)(*args, **kwargs)

    function.__name__ = name
    return function


def _make_screen_function(name):
    def function(*args, **kwargs):
        return getattr(Screen(), name)(*args, **kwargs)

    function.__name__ = name
    return function


_SCREEN_FUNCTIONS = {
    "bgcolor", "setup", "title", "tracer", "update", "delay", "colormode", "done", "mainloop",
    "exitonclick", "bye", "screensize", "window_width", "window_height", "clearscreen",
    "resetscreen", "listen", "onkey", "onkeypress", "onclick", "onscreenclick", "ontimer",
    "textinput", "numinput",
}
for _name in __all__:
    if _name in {"Turtle", "Pen", "RawTurtle", "Screen", "Vec2D", "TurtleGraphicsError", "Terminator"}:
        continue
    if _name in _SCREEN_FUNCTIONS:
        globals()[_name] = _make_screen_function(_name)
    elif _name == "getscreen":
        globals()[_name] = Screen
    else:
        globals()[_name] = _make_turtle_function(_name)
del _name
