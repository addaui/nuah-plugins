// @vitest-environment jsdom
// The tiny product's page draws settings it knows nothing about, from the items the Rust test
// (crates/nuah-prefs/tests/tiny_product.rs) compares with the real answer.
import { beforeEach, describe, expect, it, vi } from "vitest";
// @ts-expect-error: the tiny product is a plain page, without types
import { draw } from "../../../crates/nuah-prefs/tests/tiny/page.js";
import items from "../../../crates/nuah-prefs/tests/tiny/items.json";

const values = { language: "ar", calendar: "both", avatar_color: "#1a2b3c", confirm_before_delete: false, "reading.time": true, "reading.width": 55, "second.greeting": "hi" };

let root: HTMLElement;
const onChange = vi.fn();
beforeEach(() => {
  document.documentElement.lang = "";
  root = document.createElement("div");
  onChange.mockClear();
});

const control = (label: string) => {
  const found = [...root.querySelectorAll("label")].find((l) => l.firstChild?.textContent === label);
  return found!.control as HTMLInputElement & HTMLSelectElement;
};
const change = (label: string, set: (c: HTMLInputElement & HTMLSelectElement) => void) => {
  const c = control(label);
  set(c);
  c.dispatchEvent(new Event("change", { bubbles: true }));
};

describe("tiny product", () => {
  it("draws a control of the right kind for each used setting, with its value", () => {
    draw(root, items, values, onChange);
    expect(root.querySelectorAll("input, select")).toHaveLength(items.length - 1);
    expect(control("Language").value).toBe("ar");
    expect([...control("Language").options].map((o) => o.text)).toEqual(["English", "Arabic"]);
    expect([control("Avatar colour").type, control("Avatar colour").value]).toEqual(["color", "#1a2b3c"]);
    expect([control("Confirm before deleting").type, control("Confirm before deleting").checked]).toEqual(["checkbox", false]);
    const width = control("Line width");
    expect([width.type, width.value, width.min, width.max]).toEqual(["number", "55", "40", "100"]);
    const greeting = control("Greeting");
    expect([greeting.type, greeting.value, greeting.maxLength]).toEqual(["text", "hi", 20]);
    expect(onChange).not.toHaveBeenCalled();
  });

  it("lists what it does not use, without a control", () => {
    draw(root, items, values, onChange);
    const heading = root.querySelector("h2")!;
    expect(heading.textContent).toBe("Not used here");
    expect([...heading.nextElementSibling!.children].map((li) => li.textContent)).toEqual(["Cover colour"]);
  });

  it("has no such list when everything is used", () => {
    draw(root, items.filter((i) => i.used !== false), values, onChange);
    expect(root.querySelector("h2")).toBeNull();
  });

  it("sends the key and the typed value of a change", () => {
    draw(root, items, values, onChange);
    change("Show reading time", (c) => (c.checked = false));
    change("Line width", (c) => (c.value = "90"));
    change("Calendar", (c) => (c.value = "hijri"));
    change("Avatar colour", (c) => (c.value = "#00ff00"));
    change("Greeting", (c) => (c.value = "salam"));
    expect(onChange.mock.calls).toEqual([["reading.time", false], ["reading.width", 90], ["calendar", "hijri"], ["avatar_color", "#00ff00"], ["second.greeting", "salam"]]);
  });

  it("does not send a number that is empty, outside its limits or not whole", () => {
    draw(root, items, values, onChange);
    for (const bad of ["", "39", "101", "50.5"]) change("Line width", (c) => (c.value = bad));
    expect(onChange).not.toHaveBeenCalled();
  });

  it("disables a locked setting", () => {
    draw(root, items.map((i) => (i.key === "reading.width" ? { ...i, locked: true } : i)), values, onChange);
    expect(control("Line width").disabled).toBe(true);
    expect(control("Greeting").disabled).toBe(false);
  });

  it("uses the document's language, else English", () => {
    document.documentElement.lang = "ar";
    draw(root, items, values, onChange);
    expect(control("عرض السطر").value).toBe("55");
    expect(control("Greeting").value).toBe("hi");
    expect(root.querySelector("h2")!.textContent).toBe("غير مستخدمة هنا");
  });

  it("puts labels in as text and draws again from nothing", () => {
    const odd = [{ key: "a.b", type: "boolean", default: true, label: { en: "<img src=x>" } }];
    draw(root, odd, {}, onChange);
    draw(root, odd, {}, onChange);
    expect(root.querySelector("img")).toBeNull();
    expect(root.querySelectorAll("input")).toHaveLength(1);
    expect(control("<img src=x>").checked).toBe(true);
  });
});
