import Simple from "./Simple";
import Delivery from "./Delivery";
import { useEffect, useState, type ReactNode, type FormEvent } from "react";
import { api, RequestRun, setToken } from "./api";

type Metrics = {
  changes: boolean;
  providers: string[];
  autonomous: boolean;
  workers: number;
  active: number;
  queued: number;
  finished: number;
  server_kib: number;
  available_kib: number;
  load: number;
  db_bytes: number;
  timeout: number;
};
async function metrics(): Promise<Metrics> {
  const res = await api("/api/metrics", { signal: AbortSignal.timeout(6000) });
  if (!res.ok) throw new Error();
  return res.json();
}
type Run = {
  kind: string;
  depends_on: number | null;
  mode: string;
  usage_json: string | null;
  started_at: string | null;
  id: number;
  task_id: number;
  project_id: number;
  path: string;
  prompt: string;
  provider: string;
  state: string;
  created_at: string;
  finished_at: string | null;
  detail: string | null;
  exit_code: number | null;
};

async function runs() {
  const response = await api("/api/runs", {
    signal: AbortSignal.timeout(6000),
  });
  if (!response.ok)
    throw new Error(
      response.status === 401 ? "Invalid access token." : "Queue unavailable.",
    );
  return (await response.json()) as Run[];
}

function finalAnswer(output: string) {
  let answer = "";
  for (const line of output.split("\n")) {
    try {
      const event = JSON.parse(line);
      if (
        event.type === "item.completed" &&
        event.item?.type === "agent_message" &&
        typeof event.item.text === "string"
      )
        answer = event.item.text;
      if (
        event.type === "assistant.message" &&
        typeof event.data?.content === "string" &&
        event.data.content
      )
        answer = event.data.content;
    } catch {
      continue;
    }
  }
  return answer;
}

function Logs({ id }: { id: number }) {
  const [answer, setAnswer] = useState("");
  const [text, setText] = useState("");
  const [state, setState] = useState("Streaming…");
  useEffect(() => {
    const controller = new AbortController();
    async function read() {
      const response = await api("/api/runs/" + id + "/events", {
        signal: controller.signal,
      });
      if (!response.ok || !response.body) throw new Error();
      const reader = response.body
        .pipeThrough(new TextDecoderStream())
        .getReader();
      let buffer = "";
      let output = "";
      while (true) {
        const chunk = await reader.read();
        if (chunk.done) {
          setState("Stream closed");
          return;
        }
        buffer += chunk.value;
        const lines = buffer.split("\n");
        buffer = lines.pop() ?? "";
        for (const line of lines) {
          if (!line.startsWith("data:")) continue;
          const data = line.slice(5).trim();
          if (data === "complete") {
            setAnswer(finalAnswer(output));
            setState("End of log");
            return;
          }
          const event = JSON.parse(data);
          if (event.channel === "stdout") output += event.content;
          setText(
            (previous) => previous + "[" + event.channel + "] " + event.content,
          );
        }
      }
    }
    read().catch(() => {
      if (!controller.signal.aborted)
        setState("Disconnected. Reopen logs to retry.");
    });
    return () => controller.abort();
  }, [id]);
  return (
    <div>
      {answer && (
        <div className="my-3 rounded-lg bg-emerald-300/5 p-3 whitespace-pre-wrap">
          {answer}
        </div>
      )}
      <details open={!answer}>
        <summary className="cursor-pointer">Event log</summary>
        <pre className="my-2 max-h-80 overflow-auto whitespace-pre-wrap break-all rounded-lg bg-black p-3 text-xs text-slate-200">
          {text}
        </pre>
      </details>
      <small>{state}</small>
    </div>
  );
}

export default function Execution({ children }: { children: ReactNode }) {
  const [mode, setMode] = useState<"loading" | "offline" | "locked" | "ready">(
    "loading",
  );
  const mobile =
    location.protocol === "https:" && location.hostname.endsWith(".ts.net");
  const [simple, setSimple] = useState(true);
  const [kind, setKind] = useState("review");
  const [depends, setDepends] = useState("");
  const [stats, setStats] = useState<Metrics>();
  const [provider, setProvider] = useState("");
  const [policy, setPolicy] = useState("assisted");
  const [list, setList] = useState<Run[]>([]);
  const [error, setError] = useState("");
  const [log, setLog] = useState<number | null>(null);
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    api("/api/system", { signal: AbortSignal.timeout(5000) })
      .then(async (response) => {
        if (!response.ok) throw new Error();
        if (mobile) {
          const [data, info] = await Promise.all([runs(), metrics()]);
          setList(data);
          setStats(info);
          setProvider(info.providers[0] ?? "");
          setPolicy(info.providers.length ? "assisted" : "manual");
          setMode("ready");
        } else setMode("locked");
      })
      .catch(() => setMode("offline"));
  }, []);
  useEffect(() => {
    if (mode !== "ready" || busy) return;
    let active = true;
    let pending = false;
    const timer = setInterval(async () => {
      if (pending) return;
      pending = true;
      try {
        const [data, latest] = await Promise.all([runs(), metrics()]);
        if (active) {
          setError((prev) =>
            prev.startsWith("Queue refresh failed") ? "" : prev,
          );
          setList(data);
          setStats(latest);
        }
      } catch {
        if (active)
          setError(
            "Queue refresh failed. Check connectivity or lock and reconnect.",
          );
      } finally {
        pending = false;
      }
    }, 4000);
    return () => {
      active = false;
      clearInterval(timer);
    };
  }, [mode, busy]);

  async function unlock(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = event.currentTarget;
    setToken(String(new FormData(form).get("token")));
    form.reset();
    setBusy(true);
    setError("");
    try {
      const [data, info] = await Promise.all([runs(), metrics()]);
      setStats(info);
      setKind("review");
      setDepends("");
      setProvider(info.providers[0] ?? "");
      setPolicy(info.providers.length ? "assisted" : "manual");
      setList(data);
      setMode("ready");
    } catch {
      setToken("");
      setError("Accesso non riuscito. Verifica la chiave e la connessione.");
    } finally {
      setBusy(false);
    }
  }
  async function send(path: string, body: object) {
    setBusy(true);
    setError("");
    try {
      const response = await api("/api/runs" + path, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(body),
        signal: AbortSignal.timeout(6000),
      });
      if (!response.ok)
        throw new Error(
          [400, 404, 409].includes(response.status)
            ? await response.text()
            : "Request failed. Check access.",
        );
      setList(await runs());
    } finally {
      setBusy(false);
    }
  }
  async function decide(run: Run, action: string) {
    if (
      action === "approve" &&
      !window.confirm(
        `Approve ${run.kind === "change" ? "Codex patch, Copilot review and isolated build/tests" : run.kind === "plan" ? "task planning and creation" : run.provider + " review"} in ${run.path}? The prompt and project context may be sent to the selected provider and usage may incur charges.\n\n${run.prompt}`,
      )
    )
      return;
    try {
      await send("/" + run.id + "/" + action, { confirm: true });
    } catch (err) {
      setError(err instanceof Error ? err.message : "Decision failed.");
    }
  }
  if (mode === "loading") return <p>Connessione al mini PC…</p>;
  if (mode === "offline")
    return (
      <button className="mt-4" onClick={() => window.location.reload()}>
        Riprova la connessione
      </button>
    );
  const button = "py-2 text-emerald-300 disabled:opacity-40";
  if (mode === "locked")
    return (
      <form onSubmit={unlock} className="mt-6">
        <label>
          Chiave di accesso locale
          <input
            type="password"
            autoComplete="off"
            name="token"
            required
            className="block w-full rounded-lg bg-black p-3"
          />
        </label>
        <button disabled={busy} className={button}>
          Accedi
        </button>
        {error && <p role="alert">{error}</p>}
      </form>
    );
  function switchView() {
    setSimple((value) => !value);
    setError("");
    window.scrollTo(0, 0);
  }
  function lock() {
    setToken("");
    setMode("locked");
    setList([]);
    setError("");
    setLog(null);
    setSimple(true);
  }
  if (simple && stats)
    return (
      <>
        {error && (
          <p role="alert" className="text-amber-300">
            Connessione interrotta. Verifica Tailscale e ricarica.
          </p>
        )}
        <Simple
          mobile={mobile}
          runs={list}
          providers={stats.providers}
          changes={stats.changes}
          refresh={async () => setList(await runs())}
          advanced={switchView}
          exit={lock}
        />
      </>
    );
  return (
    <>
      <button className="min-h-11 text-emerald-300" onClick={switchView}>
        ← Vista semplice
      </button>
      <section id="queue" className="mt-8 text-sm">
        <div className="flex items-center justify-between">
          <h2 className="text-xl font-semibold">Run queue</h2>
          {!mobile && (
            <button className={button} disabled={busy} onClick={lock}>
              Lock
            </button>
          )}
        </div>
        {stats && (
          <>
            <dl className="grid grid-cols-2 gap-3 my-4 sm:grid-cols-4">
              {[
                ["Running", stats.active + " / " + stats.workers],
                ["Queued", stats.queued],
                ["Server RAM", (stats.server_kib / 1024).toFixed(1) + " MiB"],
                [
                  "RAM available",
                  (stats.available_kib / 1048576).toFixed(1) + " GiB",
                ],
              ].map(([label, value]) => (
                <div key={label} className="rounded-xl bg-[#192125] p-3">
                  <dt className="text-xs text-slate-400">{label}</dt>
                  <dd className="mt-1 text-lg font-semibold">{value}</dd>
                </div>
              ))}
            </dl>
            <p className="text-xs text-slate-400">
              Load (1 min) {stats.load} · Database{" "}
              {(stats.db_bytes / 1048576).toFixed(2)} MiB · {stats.finished}{" "}
              finished · Timeout {stats.timeout}s
            </p>
            <div className="mt-4 flex flex-wrap gap-4">
              <label>
                Mode
                <select
                  className="ml-2 rounded-lg bg-[#192125] p-2"
                  value={policy}
                  onChange={(event) => {
                    setPolicy(event.target.value);
                    setKind("review");
                  }}
                >
                  <option value="manual">Manual</option>
                  {!!stats.providers.length && (
                    <option value="assisted">Assisted</option>
                  )}
                  {stats.autonomous && stats.providers.length > 0 && (
                    <option value="autonomous">Autonomous</option>
                  )}
                </select>
              </label>
              {policy !== "manual" && (
                <label>
                  Provider
                  <select
                    className="ml-2 rounded-lg bg-[#192125] p-2"
                    disabled={kind === "change"}
                    value={provider}
                    onChange={(event) => setProvider(event.target.value)}
                  >
                    {stats.providers.map((p) => (
                      <option key={p} value={p}>
                        {p === "codex" ? "Codex" : "GitHub Copilot"}
                      </option>
                    ))}
                  </select>
                </label>
              )}
              {policy === "assisted" && (
                <label>
                  Workflow
                  <select
                    className="ml-2 rounded-lg bg-[#192125] p-2"
                    value={kind}
                    onChange={(event) => {
                      setKind(event.target.value);
                      if (event.target.value === "change") setProvider("codex");
                    }}
                  >
                    <option value="review">Review</option>
                    <option value="plan">Plan ordered tasks</option>
                    {stats.changes && (
                      <option value="change">
                        Codex patch + Copilot review
                      </option>
                    )}
                  </select>
                </label>
              )}
              {policy !== "manual" && (
                <label>
                  After run
                  <select
                    className="ml-2 rounded-lg bg-[#192125] p-2"
                    value={depends}
                    onChange={(event) => setDepends(event.target.value)}
                  >
                    <option value="">None</option>
                    {list
                      .filter((r) =>
                        ["pending", "queued", "running", "succeeded"].includes(
                          r.state,
                        ),
                      )
                      .map((r) => (
                        <option key={r.id} value={r.id}>
                          #{r.id} · Task {r.task_id}
                        </option>
                      ))}
                  </select>
                </label>
              )}
            </div>
            <p className="mt-3 text-slate-400">
              {policy === "manual"
                ? "Task tracking only. Existing runs continue."
                : policy === "assisted"
                  ? "Review each request in the queue before approval."
                  : "Confirm a single task to queue it immediately. Runs cannot edit files through the configured tools."}
            </p>
          </>
        )}
        {error && (
          <p role="alert" className="text-amber-300">
            {error}
          </p>
        )}
        {policy !== "manual" && !list.length && (
          <p className="mt-3">Request a review from a saved task.</p>
        )}
        <Delivery
          revision={list.map((r) => r.id + r.state).join(",")}
          pending={list.filter((r) => r.state === "pending").length}
        />
        {list.map((run) => (
          <article
            key={run.id}
            className="mt-3 rounded-xl bg-[#192125] p-4 wrap-anywhere"
          >
            <div className="flex flex-wrap justify-between gap-2">
              <strong>
                #{run.id} · Task {run.task_id} · {run.provider} · {run.mode} ·{" "}
                {run.kind}
                {run.depends_on && " after #" + run.depends_on}
              </strong>
              <span className="text-emerald-300">{run.state}</span>
            </div>
            <p className="text-slate-400">
              {run.created_at} UTC · {run.path}
            </p>
            <details open={run.state === "pending"}>
              <summary className="cursor-pointer py-2">Review prompt</summary>
              <pre className="max-h-60 overflow-auto whitespace-pre-wrap">
                {run.prompt}
              </pre>
            </details>
            {run.started_at && run.finished_at && (
              <p>
                Duration{" "}
                {(Date.parse(run.finished_at + "Z") -
                  Date.parse(run.started_at + "Z")) /
                  1000}
                s
              </p>
            )}
            {run.usage_json && (
              <details>
                <summary>Reported usage</summary>
                <pre className="whitespace-pre-wrap break-all">
                  {JSON.stringify(JSON.parse(run.usage_json), null, 2)}
                </pre>
              </details>
            )}
            {run.detail && <p>{run.detail}</p>}
            {run.exit_code !== null && <p>Exit code {run.exit_code}</p>}
            <div className="flex flex-wrap gap-4">
              {(run.state === "pending"
                ? ["approve", "reject"]
                : ["running", "queued"].includes(run.state)
                  ? ["cancel"]
                  : []
              ).map((action) => (
                <button
                  key={action}
                  disabled={busy}
                  className={button + " capitalize"}
                  onClick={() => decide(run, action)}
                >
                  {action}
                </button>
              ))}
              <button
                className={button}
                onClick={() => setLog(log === run.id ? null : run.id)}
              >
                {log === run.id ? "Hide logs" : "View logs"}
              </button>
            </div>
            {log === run.id && <Logs id={run.id} />}
          </article>
        ))}
      </section>
      <RequestRun.Provider
        value={
          policy === "manual"
            ? null
            : async (task, path) => {
                const prompt = task.title + "\n\n" + task.description;
                const auto = policy === "autonomous";
                if (
                  auto &&
                  !window.confirm(
                    `Approve this one ${provider} review in ${path} and queue immediately? Project context may be shared and usage may incur charges.\n\n${prompt}`,
                  )
                )
                  return;
                await send("", {
                  task_id: task.id,
                  kind,
                  depends_on: depends ? Number(depends) : null,
                  provider,
                  mode: policy,
                  ...(auto
                    ? { approved_prompt: prompt, approved_path: path }
                    : {}),
                });
                document.getElementById("queue")?.scrollIntoView?.();
              }
        }
      >
        {children}
      </RequestRun.Provider>
    </>
  );
}
