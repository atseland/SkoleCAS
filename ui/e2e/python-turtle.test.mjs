// turtle: SkolePys egen modul (skolepy_turtle.py) og lerretet i resultatfeltet (turtleScene.ts).
import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { start } from "./python-harness.mjs";

let app;
before(async () => (app = await start()));
after(() => app?.stop());

const canvas = () => app.page.locator(".python-turtle canvas");
const phase = () => app.page.locator(".python-panel").getAttribute("data-phase");

async function runCode(code) {
  await app.setCode(code);
  await app.run();
  await app.finished();
}

/** Fargen (r, g, b) i et punkt på lerretet, i turtle-koordinater. */
function pixel(x, y) {
  return canvas().evaluate(
    (el, [x, y]) => {
      const scale = el.width / parseFloat(el.style.maxWidth);
      const px = Math.round((el.width / scale / 2 + x) * scale);
      const py = Math.round((el.height / scale / 2 - y) * scale);
      return [...el.getContext("2d").getImageData(px, py, 1, 1).data];
    },
    [x, y],
  );
}

test("turtle tegner på et lerret i resultatfeltet, med alt-tekst når tegningen er ferdig", async () => {
  await runCode(
    "import turtle\nt = turtle.Turtle()\nt.speed(0)\nt.pensize(5)\nfor _ in range(4):\n    t.forward(100)\n    t.left(90)\nprint('ferdig')",
  );
  await canvas().and(app.page.locator('[aria-label^="Figur 1: Skilpaddetegning"]')).waitFor();
  assert.equal(
    await canvas().getAttribute("aria-label"),
    "Figur 1: Skilpaddetegning med 4 streker.",
  );
  assert.deepEqual(await pixel(50, 0), [0, 0, 0, 255], "streken langs x-aksen er svart");
  assert.deepEqual(await pixel(50, 50), [255, 255, 255, 255], "midt i kvadratet er det hvitt");
  assert.equal(await app.page.getByRole("button", { name: "Vis ferdig" }).count(), 0);
  // Utskriften kommer etter tegningen, i den rekkefølgen den kom.
  const order = await app
    .output()
    .evaluate((el) =>
      [...el.querySelectorAll(".python-el, .python-turtle, .python-end")].map(
        (e) => e.className.match(/python-(turtle|stdout|end)/)?.[1],
      ),
    );
  assert.deepEqual(order.filter(Boolean), ["turtle", "stdout", "end"]);
});

test("tegningen animeres i valgt fart, og Vis ferdig tegner resten med en gang", async () => {
  await runCode(
    "import turtle\nturtle.speed(1)\nturtle.pensize(4)\nturtle.forward(200)\nturtle.left(90)\nturtle.forward(200)",
  );
  const skip = app.page.getByRole("button", { name: "Vis ferdig" });
  await skip.waitFor();
  // Vent til den første streken er i gang (50 piksler i sekundet).
  await app.page.waitForFunction(() => {
    const el = document.querySelector(".python-turtle canvas");
    const scale = el.width / parseFloat(el.style.maxWidth);
    return (
      el
        .getContext("2d")
        .getImageData((el.width / scale / 2 + 3) * scale, (el.height / scale / 2) * scale, 1, 1)
        .data[3] === 255
    );
  });
  assert.deepEqual(
    await pixel(200, 150),
    [255, 255, 255, 255],
    "den andre streken er ikke tegnet ennå",
  );
  await skip.click();
  await canvas()
    .and(app.page.locator('[aria-label="Figur 1: Skilpaddetegning med 2 streker."]'))
    .waitFor();
  assert.deepEqual(await pixel(200, 150), [0, 0, 0, 255]);
});

test("redusert bevegelse: alt tegnes med en gang", async () => {
  await app.page.emulateMedia({ reducedMotion: "reduce" });
  try {
    await runCode("from turtle import *\nspeed(1)\nforward(200)");
    await canvas()
      .and(app.page.locator('[aria-label="Figur 1: Skilpaddetegning med 1 strek."]'))
      .waitFor({ timeout: 2000 });
  } finally {
    await app.page.emulateMedia({ reducedMotion: "no-preference" });
  }
});

test("posisjon, retning, fyll, prikker, tekst og bakgrunn", async () => {
  await runCode(
    [
      "import turtle",
      "t = turtle.Turtle()",
      "t.speed(0)",
      'turtle.bgcolor("lightblue")',
      "t.forward(100)",
      "print(t.pos(), t.heading())",
      "t.left(90)",
      "print(round(t.heading()), t.distance(0, 0))",
      "turtle.colormode(255)",
      "t.color((200, 0, 0), (0, 128, 0))",
      "t.begin_fill()",
      "t.circle(40)",
      "t.end_fill()",
      't.dot(10, "gold")',
      't.write("Hei", align="center")',
    ].join("\n"),
  );
  assert.match(await app.output().innerText(), /\(100\.00,0\.00\) 0\.0\n90 100\.0/);
  await canvas().and(app.page.locator('[aria-label*="1 fylt figur"]')).waitFor();
  assert.match(await canvas().getAttribute("aria-label"), /1 prikk\. Tekst: «Hei»\.$/);
  assert.deepEqual(await pixel(-200, 200), [173, 216, 230, 255], "bakgrunnen er lightblue");
  assert.deepEqual(await pixel(60, 0), [0, 128, 0, 255], "sirkelen er fylt med grønt");
});

test("ukjent farge gir et feilkort på norsk, på linjen i elevens kode", async () => {
  await runCode('import turtle\nturtle.forward(10)\nturtle.color("rød")');
  assert.equal(await phase(), "error");
  const text = await app.output().innerText();
  assert.match(text, /Fargen «rød» finnes ikke/);
  assert.match(text, /Gå til linje 3/);
  await app.page.getByText("Vis feilmeldingen fra Python").click();
  assert.match(await app.output().innerText(), /TurtleGraphicsError: bad color string: rød/);
  // Det som ble tegnet før feilen, vises.
  await canvas().waitFor();
});

test("tegningen vises før programmet spør med input()", async () => {
  await app.setCode(
    'import turtle\nturtle.speed(0)\nturtle.forward(100)\nn = input("Hvor mange? ")\nprint(n)',
  );
  await app.run();
  await app.answerField().waitFor();
  await canvas().waitFor();
  await app.answerField().fill("3");
  await app.answerField().press("Enter");
  await app.finished();
});

test("hver kjøring får nytt lerret og ny skilpadde", async () => {
  await runCode("import turtle\nturtle.speed(0)\nturtle.forward(50)\nprint(turtle.pos())");
  await runCode("import turtle\nturtle.speed(0)\nturtle.forward(50)\nprint(turtle.pos())");
  assert.equal(await canvas().count(), 1);
  assert.match(await app.output().innerText(), /^\(50\.00,0\.00\)/m);
});

test("Stopp avbryter en uendelig turtle-løkke", async () => {
  await app.setCode(
    "import turtle\nturtle.speed(0)\nwhile True:\n    turtle.forward(1)\n    turtle.left(1)",
  );
  await app.run();
  await canvas().waitFor();
  await app.page.getByRole("button", { name: "Stopp", exact: true }).click();
  await app.finished();
  assert.equal(await phase(), "stopped");
});

test("ingen feil i konsollen", () => {
  assert.deepEqual(app.errors, []);
});
