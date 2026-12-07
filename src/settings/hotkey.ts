/** "Ctrl+Alt+H" from a key press, or null while only modifiers are down / none is held. */
export function hotkeyOf(e: { ctrlKey: boolean; altKey: boolean; shiftKey: boolean; metaKey: boolean; code: string }): string | null {
  if (/^(Control|Alt|Shift|Meta|OS)/.test(e.code)) return null;
  const mods = [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift", e.metaKey && "Super"].filter(Boolean);
  if (mods.length === 0 || (mods.length === 1 && e.shiftKey)) return null;
  const key = e.code.replace(/^Key/, "").replace(/^Digit/, "");
  return [...mods, key].join("+");
}
