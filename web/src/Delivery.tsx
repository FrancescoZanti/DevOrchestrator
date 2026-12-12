import { useEffect, useState } from "react";
import { api } from "./api";

type Change = {
  run_id: number;
  tree: string;
  base: string;
  path: string;
  patch: string;
  review: string;
  decision: string;
  commit_id: string | null;
};
type Bucket = {
  day: string;
  provider: string;
  state: string;
  runs: number;
  seconds: number;
};

export default function Delivery({
  revision,
  pending,
}: {
  revision: string;
  pending: number;
}) {
  const [changes, setChanges] = useState<Change[]>([]);
  const [stats, setStats] = useState<Bucket[]>([]);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [refresh, setRefresh] = useState(0);
  const [alerts, setAlerts] = useState(false);
  useEffect(() => {
    const controller = new AbortController();
    async function load() {
      const responses = await Promise.all(
        ["changes", "history"].map((path) =>
          api("/api/" + path, { signal: controller.signal }),
        ),
      );
      if (responses.some((res) => !res.ok)) throw new Error();
      const [rows, buckets] = await Promise.all(
        responses.map((res) => res.json()),
      );
      setChanges(rows);
      setStats(buckets);
    }
    load().catch(() => {
      if (!controller.signal.aborted)
        setError("Unable to refresh proposals and history.");
    });
    return () => controller.abort();
  }, [revision, refresh]);
  const waiting =
    changes.filter((c) => c.decision === "pending").length + pending;
  useEffect(() => {
    if (!alerts || !waiting) return;
    const title = waiting + " pending approvals";
    document.title = title + " · DevOrchestrator";
    if (
      document.hidden &&
      "Notification" in window &&
      Notification.permission === "granted"
    ) {
      try {
        new Notification(title, { tag: "devorchestrator" });
      } catch {
        /* In-page alerts remain available on mobile. */
      }
    }
    return () => {
      document.title = "DevOrchestrator";
    };
  }, [waiting, alerts]);
  async function decide(change: Change, accept: boolean) {
    const label = accept
      ? "Commit the tested tree on local branch devorchestrator/run-" +
        change.run_id +
        "?"
      : "Reject this change?";
    if (!window.confirm(label + "\n" + change.path + "\n" + change.tree))
      return;
    setBusy(true);
    setError("");
    try {
      const res = await api("/api/changes/" + change.run_id, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ tree: change.tree, confirm: true, accept }),
      });
      if (!res.ok) throw new Error();
      setRefresh((prev) => prev + 1);
    } catch {
      setError(
        "Decision failed. Verify the repository, current branch and proposal.",
      );
    } finally {
      setBusy(false);
    }
  }
  const total = stats.reduce((n, s) => n + s.runs, 0);
  const completed = stats
    .filter((s) => s.state === "succeeded")
    .reduce((n, s) => n + s.runs, 0);
  return (
    <section className="my-4 space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-white/10 p-3">
        <span
          role="status"
          className={waiting ? "text-amber-300" : "text-slate-400"}
        >
          {waiting} pending approvals
        </span>
        <button
          className="text-emerald-300"
          onClick={async () => {
            if (
              !alerts &&
              "Notification" in window &&
              Notification.permission === "default"
            )
              await Notification.requestPermission();
            setAlerts(!alerts);
          }}
        >
          {alerts ? "Mute alerts" : "Enable alerts"}
        </button>
      </div>
      {error && <p role="alert">{error}</p>}
      {changes.map((change) => (
        <details
          key={change.run_id}
          className="rounded-xl bg-[#192125] p-4 wrap-anywhere"
        >
          <summary className="cursor-pointer">
            Change #{change.run_id} · {change.decision} · Checks passed
          </summary>
          <p className="my-2">
            {change.path} · Base {change.base.slice(0, 10)}
          </p>
          <h3 className="font-semibold">Copilot review</h3>
          <p className="whitespace-pre-wrap">{change.review}</p>
          <pre
            className="my-3 max-h-96 overflow-auto rounded bg-black p-3 text-xs"
            tabIndex={0}
          >
            {change.patch.split("\n").map((line, i) => (
              <div
                key={i}
                className={
                  line.startsWith("+")
                    ? "text-emerald-300"
                    : line.startsWith("-")
                      ? "text-rose-300"
                      : "text-slate-300"
                }
              >
                {line || " "}
              </div>
            ))}
          </pre>
          {change.decision === "pending" ? (
            <div className="flex flex-wrap gap-4">
              <button
                className="py-2 text-emerald-300"
                disabled={busy}
                onClick={() => decide(change, true)}
              >
                Approve local commit
              </button>
              <button
                className="py-2 text-rose-300"
                disabled={busy}
                onClick={() => decide(change, false)}
              >
                Reject change
              </button>
            </div>
          ) : (
            change.commit_id && (
              <code>
                devorchestrator/run-{change.run_id} · {change.commit_id}
              </code>
            )
          )}
        </details>
      ))}
      <details className="rounded-xl border border-white/10 p-3">
        <summary className="cursor-pointer">
          Last 30 days · {total} runs · {completed} succeeded
        </summary>
        <div className="max-h-60 overflow-auto">
          {stats.map((s) => (
            <div
              key={s.day + s.provider + s.state}
              className="border-t border-white/10 py-2"
            >
              <p>
                {s.day} · {s.provider} · {s.state} · {s.runs} runs · {s.seconds}
                s
              </p>
              <progress
                className="w-full accent-emerald-300"
                value={s.runs}
                max={total}
              />
            </div>
          ))}
        </div>
      </details>
    </section>
  );
}
