import { useEffect, useState } from "react";
import { api, errorText, type PluginCandidate } from "../api";

type L = (k: string, v?: Record<string, string | number>) => string;

/** Split a command line into arguments; "quotes" keep spaces. */
export function splitArgs(text: string): string[] {
  const out: string[] = [];
  let cur = "";
  let quote: string | null = null;
  let has = false;
  for (const c of text) {
    if (quote) {
      if (c === quote) quote = null;
      else cur += c;
    } else if (c === '"' || c === "'") {
      quote = c;
      has = true;
    } else if (/\s/.test(c)) {
      if (has || cur) out.push(cur);
      cur = "";
      has = false;
    } else {
      cur += c;
      has = true;
    }
  }
  if (has || cur) out.push(cur);
  return out;
}

/** The reverse of splitArgs: quote arguments with spaces. */
export function joinArgs(args: string[]): string {
  return args.map((a) => (a === "" || /\s|"|'/.test(a) ? `"${a.replace(/"/g, "'")}"` : a)).join(" ");
}

/** What the form needs from a candidate before it can be added. */
export function missing(args: string[], env: PluginCandidate["env"], values: Record<string, string>): string[] {
  const m: string[] = [];
  if (args.some((a) => a.includes("{folder}") || /^<.+>$/.test(a))) m.push("args");
  for (const e of env) if (e.required && !values[e.name]?.trim()) m.push(e.name);
  return m;
}

const INSTALL = {
  uvx: navigator.userAgent.includes("Windows")
    ? 'powershell -ExecutionPolicy ByPass -c "irm https://astral.sh/uv/install.ps1 | iex"'
    : "curl -LsSf https://astral.sh/uv/install.sh | sh",
  npx: "https://nodejs.org",
};

/** Suggested plugins, a search in the MCP Registry, and the "Add an MCP server" form they fill. */
export function PluginFinder({ L, report, onAdded }: { L: L; report: (m: string) => void; onAdded: () => void }) {
  const [suggested, setSuggested] = useState<PluginCandidate[]>([]);
  const [runtimes, setRuntimes] = useState<{ npx: string | null; uvx: string | null } | null>(null);
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<PluginCandidate[] | null>(null);
  const [searching, setSearching] = useState(false);
  // The form.
  const [picked, setPicked] = useState<PluginCandidate | null>(null);
  const [name, setName] = useState("");
  const [command, setCommand] = useState("");
  const [args, setArgs] = useState("");
  const [values, setValues] = useState<Record<string, string>>({});

  const loadRuntimes = () => void api.pluginRuntimes().then(setRuntimes);
  useEffect(() => {
    void api.pluginSuggestions().then(setSuggested);
    loadRuntimes();
  }, []);

  const fail = (e: unknown) => report(L("common.error", { msg: errorText(e) }));
  const search = () => {
    if (!query.trim()) return;
    setSearching(true);
    api
      .pluginSearch(query)
      .then(setResults, fail)
      .finally(() => setSearching(false));
  };
  const use = async (c: PluginCandidate) => {
    loadRuntimes();
    const [cmd, a] = await api.pluginCommand(c.runtime, c.package, c.args);
    setPicked(c);
    setName(c.name);
    setCommand(cmd);
    setArgs(joinArgs(a));
    setValues({});
    window.setTimeout(() => document.getElementById("plugin-form")?.scrollIntoView({ behavior: "smooth" }), 50);
  };
  const clear = () => {
    setPicked(null);
    setName("");
    setCommand("");
    setArgs("");
    setValues({});
  };
  const chooseFolder = async () => {
    const dir = await api.pickFolder().catch(fail);
    if (dir) setArgs(joinArgs(splitArgs(args).map((a) => (a === "{folder}" ? dir : a.replace("{folder}", dir)))));
  };

  const env = picked?.env ?? [];
  const argList = splitArgs(args);
  const todo = missing(argList, env, values);
  const add = async () => {
    const plain: Record<string, string> = {};
    const secrets: Record<string, string> = {};
    for (const e of env) {
      const v = values[e.name]?.trim();
      if (!v) continue;
      (e.secret ? secrets : plain)[e.name] = v;
    }
    try {
      await api.createMcpPlugin(name.trim(), command.trim(), argList, plain, secrets, picked ? describe(picked) : undefined);
      clear();
      report(L("plugins.added"));
      onAdded();
    } catch (e) {
      fail(e);
    }
  };
  const describe = (c: PluginCandidate) => (c.curated ? L(`plugins.s.${c.name}`) : c.description) || c.description;

  const card = (c: PluginCandidate) => {
    const need = c.runtime === "uvx" ? runtimes?.uvx : runtimes?.npx;
    return (
      <div key={`${c.source}|${c.package}`} className={`card cand${c.danger ? " danger" : ""}`}>
        <div className="card-head">
          <strong>{c.name}</strong>
          <span className="tag">{c.runtime}</span>
          {c.curated && <span className="tag ok">{L("plugins.curated")}</span>}
          {c.env.some((e) => e.secret) && <span className="tag">🔑 {L("plugins.needsKey")}</span>}
        </div>
        <div className="muted">{describe(c)}</div>
        <small className="pkg">
          {c.package}
          {c.source && ` · ${c.source}`}
        </small>
        {c.danger && <div className="warn">⚠️ {L("plugins.danger")}</div>}
        {!c.curated && !c.danger && <small className="unverified">{L("plugins.unverified")}</small>}
        <div className="row">
          <button className="btn primary" onClick={() => void use(c)}>
            {L("plugins.use")}
          </button>
          {c.repository.startsWith("https://") && (
            <button className="btn" onClick={() => void api.openUrl(c.repository).catch(fail)}>
              {L("plugins.source")}
            </button>
          )}
          {runtimes && !need && <small className="warn-text">{L("plugins.missingRuntime", { tool: c.runtime })}</small>}
        </div>
      </div>
    );
  };

  return (
    <>
      <h2>{L("plugins.find")}</h2>
      {runtimes && (
        <div className="runtimes">
          {(["npx", "uvx"] as const).map((r) => (
            <div key={r}>
              {runtimes[r] ? (
                <small>
                  ✅ <code>{r}</code> {runtimes[r]}
                </small>
              ) : (
                <small>
                  ❌ <code>{r}</code> {L(r === "uvx" ? "plugins.noUvx" : "plugins.noNpx")} <code className="copy">{INSTALL[r]}</code>
                </small>
              )}
            </div>
          ))}
        </div>
      )}
      <h3>{L("plugins.suggested")}</h3>
      <div className="cand-list">{suggested.map(card)}</div>

      <h3>{L("plugins.searchTitle")}</h3>
      <div className="row">
        <input
          className="grow"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && search()}
          placeholder={L("plugins.searchPlaceholder")}
        />
        <button className="btn" disabled={!query.trim() || searching} onClick={search}>
          {searching ? "…" : L("plugins.search")}
        </button>
      </div>
      <small>{L("plugins.searchHint")}</small>
      {results && results.length === 0 && <p className="muted">{L("plugins.noResults")}</p>}
      {results && results.length > 0 && <div className="cand-list">{results.map(card)}</div>}

      <h2 id="plugin-form">{L("plugins.addMcp")}</h2>
      {picked && (
        <div className={`picked${picked.danger ? " danger" : ""}`}>
          {L("plugins.filledFrom", { name: picked.name })}{" "}
          <button className="link" onClick={clear}>
            {L("plugins.clearForm")}
          </button>
          {picked.danger && <div className="warn">⚠️ {L("plugins.danger")}</div>}
        </div>
      )}
      <div className="grid2">
        <label>
          {L("plugins.name")}
          <input value={name} onChange={(e) => setName(e.target.value)} placeholder="Web search" />
        </label>
        <label>
          {L("plugins.command")}
          <input value={command} onChange={(e) => setCommand(e.target.value)} placeholder="npx" />
        </label>
      </div>
      <label>
        {L("plugins.args")}
        <div className="row">
          <input className="grow" value={args} onChange={(e) => setArgs(e.target.value)} placeholder="-y @modelcontextprotocol/server-everything" />
          {args.includes("{folder}") && (
            <button className="btn" onClick={() => void chooseFolder()}>
              📂 {L("plugins.chooseFolder")}
            </button>
          )}
        </div>
      </label>
      {env.map((e) => (
        <label key={e.name}>
          <span>
            <code>{e.name}</code>
            {e.required && " *"} {e.secret && <small>🔑 {L("plugins.keyring")}</small>}
          </span>
          <input
            type={e.secret ? "password" : "text"}
            value={values[e.name] ?? ""}
            autoComplete="off"
            onChange={(ev) => setValues((v) => ({ ...v, [e.name]: ev.target.value }))}
            placeholder={e.description}
          />
        </label>
      ))}
      {todo.includes("args") && <small className="warn-text">{L("plugins.fillArgs")}</small>}
      <div className="row">
        <button className="btn primary" disabled={!name.trim() || !command.trim() || todo.length > 0} onClick={() => void add()}>
          {L("plugins.add")}
        </button>
        <button className="btn" onClick={() => void api.openPluginsFolder()}>
          {L("plugins.openFolder")}
        </button>
      </div>
      <small>{L("plugins.addHint")}</small>
      <small>{L("plugins.format")}</small>
    </>
  );
}
