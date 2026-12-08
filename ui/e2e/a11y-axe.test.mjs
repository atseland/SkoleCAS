// Universell utforming: axe-core (WCAG 2.1 A og AA) på alle visninger og dialoger i begge temaer.
// Tilstandene og oppsettet er felles med `a11y.test.mjs` (`a11y-scenarios.mjs`).
import { before, describe, it } from "node:test";
import { EXAM_SKIP } from "./exam-off.mjs";
import { SCENARIOS, suite, t } from "./a11y-scenarios.mjs";

suite(() => {
  for (const theme of ["light", "dark"]) {
    describe(`axe, ${theme}`, () => {
      before(() => t.emulateMedia({ colorScheme: theme, reducedMotion: null, contrast: null }));
      for (const [name, scenario] of Object.entries(SCENARIOS)) {
        it(name, { skip: name === "Dialog eksamen" && EXAM_SKIP }, () =>
          scenario(`${theme}: ${name}`),
        );
      }
    });
  }
});
