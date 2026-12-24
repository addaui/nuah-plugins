// SPDX-License-Identifier: Apache-2.0
// Draws settings into `root` from their type alone, without a framework. `items` come from `prefs.schema`, `values`
// from `prefs.get`; `onChange(key, value)` is called with the typed value.

const INPUT = { boolean: "checkbox", integer: "number", color: "color", string: "text" };

export function draw(root, items, values, onChange) {
  const doc = root.ownerDocument;
  const lang = doc.documentElement.lang || "en";
  const text = (label) => label[lang] ?? label.en;
  const add = (to, tag, content) => {
    const el = to.appendChild(doc.createElement(tag));
    if (content !== undefined) el.textContent = content;
    return el;
  };
  root.replaceChildren();
  for (const item of items.filter((i) => i.used !== false)) {
    const label = add(root, "label", text(item.label));
    const control = add(label, item.type === "choice" ? "select" : "input");
    const value = values[item.key] ?? item.default;
    if (item.type === "choice") {
      for (const choice of item.choices) add(control, "option", text(choice.label)).value = choice.value;
    } else {
      control.type = INPUT[item.type];
      if (item.min !== undefined) control.min = item.min;
      if (item.max !== undefined) control.max = item.max;
      if (item.max_length !== undefined) control.maxLength = item.max_length;
    }
    if (item.type === "boolean") control.checked = value;
    else control.value = value;
    control.disabled = item.locked === true;
    control.addEventListener("change", () => {
      if (item.type === "boolean") onChange(item.key, control.checked);
      else if (item.type !== "integer") onChange(item.key, control.value);
      else if (control.value !== "" && control.validity.valid) onChange(item.key, Number(control.value));
    });
  }
  const unused = items.filter((i) => i.used === false);
  if (!unused.length) return;
  add(root, "h2", text({ en: "Not used here", ar: "غير مستخدمة هنا" }));
  const list = add(root, "ul");
  for (const item of unused) add(list, "li", text(item.label));
}
