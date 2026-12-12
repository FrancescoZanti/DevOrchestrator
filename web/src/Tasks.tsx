import { api, RequestRun } from "./api";
import { useContext, useState, type FormEvent } from "react";

const labels = { todo: "To do", in_progress: "In progress", done: "Done" };
type Task = {
  prerequisite?: number;
  id: number;
  title: string;
  description: string;
  status: keyof typeof labels;
};

export type TaskCounts = Record<Task["status"], number>;
const filters = ["all", "todo", "in_progress", "done"] as const;

export default function Tasks({
  projectId,
  path,
  counts,
  onCounts,
}: {
  projectId: number;
  path: string;
  counts: TaskCounts;
  onCounts: (counts: TaskCounts) => void;
}) {
  const [filter, setFilter] = useState<(typeof filters)[number]>("all");
  const requestRun = useContext(RequestRun);
  const [query, setQuery] = useState("");
  const total = counts.todo + counts.in_progress + counts.done;
  const percent = total ? Math.round((counts.done * 100) / total) : 0;

  const url = "/api/projects/" + projectId + "/tasks";
  const [open, setOpen] = useState(false);
  const [items, setItems] = useState<Task[]>([]);
  const [editing, setEditing] = useState<Task | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [loaded, setLoaded] = useState(false);

  const needle = query.trim().toLowerCase();
  const visible = items.filter(
    (item) =>
      (filter === "all" || item.status === filter) &&
      (item.title.toLowerCase().includes(needle) ||
        item.description.toLowerCase().includes(needle)),
  );

  function updateItems(next: Task[]) {
    const updated = { todo: 0, in_progress: 0, done: 0 };
    for (const task of next) updated[task.status]++;
    setItems(next);
    onCounts(updated);
  }

  async function load() {
    setOpen(true);
    setBusy(true);
    setError("");
    setLoaded(false);
    try {
      const res = await api(url, { signal: AbortSignal.timeout(5000) });
      if (!res.ok) throw new Error();
      updateItems(await res.json());
      setLoaded(true);
    } catch {
      setError("Could not load tasks. Refresh and retry.");
    } finally {
      setBusy(false);
    }
  }

  async function save(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = event.currentTarget;
    const body = JSON.stringify(Object.fromEntries(new FormData(form)));
    setBusy(true);
    setError("");
    try {
      const res = await api(editing ? url + "/" + editing.id : url, {
        method: editing ? "PUT" : "POST",
        headers: { "Content-Type": "application/json" },
        body,
        signal: AbortSignal.timeout(5000),
      });
      if (!res.ok) {
        setError(
          [400, 404].includes(res.status)
            ? await res.text()
            : "Unable to save task.",
        );
        return;
      }
      const saved: Task = await res.json();
      updateItems(
        editing
          ? items.map((item) => (item.id === saved.id ? saved : item))
          : [saved, ...items],
      );
      if (!editing) setQuery("");
      if (!editing && filter !== "all" && saved.status !== filter)
        setFilter("all");
      form.reset();
      setEditing(null);
    } catch {
      setError("Save could not be confirmed. Refresh tasks before retrying.");
    } finally {
      setBusy(false);
    }
  }

  const field =
    "block mt-1 w-full rounded-lg border border-white/15 bg-[#101518] p-2 text-base text-white";
  return (
    <section className="mt-3 text-sm">
      <div className="flex items-center justify-between gap-3">
        <span aria-live="polite">
          {total ? (
            <>
              {counts.done} of {total} done · {percent}%
            </>
          ) : (
            "No tasks yet"
          )}
        </span>
        {total > 0 && (
          <progress
            className="h-2 w-1/3 rounded-full overflow-hidden accent-emerald-300"
            aria-label="Project completion"
            value={counts.done}
            max={total}
          />
        )}
      </div>
      <button
        className="py-2 text-emerald-300"
        disabled={busy}
        aria-expanded={open}
        onClick={() => {
          if (open) {
            setOpen(false);
            setEditing(null);
          } else void load();
        }}
      >
        {open ? "Hide tasks" : "Tasks"}
      </button>
      {open && (
        <div className="rounded-xl bg-[#192125] p-4">
          <div className="flex items-center justify-between">
            <h4 className="font-medium text-white">Manual tasks</h4>
            <button
              disabled={busy}
              className="py-2 text-emerald-300"
              onClick={() => {
                setEditing(null);
                void load();
              }}
            >
              Refresh tasks
            </button>
          </div>
          {error && (
            <p role="alert" className="py-2 text-amber-300">
              {error}
            </p>
          )}
          {busy && <p role="status">Updating…</p>}
          {loaded && (
            <>
              <form key={editing?.id ?? "new"} onSubmit={save}>
                <fieldset className="space-y-3" disabled={busy}>
                  <label className="block">
                    Title
                    <input
                      className={field}
                      name="title"
                      defaultValue={editing?.title}
                      required
                    />
                  </label>
                  <label className="block">
                    Description
                    <textarea
                      className={field}
                      name="description"
                      rows={2}
                      defaultValue={editing?.description}
                    />
                  </label>
                  <label className="block">
                    Status
                    <select
                      className={field}
                      name="status"
                      defaultValue={editing?.status ?? "todo"}
                    >
                      {Object.entries(labels).map(([key, label]) => (
                        <option key={key} value={key}>
                          {label}
                        </option>
                      ))}
                    </select>
                  </label>
                  <button className="rounded-lg bg-emerald-300 px-4 py-2 font-semibold text-slate-950">
                    {editing ? "Save task" : "Add task"}
                  </button>
                  {editing && (
                    <button
                      type="button"
                      className="px-4 py-2 text-white"
                      onClick={() => {
                        setEditing(null);
                        setError("");
                      }}
                    >
                      Cancel
                    </button>
                  )}
                </fieldset>
              </form>
              <label className="block mt-5">
                Search tasks
                <input
                  type="search"
                  className={field}
                  placeholder="Title or description"
                  value={query}
                  onChange={(event) => setQuery(event.target.value)}
                />
              </label>
              <div
                role="group"
                aria-label="Filter tasks by status"
                className="mt-5 flex flex-wrap gap-2"
              >
                {filters.map((key) => (
                  <button
                    key={key}
                    type="button"
                    aria-pressed={filter === key}
                    onClick={() => setFilter(key)}
                    className="rounded-full border border-white/15 px-3 py-2 text-slate-300 aria-pressed:border-emerald-300 aria-pressed:bg-emerald-300/10 aria-pressed:text-emerald-300"
                  >
                    {key === "all" ? "All" : labels[key]} (
                    {key === "all" ? total : counts[key]})
                  </button>
                ))}
              </div>
              {total > 0 && visible.length === 0 && (
                <p role="status" className="mt-4">
                  No tasks match this search and status.
                </p>
              )}
              <ul>
                {visible.map((task) => (
                  <li
                    key={task.id}
                    className="mt-4 border-t border-white/10 pt-4"
                  >
                    <p className="text-emerald-300">{labels[task.status]}</p>
                    <h5 className="text-base font-medium text-white">
                      #{task.id} {task.title}
                      {task.prerequisite &&
                        " · After task #" + task.prerequisite}
                    </h5>
                    <p className="whitespace-pre-wrap">{task.description}</p>
                    <button
                      disabled={busy || !!editing}
                      className="py-2 text-white disabled:opacity-40"
                      onClick={() => {
                        setEditing(task);
                        setError("");
                      }}
                    >
                      Edit task
                    </button>
                    {requestRun && (
                      <button
                        className="ml-4 py-2 text-emerald-300"
                        disabled={busy || !!editing}
                        onClick={async () => {
                          setBusy(true);
                          setError("");
                          try {
                            await requestRun(task, path);
                          } catch (err) {
                            setError(
                              err instanceof Error
                                ? err.message
                                : "Request failed.",
                            );
                          } finally {
                            setBusy(false);
                          }
                        }}
                      >
                        Request workflow
                      </button>
                    )}
                  </li>
                ))}
              </ul>
            </>
          )}
        </div>
      )}
    </section>
  );
}
