import { useEffect, useState, type FormEvent } from "react";
import { api } from "./api";
import PhoneHelp from "./PhoneHelp";

type Project = { id: number; name: string; available: boolean };
type Run = {
  id: number;
  project_id: number;
  kind: string;
  provider: string;
  state: string;
  prompt: string;
  task_id: number;
};
const states: Record<string, string> = {
  pending: "Da confermare",
  queued: "In attesa",
  running: "In lavorazione",
  cancelling: "Interruzione in corso",
  cancelled: "Annullata",
  rejected: "Rifiutata",
  interrupted: "Interrotta",
  failed: "Da controllare",
  timed_out: "Tempo esaurito",
  succeeded: "Completata",
};
const actions = [
  {
    id: "review",
    title: "Chiedi un parere",
    hint: "Ricevi una risposta senza cambiare i file.",
  },
  {
    id: "plan",
    title: "Prepara un piano",
    hint: "Suddividi il lavoro in attività ordinate.",
  },
  {
    id: "change",
    title: "Proponi modifiche",
    hint: "Controlla la proposta prima di salvarla su un ramo separato.",
  },
];

export default function Simple({
  runs,
  providers,
  changes,
  refresh,
  advanced,
  exit,
  mobile,
}: {
  runs: Run[];
  providers: string[];
  changes: boolean;
  refresh: () => Promise<void>;
  advanced: () => void;
  exit: () => void;
  mobile: boolean;
}) {
  const [projects, setProjects] = useState<Project[]>([]);
  const [project, setProject] = useState(0);
  const [loaded, setLoaded] = useState(false);
  const [goal, setGoal] = useState("");
  const [kind, setKind] = useState("review");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [expanded, setExpanded] = useState(false);
  const [selected, setSelected] = useState<number | null>(null);
  const [answer, setAnswer] = useState("");
  const [proposals, setProposals] = useState(0);
  const revision = runs.map((r) => r.id + r.state).join(",");
  useEffect(() => {
    let active = true;
    async function load() {
      const response = await api("/api/projects", {
        signal: AbortSignal.timeout(6000),
      });
      if (!response.ok) throw new Error();
      const data: Project[] = await response.json();
      if (active) {
        setProjects(data);
        setProject(data.find((p) => p.available)?.id ?? 0);
        setLoaded(true);
      }
    }
    load().catch(() => {
      if (active)
        setError("Non riesco a caricare i progetti. Riapri la pagina.");
    });
    return () => {
      active = false;
    };
  }, []);
  useEffect(() => {
    const controller = new AbortController();
    api("/api/changes", { signal: controller.signal })
      .then(async (res) => {
        if (res.ok) {
          const data: { decision: string }[] = await res.json();
          setProposals(data.filter((c) => c.decision === "pending").length);
        }
      })
      .catch(() => {
        if (!controller.signal.aborted)
          setError("Impossibile aggiornare le proposte.");
      });
    return () => controller.abort();
  }, [revision]);
  useEffect(() => {
    if (notice)
      document
        .getElementById("request-notice")
        ?.scrollIntoView({ block: "start" });
  }, [notice]);
  const current = projects.find((p) => p.id === project);
  const provider = kind === "change" ? "codex" : providers[0];
  async function submit(event: FormEvent) {
    event.preventDefault();
    if (!current || !goal.trim() || busy) return;
    setError("");
    setNotice("");
    setBusy(true);
    let saved = false;
    try {
      const text = goal.trim();
      const title = Array.from(text.split("\n")[0]).slice(0, 90).join("");
      const task = await api("/api/projects/" + project + "/tasks", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          title,
          description: text.slice(title.length).trim(),
          status: "todo",
        }),
      });
      if (!task.ok) throw new Error();
      saved = true;
      const { id } = await task.json();
      setGoal("");
      if (!provider) {
        setNotice("Attività salvata nel progetto.");
        return;
      }
      const request = await api("/api/runs", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ task_id: id, mode: "assisted", provider, kind }),
      });
      if (!request.ok) throw new Error();
      await refresh();
      setNotice(
        "Richiesta pronta. Controllala qui sotto e scegli se avviarla.",
      );
    } catch {
      setError(
        saved
          ? "Attività salvata. Controlla la coda in Avanzate prima di riprovare."
          : "Controlla la connessione e le attività salvate prima di riprovare.",
      );
    } finally {
      setBusy(false);
    }
  }
  async function decide(run: Run, action: string) {
    const target = projects.find((p) => p.id === run.project_id);
    const who =
      run.kind === "change"
        ? "Codex e Copilot"
        : run.provider === "copilot"
          ? "GitHub Copilot"
          : "Codex";
    const what =
      run.kind === "change"
        ? "Preparare una modifica, revisionarla ed eseguire i test in isolamento"
        : run.kind === "plan"
          ? "Creare un piano di attività"
          : "Richiedere un parere";
    if (
      action === "approve" &&
      !window.confirm(
        what +
          " per " +
          (target?.name ?? "questo progetto") +
          "?\n\n" +
          run.prompt +
          "\n\nIl testo e il contesto del progetto possono essere inviati a " +
          who +
          " e consumare quota.",
      )
    )
      return;
    if (action !== "approve" && !window.confirm("Annullare questa richiesta?"))
      return;
    setBusy(true);
    setError("");
    setNotice("");
    try {
      const res = await api("/api/runs/" + run.id + "/" + action, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ confirm: true }),
      });
      if (!res.ok) throw new Error();
      await refresh();
    } catch {
      setError(
        "La richiesta potrebbe essere cambiata. Verifica lo stato in Avanzate.",
      );
    } finally {
      setBusy(false);
    }
  }
  async function showResult(id: number) {
    if (selected === id) {
      setSelected(null);
      return;
    }
    setSelected(id);
    setAnswer("Caricamento…");
    setBusy(true);
    try {
      const res = await api("/api/runs/" + id + "/events", {
        signal: AbortSignal.timeout(10000),
      });
      if (!res.ok) throw new Error();
      let output = "";
      for (const line of (await res.text()).split("\n")) {
        if (!line.startsWith("data: {")) continue;
        const row = JSON.parse(line.slice(5));
        if (row.channel === "stdout") output += row.content;
      }
      let result = "";
      for (const line of output.split("\n")) {
        try {
          const item = JSON.parse(line);
          if (
            item.type === "assistant.message" &&
            typeof item.data?.content === "string"
          )
            result = item.data.content;
          if (
            item.type === "item.completed" &&
            item.item?.type === "agent_message"
          )
            result = item.item.text;
        } catch {
          continue;
        }
      }
      setAnswer(result || "Apri Avanzate per consultare i dettagli.");
    } catch {
      setAnswer("Risposta non disponibile. Riprova tra poco.");
    } finally {
      setBusy(false);
    }
  }
  const activeStates = ["pending", "running", "queued", "cancelling"];
  const recent = runs.filter((r) => !activeStates.includes(r.state));
  const visible = [
    ...runs.filter((r) => activeStates.includes(r.state)),
    ...recent.slice(0, expanded ? recent.length : 3),
  ];
  const primary =
    "min-h-11 rounded-xl bg-emerald-300 px-4 font-semibold text-slate-950 disabled:opacity-40";
  return (
    <section lang="it" className="space-y-5 pb-10">
      <div className="flex items-center justify-between gap-2 text-sm">
        <span className="text-slate-400">
          {mobile ? "Accesso privato · Tailscale" : "Accesso locale"}
        </span>
        <button className="min-h-11 text-emerald-300" onClick={advanced}>
          Avanzate →
        </button>
      </div>
      {proposals > 0 && (
        <button
          onClick={advanced}
          className="w-full rounded-xl border border-amber-300/40 p-4 text-left text-amber-200"
        >
          Modifiche da approvare ({proposals}) · Esamina →
        </button>
      )}
      {mobile && <PhoneHelp />}
      <h2 className="text-2xl font-semibold">Cosa vuoi fare?</h2>
      {!loaded ? (
        <p>Carico i progetti…</p>
      ) : !projects.length ? (
        <button className={primary} onClick={advanced}>
          Aggiungi il primo progetto
        </button>
      ) : (
        <form onSubmit={submit}>
          <fieldset disabled={busy} className="space-y-4">
            <label className="block text-sm text-slate-300">
              Progetto
              <select
                value={project}
                onChange={(event) => setProject(Number(event.target.value))}
                className="mt-1 block w-full rounded-xl bg-[#1c262b] p-3 text-base text-white"
              >
                {!current && (
                  <option value={0}>Nessun progetto disponibile</option>
                )}
                {projects.map((p) => (
                  <option disabled={!p.available} key={p.id} value={p.id}>
                    {p.name}
                    {!p.available ? " · Non disponibile" : ""}
                  </option>
                ))}
              </select>
            </label>
            <label className="block text-sm text-slate-300">
              Descrivi la tua idea
              <textarea
                className="mt-1 block w-full rounded-xl border border-white/15 bg-[#192125] p-3 text-base text-white"
                placeholder="Es. Come posso rendere più leggibile il menu?"
                rows={3}
                value={goal}
                onChange={(event) => setGoal(event.target.value)}
                required
                maxLength={3800}
              />
            </label>
            {providers.length > 0 && (
              <div
                role="group"
                aria-label="Tipo di aiuto"
                className="grid gap-2 sm:grid-cols-3"
              >
                {actions
                  .filter((a) => a.id !== "change" || changes)
                  .map((a) => (
                    <button
                      type="button"
                      className="rounded-xl border border-white/15 p-3 text-left aria-pressed:border-emerald-300 aria-pressed:bg-emerald-300/5"
                      aria-pressed={kind === a.id}
                      onClick={() => setKind(a.id)}
                      key={a.id}
                    >
                      <span className="block font-medium">{a.title}</span>
                      <span className="text-sm text-slate-400">{a.hint}</span>
                    </button>
                  ))}
              </div>
            )}
            <button
              type="submit"
              className={primary + " w-full"}
              disabled={!goal.trim() || !current?.available}
            >
              {busy
                ? "Attendi…"
                : provider
                  ? "Prepara richiesta"
                  : "Salva attività"}
            </button>
            {provider && (
              <p className="text-center text-sm text-slate-400">
                Il lavoro partirà solo dopo la tua conferma.
              </p>
            )}
          </fieldset>
        </form>
      )}
      {error && (
        <p role="alert" className="text-amber-300">
          {error}
        </p>
      )}
      {notice && (
        <p id="request-notice" role="status" className="text-emerald-300">
          {notice}
        </p>
      )}
      <h2 className="text-lg font-semibold">Le tue richieste</h2>
      {!visible.length && (
        <p className="text-sm text-slate-400">
          Qui vedrai i progressi e le risposte.
        </p>
      )}
      {visible.map((r) => (
        <article
          key={r.id}
          className="space-y-2 rounded-xl bg-[#192125] p-4 wrap-anywhere"
        >
          <div className="flex flex-wrap justify-between gap-2 text-sm">
            <span className="text-slate-400">
              {projects.find((p) => p.id === r.project_id)?.name ?? "Progetto"}{" "}
              · #{r.id}
            </span>
            <strong
              className={
                r.state === "pending" ? "text-amber-300" : "text-emerald-300"
              }
            >
              {states[r.state] ?? r.state}
            </strong>
          </div>
          <p className="whitespace-pre-wrap max-h-44 overflow-auto">
            {r.prompt.trim()}
          </p>
          {r.state === "pending" && (
            <div className="flex gap-4">
              <button
                className={primary}
                disabled={busy}
                onClick={() => decide(r, "approve")}
              >
                Conferma e avvia
              </button>
              <button disabled={busy} onClick={() => decide(r, "reject")}>
                Annulla
              </button>
            </div>
          )}
          {["queued", "running"].includes(r.state) && (
            <button
              className="min-h-11 text-rose-300"
              disabled={busy}
              onClick={() => decide(r, "cancel")}
            >
              Interrompi
            </button>
          )}
          {r.state === "succeeded" &&
            (r.kind === "review" ? (
              <button
                className="min-h-11 text-emerald-300"
                disabled={busy}
                onClick={() => showResult(r.id)}
              >
                {selected === r.id ? "Nascondi risposta" : "Leggi risposta"}
              </button>
            ) : (
              <button className="min-h-11 text-emerald-300" onClick={advanced}>
                {r.kind === "plan" ? "Vedi attività" : "Esamina modifiche"} →
              </button>
            ))}
          {selected === r.id && <p className="whitespace-pre-wrap">{answer}</p>}
        </article>
      ))}
      {recent.length > 3 && (
        <button
          className="text-emerald-300"
          onClick={() => setExpanded(!expanded)}
        >
          {expanded ? "Mostra meno" : "Mostra precedenti"}
        </button>
      )}
      {!mobile && (
        <button className="min-h-11 text-slate-300" onClick={exit}>
          Blocca dashboard
        </button>
      )}
    </section>
  );
}
