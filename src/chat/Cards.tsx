import { useState } from "react";
import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";
import { api, errorText, type OrganizePlan, type PendingDelete } from "../api";
import { t } from "../i18n";

/** Markdown without images or navigation (links render as plain underlined text). */
export function Markdown({ text }: { text: string }) {
  return (
    <ReactMarkdown
      remarkPlugins={[remarkGfm]}
      disallowedElements={["img"]}
      components={{ a: ({ children, href }) => <u title={href}>{children}</u> }}
    >
      {text}
    </ReactMarkdown>
  );
}

const baseName = (p: string) => p.split("/").filter(Boolean).pop() ?? p;

export function PlanCard({
  plan,
  lang,
  intro,
  onDone,
}: {
  plan: OrganizePlan;
  lang: string;
  intro: string;
  onDone: (result: { moved: number; batch: string } | null, error?: string) => void;
}) {
  const [busy, setBusy] = useState(false);
  return (
    <div>
      <div>{intro}</div>
      <div className="meta">{t(lang, "plan.title", { folder: baseName(plan.folder) })}</div>
      <ul className="file-list">
        {plan.summary.map(([cat, n]) => (
          <li key={cat}>
            📁 {cat}: {t(lang, "plan.files", { count: n })}
          </li>
        ))}
      </ul>
      <div className="row">
        <button
          className="btn primary"
          disabled={busy}
          onClick={async () => {
            setBusy(true);
            try {
              onDone(await api.applyPlan(plan.id));
            } catch (e) {
              onDone(null, errorText(e));
            }
          }}
        >
          {t(lang, "plan.apply")}
        </button>
        <button
          className="btn"
          disabled={busy}
          onClick={() => {
            void api.discardPlan(plan.id);
            onDone(null);
          }}
        >
          {t(lang, "plan.cancel")}
        </button>
      </div>
    </div>
  );
}

export function DeleteCard({
  req,
  lang,
  intro,
  onDone,
}: {
  req: PendingDelete;
  lang: string;
  intro: string;
  onDone: (deleted: number | null, error?: string) => void;
}) {
  const [busy, setBusy] = useState(false);
  const kb = Math.ceil(req.totalBytes / 1024);
  return (
    <div>
      <div>{intro}</div>
      <div className="meta">
        {t(lang, "delete.title", { count: req.names.length })} ({kb} KB)
      </div>
      <ul className="file-list">
        {req.names.map((n) => (
          <li key={n} title={n}>
            {n}
          </li>
        ))}
      </ul>
      <div className="row">
        <button
          className="btn danger"
          disabled={busy}
          onClick={async () => {
            setBusy(true);
            try {
              onDone(await api.confirmDelete(req.token));
            } catch (e) {
              onDone(null, errorText(e));
            }
          }}
        >
          {t(lang, "delete.confirm")}
        </button>
        <button
          className="btn"
          disabled={busy}
          onClick={() => {
            void api.cancelDelete(req.token);
            onDone(null);
          }}
        >
          {t(lang, "delete.cancel")}
        </button>
      </div>
    </div>
  );
}

export function UndoCard({
  text,
  batch,
  lang,
  onUndone,
}: {
  text: string;
  batch: string;
  lang: string;
  onUndone: (count: number | null, error?: string) => void;
}) {
  const [busy, setBusy] = useState(false);
  return (
    <div>
      <div>{text}</div>
      <div className="row">
        <button
          className="btn"
          disabled={busy}
          onClick={async () => {
            setBusy(true);
            try {
              onUndone(await api.undoBatch(batch));
            } catch (e) {
              onUndone(null, errorText(e));
            }
          }}
        >
          ↶ {t(lang, "plan.undo")}
        </button>
      </div>
    </div>
  );
}

/** Note command prefixes in all four languages, e.g. "Ghi chú: …", "Note: …". */
const NOTE_RE = /^\s*(ghi chú|ghi chu|note|memo|メモ|笔记|筆記)\s*[:：]\s*/i;
export function stripNotePrefix(text: string): string | null {
  return NOTE_RE.test(text) ? text.replace(NOTE_RE, "") : null;
}

export const hhmm = (iso: string | null) =>
  iso ? new Date(iso).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" }) : "";
