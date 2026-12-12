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

const statusLabels = {
  Checking: "Verifica…",
  Connected: "Connesso",
  Disconnected: "Disconnesso",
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
      <header className="flex flex-wrap items-center gap-2 border-b border-white/10 py-4">
        <svg
          aria-hidden="true"
          className="size-6 text-emerald-300"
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
        <h1 className="font-semibold">DevOrchestrator</h1>
        <span
          role="status"
          lang="it"
          className={`ml-auto flex items-center gap-1.5 text-xs font-medium ${colors[status]}`}
        >
          <span aria-hidden="true" className="size-2 rounded-full bg-current" />
          <span className="sr-only">Mini PC: </span>
          {statusLabels[status]}
        </span>
      </header>
      <main className="py-4">
        <Execution>
          <Projects />
        </Execution>
      </main>
    </div>
  );
}

createRoot(document.getElementById("root")!).render(<Dashboard />);
