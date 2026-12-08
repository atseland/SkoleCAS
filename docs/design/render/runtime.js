// Liten gjengiver for designfilene (*.dc.html) i docs/design/flater.
// Støtter det filene bruker: {{hull}}, <sc-if>, <sc-for>, <dc-import> og <x-import>.
// Brukes bare til å lage referansebilder; ikke en del av appen.
(function () {
  class DCLogic {
    constructor(props) {
      this.props = props;
    }
  }
  window.DCLogic = DCLogic;
  const cache = {};

  function camel(name) {
    return name.replace(/-([a-z])/g, (_, c) => c.toUpperCase());
  }

  function lookup(expr, scope) {
    expr = expr.trim();
    if (expr === "true") return true;
    if (expr === "false") return false;
    if (expr === "null") return null;
    if (/^-?\d+(\.\d+)?$/.test(expr)) return Number(expr);
    if (/^'.*'$|^".*"$/.test(expr)) return expr.slice(1, -1);
    let value = scope;
    for (const part of expr.split(".")) {
      if (value == null) return undefined;
      value = value[part];
    }
    return value;
  }

  const ONE = /^\s*\{\{([^}]*)\}\}\s*$/;
  function raw(text, scope) {
    const m = ONE.exec(text);
    if (m) return lookup(m[1], scope);
    return interpolate(text, scope);
  }
  function interpolate(text, scope) {
    return text.replace(/\{\{([^}]*)\}\}/g, (_, e) => {
      const v = lookup(e, scope);
      return v == null ? "" : String(v);
    });
  }

  async function load(name) {
    if (!cache[name]) {
      cache[name] = (async () => {
        const html = await (await fetch(`../flater/${name}.dc.html`)).text();
        const doc = new DOMParser().parseFromString(html, "text/html");
        const xdc = doc.querySelector("x-dc");
        const helmet = xdc.querySelector("helmet");
        if (helmet) {
          for (const el of helmet.children) {
            const key = el.outerHTML;
            if (!document.head.querySelector(`[data-key="${CSS.escape(key)}"]`)) {
              const clone = document.importNode(el, true);
              clone.dataset.key = key;
              document.head.appendChild(clone);
            }
          }
          helmet.remove();
        }
        const script = doc.querySelector("script[data-dc-script]");
        const defaults = {};
        const meta = JSON.parse(script.getAttribute("data-props") || "{}");
        for (const [k, v] of Object.entries(meta)) if (!k.startsWith("$") && "default" in v) defaults[k] = v.default;
        const Component = new Function("DCLogic", `${script.textContent}\n;return Component;`)(DCLogic);
        return { template: xdc, Component, defaults, meta };
      })();
    }
    return cache[name];
  }

  async function renderComponent(name, props) {
    const { template, Component, defaults } = await load(name);
    const all = { ...defaults, ...props };
    const instance = new Component(all);
    const vals = instance.renderVals ? instance.renderVals() : {};
    const scope = { ...vals };
    const holder = document.createElement("div");
    for (const child of template.childNodes) holder.appendChild(document.importNode(child, true));
    await walk(holder, scope);
    return [...holder.childNodes];
  }

  async function walk(node, scope) {
    for (const child of [...node.childNodes]) {
      if (child.nodeType === Node.TEXT_NODE) {
        if (child.data.includes("{{")) child.data = interpolate(child.data, scope);
        continue;
      }
      if (child.nodeType !== Node.ELEMENT_NODE) continue;
      const tag = child.tagName.toLowerCase();
      if (tag === "sc-if") {
        const v = raw(child.getAttribute("value") ?? "", scope);
        if (v && v !== "false") {
          await walk(child, scope);
          child.replaceWith(...child.childNodes);
        } else child.remove();
        continue;
      }
      if (tag === "sc-for") {
        const list = raw(child.getAttribute("list") ?? "", scope) || [];
        const as = child.getAttribute("as") || "item";
        const out = [];
        let index = 0;
        for (const item of list) {
          const copy = child.cloneNode(true);
          await walk(copy, { ...scope, [as]: item, index: index++ });
          out.push(...copy.childNodes);
        }
        child.replaceWith(...out);
        continue;
      }
      if (tag === "dc-import") {
        const props = {};
        for (const a of child.attributes) {
          if (a.name === "name" || a.name.startsWith("hint-")) continue;
          props[camel(a.name)] = raw(a.value, scope);
        }
        const nodes = await renderComponent(child.getAttribute("name"), props);
        child.replaceWith(...nodes);
        continue;
      }
      if (tag === "x-import") {
        const path = child.getAttribute("component-from-global-scope").split(".");
        let C = window;
        for (const p of path) C = C?.[p];
        const props = {};
        for (const a of child.attributes) {
          if (a.name === "component-from-global-scope" || a.name.startsWith("hint-")) continue;
          props[camel(a.name)] = raw(a.value, scope);
        }
        const text = interpolate(child.textContent, scope).trim();
        const span = document.createElement("span");
        span.style.display = "contents";
        child.replaceWith(span);
        if (C) {
          window.ReactDOM.createRoot(span).render(window.React.createElement(C, props, text || undefined));
        } else span.textContent = `[mangler ${path.join(".")}]`;
        continue;
      }
      for (const a of [...child.attributes]) {
        if (a.value.includes("{{")) {
          const v = raw(a.value, scope);
          child.setAttribute(a.name, v == null ? "" : String(v));
        }
      }
      await walk(child, scope);
    }
  }

  window.renderDesign = async function (name, props = {}) {
    const root = document.getElementById("rot");
    root.replaceChildren(...(await renderComponent(name, props)));
    await document.fonts.ready;
    await new Promise((r) => setTimeout(r, 400));
  };
})();
