import Execution from "./Execution";
import Projects from "./Projects";
import { useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import "./style.css";

const colors = {
  Checking: "text-slate-300",
  Connected: "text-emerald-300",
  Disconnected: "text-amber-300",
};

function Dashboard() {
  const [status, setStatus] = useState<keyof typeof colors>("Checking");
  useEffect(() => {
    const controller = new AbortController();
    async function check() {
      try {
        const response = await fetch("/api/health", {
          cache: "no-store",
          signal: AbortSignal.any([
            controller.signal,
            AbortSignal.timeout(4000),
          ]),
        });
        setStatus(
          response.ok && (await response.json()).status === "ok"
            ? "Connected"
            : "Disconnected",
        );
      } catch {
        if (!controller.signal.aborted) setStatus("Disconnected");
      }
    }
    void check();
    const interval = window.setInterval(check, 10000);
    return () => {
      controller.abort();
      window.clearInterval(interval);
    };
  }, []);

  return (
    <div className="mx-auto max-w-3xl px-5 sm:px-10">
      <header className="flex items-center gap-3 border-b border-white/10 py-6 font-semibold">
        <svg
          aria-hidden="true"
          className="size-8 text-emerald-300"
          viewBox="0 0 32 32"
          fill="none"
          stroke="currentColor"
          strokeWidth="2"
        >
          <path d="M8 9v14m0-7h9q7 0 7-7" />
          <circle cx="8" cy="6" r="3" />
          <circle cx="8" cy="26" r="3" />
          <circle cx="24" cy="6" r="3" />
        </svg>
        DevOrchestrator
      </header>
      <main className="py-12">
        <p className="font-mono text-xs tracking-widest text-slate-400">
          LOCAL INSTANCE
        </p>
        <h1 className="mt-2 mb-7 text-3xl font-semibold tracking-tight">
          System overview
        </h1>
        <section className="rounded-2xl border border-white/10 bg-[#192125] p-6">
          <div className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
            <h2 className="font-medium">Backend connection</h2>
            <span
              role="status"
              className={`flex items-center gap-2 font-medium ${colors[status]}`}
            >
              <span className="size-2 rounded-full bg-current" />
              {status}
            </span>
          </div>
          <div className="mt-6 flex flex-wrap justify-between gap-2 border-t border-white/10 pt-4 text-sm text-slate-400">
            <code>GET /api/health</code>
            <span>Checked every 10 seconds</span>
          </div>
        </section>
        <Execution>
          <Projects />
        </Execution>
      </main>
    </div>
  );
}

createRoot(document.getElementById("root")!).render(<Dashboard />);
