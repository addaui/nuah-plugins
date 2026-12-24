// SPDX-License-Identifier: Apache-2.0
import { describe, expect, it } from "vitest";
import { lookAt, nearest } from "../src/engine.js";

describe("the engine", () => {
  it("shows the nearest state a generator draws, ending at idle", () => {
    expect(nearest("writing", ["idle", "thinking"])).toBe("thinking");
    expect(nearest("speaking", ["idle", "writing"])).toBe("writing");
    expect(nearest("asleep", ["idle"])).toBe("idle");
    expect(nearest("waiting", ["idle", "listening"])).toBe("listening");
    expect(nearest("nonsense" as never, ["idle"])).toBe("idle");
  });
  it("tells where the pointer is from a box, within -1 and 1", () => {
    const box = { left: 0, top: 0, width: 100, height: 100 };
    expect(lookAt(box, null)).toBeNull();
    expect(lookAt(box, { x: 50, y: 50 })).toEqual({ x: 0, y: 0 });
    expect(lookAt(box, { x: 5000, y: -5000 })).toEqual({ x: 1, y: -1 });
  });
});
