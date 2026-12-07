import { describe, expect, it } from "vitest";
import { hotkeyOf } from "./hotkey";

const key = (code: string, mods: Partial<Record<"ctrlKey" | "altKey" | "shiftKey" | "metaKey", boolean>> = {}) => ({
  ctrlKey: false,
  altKey: false,
  shiftKey: false,
  metaKey: false,
  code,
  ...mods,
});

describe("hotkeyOf", () => {
  it("builds the shortcut text", () => {
    expect(hotkeyOf(key("KeyH", { ctrlKey: true, altKey: true }))).toBe("Ctrl+Alt+H");
    expect(hotkeyOf(key("Digit1", { metaKey: true }))).toBe("Super+1");
    expect(hotkeyOf(key("Space", { ctrlKey: true, shiftKey: true }))).toBe("Ctrl+Shift+Space");
  });
  it("waits for a real key and needs a modifier", () => {
    expect(hotkeyOf(key("ControlLeft", { ctrlKey: true }))).toBeNull();
    expect(hotkeyOf(key("KeyH"))).toBeNull();
    expect(hotkeyOf(key("KeyH", { shiftKey: true }))).toBeNull();
  });
});
