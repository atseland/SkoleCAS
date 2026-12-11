// Norske forklaringer på de vanligste feilene for nybegynnere. Python skriver meldingene på engelsk;
// her kjennes de igjen og får en tittel og et råd. Ukjente feil får ingen forklaring, bare Pythons
// egen melding: en vag oversettelse er verre enn ingen.
import type { Key } from "../i18n";
import type { PyError } from "../python/runner";

export interface Explanation {
  title: Key;
  hint: Key | null;
  params: Record<string, string>;
  /** Navnet Python foreslår («Did you mean: …?»), hvis noen. */
  suggestion: string | null;
}

const said = (title: Key, hint: Key | null, params: Record<string, string> = {}) => ({
  title,
  hint,
  params,
});

function syntax(detail: string) {
  if (/expected ':'/.test(detail)) return said("python.err.colon", "python.err.colon.hint");
  if (/was never closed/.test(detail))
    return said("python.err.unclosed", "python.err.unclosed.hint");
  if (/^unmatched /.test(detail) || /does not match opening parenthesis/.test(detail))
    return said("python.err.unmatched", "python.err.unmatched.hint");
  if (/unterminated (triple-quoted )?string literal/.test(detail))
    return said("python.err.string", "python.err.string.hint");
  if (/Perhaps you forgot a comma/.test(detail))
    return said("python.err.comma", "python.err.comma.hint");
  if (/Maybe you meant '==' /.test(detail))
    return said("python.err.compare", "python.err.compare.hint");
  return null;
}

function indentation(detail: string) {
  if (/expected an indented block/.test(detail))
    return said("python.err.indentExpected", "python.err.indentExpected.hint");
  if (/unexpected indent/.test(detail))
    return said("python.err.indentUnexpected", "python.err.indentUnexpected.hint");
  if (/unindent does not match/.test(detail))
    return said("python.err.indentMismatch", "python.err.indentMismatch.hint");
  return null;
}

function match(error: PyError) {
  const { kind, detail, name } = error;
  switch (kind) {
    case "NameError":
    case "UnboundLocalError":
      return name ? said("python.err.name", "python.err.name.hint", { name }) : null;
    case "SyntaxError":
      return syntax(detail);
    case "IndentationError":
      return indentation(detail);
    case "TabError":
      return said("python.err.tabs", "python.err.tabs.hint");
    case "TypeError":
      if (
        /can only concatenate str \(not "(int|float)"\) to str/.test(detail) ||
        /unsupported operand type\(s\) for \+: '(int|float)' and 'str'/.test(detail)
      )
        return said("python.err.strPlusNumber", "python.err.strPlusNumber.hint");
      return null;
    case "ValueError": {
      const notInt = /invalid literal for int\(\) with base 10: '(.*)'/.exec(detail);
      if (notInt) return said("python.err.notInt", "python.err.notInt.hint", { value: notInt[1] });
      const notFloat = /could not convert string to float: '(.*)'/.exec(detail);
      if (notFloat)
        return said("python.err.notFloat", "python.err.notFloat.hint", { value: notFloat[1] });
      return null;
    }
    case "ZeroDivisionError":
      return said("python.err.zero", "python.err.zero.hint");
    case "IndexError":
      return /index out of range/.test(detail)
        ? said("python.err.index", "python.err.index.hint")
        : null;
    case "ModuleNotFoundError":
      return name
        ? said("python.err.module", "python.err.module.hint", { name: name.split(".")[0] })
        : null;
    case "AttributeError": {
      const found =
        /^module '(.+?)' has no attribute '(.+?)'/.exec(detail) ??
        /^'(.+?)' object has no attribute '(.+?)'/.exec(detail);
      return found
        ? said("python.err.attribute", "python.err.attribute.hint", {
            owner: found[1],
            name: found[2],
          })
        : null;
    }
    case "TurtleGraphicsError": {
      const color = /^bad color string: (.*)$/.exec(detail);
      if (color) return said("python.err.color", "python.err.color.hint", { value: color[1] });
      return /tastatur, mus/.test(detail)
        ? said("python.err.turtleEvents", "python.err.turtleEvents.hint")
        : null;
    }
    case "RecursionError":
      return said("python.err.recursion", "python.err.recursion.hint");
    case "RuntimeError":
      return /^input\(\) is not available/.test(detail)
        ? said("python.err.noInput", "python.err.noInput.hint")
        : null;
    default:
      return null;
  }
}

/** Forklaringen på feilen, eller null når den ikke er kjent. */
export function explain(error: PyError): Explanation | null {
  const found = match(error);
  if (!found) return null;
  const suggestion = /Did you mean: '(.+?)'\?/.exec(error.message)?.[1] ?? null;
  return { ...found, suggestion };
}
