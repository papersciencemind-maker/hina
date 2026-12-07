import { useEffect, useRef, useState } from "react";
import type { ProviderConfig } from "../api";

export interface ModelGroup {
  id: string;
  name: string;
  models: string[];
}

/**
 * Providers that are ready to chat: their model list was fetched (so the connection worked) and,
 * if they need a key, a key is saved. The current route is always kept so it stays visible.
 */
export function readyGroups(providers: ProviderConfig[], keys: Record<string, boolean>, currentId?: string, currentModel?: string): ModelGroup[] {
  const groups = providers
    .filter((p) => p.models.length > 0 && (!p.needsKey || keys[p.id]))
    .map((p) => ({ id: p.id, name: p.name, models: p.models }));
  if (currentId && currentModel) {
    const g = groups.find((x) => x.id === currentId);
    if (!g) {
      const p = providers.find((x) => x.id === currentId);
      groups.unshift({ id: currentId, name: p?.name ?? currentId, models: [currentModel] });
    } else if (!g.models.includes(currentModel)) {
      g.models = [currentModel, ...g.models];
    }
  }
  return groups;
}

/**
 * Model picker drawn inside the chat box. A native <select> opens its own popup window, which takes
 * focus and made an unpinned chat box minimize.
 */
export function ModelMenu({
  groups,
  currentId,
  currentModel,
  title,
  emptyText,
  onPick,
}: {
  groups: ModelGroup[];
  currentId?: string;
  currentModel?: string;
  title: string;
  emptyText: string;
  onPick: (providerId: string, model: string) => void;
}) {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const away = (e: PointerEvent) => {
      if (!ref.current?.contains(e.target as Node)) setOpen(false);
    };
    const esc = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.stopPropagation();
        setOpen(false);
      }
    };
    document.addEventListener("pointerdown", away);
    document.addEventListener("keydown", esc, true);
    return () => {
      document.removeEventListener("pointerdown", away);
      document.removeEventListener("keydown", esc, true);
    };
  }, [open]);

  const currentName = groups.find((g) => g.id === currentId)?.name;
  const label = currentModel ? `${currentName ? `${currentName} · ` : ""}${currentModel}` : "—";
  return (
    <div className="model-menu" ref={ref}>
      <button className="model" title={title} onClick={() => setOpen((o) => !o)}>
        <span>{label}</span>
        <span className="caret">▾</span>
      </button>
      {open && (
        <div className="model-list" role="listbox">
          {groups.length === 0 && <div className="model-empty">{emptyText}</div>}
          {groups.map((g) => (
            <div key={g.id} className="model-group">
              <div className="model-group-name">{g.name}</div>
              {g.models.map((m) => {
                const on = g.id === currentId && m === currentModel;
                return (
                  <button
                    key={m}
                    role="option"
                    aria-selected={on}
                    className={on ? "on" : ""}
                    onClick={() => {
                      setOpen(false);
                      if (!on) onPick(g.id, m);
                    }}
                  >
                    {m}
                  </button>
                );
              })}
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
