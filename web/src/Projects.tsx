import { api } from "./api";
import Tasks, { type TaskCounts } from "./Tasks";
import { useEffect, useState, type FormEvent } from "react";

type Project = {
  id: number;
  name: string;
  path: string;
  available: boolean;
  task_counts: TaskCounts;
};

type GitInfo = {
  repository: boolean;
  branch: string;
  commit: string;
  changed: number;
};
function Repository({ id }: { id: number }) {
  const [git, setGit] = useState<GitInfo>();
  const [message, setMessage] = useState("");
  async function inspect() {
    setMessage("Checking…");
    setGit(undefined);
    try {
      const res = await api("/api/projects/" + id + "/git", {
        signal: AbortSignal.timeout(10000),
      });
      if (res.status === 403) {
        setMessage("Directory unavailable or outside the allowed root.");
        return;
      }
      if (!res.ok) throw new Error();
      setGit(await res.json());
      setMessage("");
    } catch {
      setMessage("Unable to read Git status.");
    }
  }
  return (
    <div className="mt-2 text-sm">
      <button
        className="py-2 text-emerald-300"
        disabled={message === "Checking…"}
        onClick={inspect}
      >
        Check Git
      </button>
      <span className="ml-3 text-slate-300" aria-live="polite">
        {message}
        {git &&
          (git.repository
            ? `${git.branch} · ${git.commit?.slice(0, 9)} · ${git.changed ? git.changed + " changed entries" : "Clean"}`
            : "No Git repository here")}
      </span>
    </div>
  );
}

export default function Projects() {
  const [projects, setProjects] = useState<Project[]>([]);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState("");
  const [failed, setFailed] = useState(false);

  const [editing, setEditing] = useState<number | null>(null);
  async function load() {
    setEditing(null);
    setError("");
    setLoading(true);
    try {
      const response = await api("/api/projects", {
        signal: AbortSignal.timeout(5000),
      });
      if (!response.ok) throw new Error();
      setProjects(await response.json());
      setFailed(false);
    } catch {
      setFailed(true);
    } finally {
      setLoading(false);
    }
  }
  useEffect(() => {
    void load();
  }, []);

  async function save(
    method: "POST" | "PATCH" | "DELETE",
    data: object,
    id?: number,
    form?: HTMLFormElement,
  ) {
    setSaving(true);
    setError("");
    try {
      const response = await api(
        id === undefined ? "/api/projects" : "/api/projects/" + id,
        {
          method,
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify(data),
          signal: AbortSignal.timeout(10000),
        },
      );
      if (!response.ok) {
        setError(
          [400, 404, 409].includes(response.status)
            ? await response.text()
            : "Unable to save changes. Refresh and retry.",
        );
        return;
      }
      form?.reset();
      await load();
    } catch {
      setError(
        "Change could not be confirmed. Refresh the list before trying again.",
      );
    } finally {
      setSaving(false);
    }
  }

  function submit(event: FormEvent<HTMLFormElement>, project?: Project) {
    event.preventDefault();
    const form = event.currentTarget;
    const data = Object.fromEntries(new FormData(form));
    if (project) {
      if (data.path === project.path) delete data.path;
      if (data.name === project.name) delete data.name;
      if (!Object.keys(data).length) {
        setEditing(null);
        setError("");
        return;
      }
      void save("PATCH", data, project.id);
    } else void save("POST", data, undefined, form);
  }

  function unregister({ id, name, path }: Project) {
    if (
      window.confirm(
        `Remove “${name}” from the registry?\n${path}\nAll saved tasks for this project will be permanently deleted. The directory and its files will remain untouched.`,
      )
    ) {
      void save(
        "DELETE",
        { name, path, confirm: true, delete_tasks: true },
        id,
      );
    }
  }

  const field =
    "mt-2 block w-full rounded-lg border border-white/15 bg-[#101518] px-3 py-2 text-base text-white focus:outline-emerald-300";
  return (
    <section className="mt-9">
      <div className="flex items-center justify-between mb-4">
        <h2 className="text-xl font-semibold">Local projects</h2>
        <button
          type="button"
          className="text-sm text-emerald-300 disabled:opacity-50"
          disabled={saving || loading}
          onClick={load}
        >
          Refresh
        </button>
      </div>
      <form
        onSubmit={(event) => submit(event)}
        className="rounded-2xl border border-white/10 bg-[#192125] p-5"
      >
        <fieldset
          disabled={loading || failed || saving || editing !== null}
          className="grid gap-4 sm:grid-cols-[1fr_1.5fr] text-sm text-slate-300"
        >
          <label>
            Project name
            <input
              className={field}
              name="name"
              required
              placeholder="My project"
            />
          </label>
          <label>
            Directory on this server
            <input
              className={field}
              name="path"
              required
              placeholder="/home/user/project"
              spellCheck={false}
            />
          </label>
          <button className="rounded-lg bg-emerald-300 py-2.5 px-4 font-semibold text-slate-950 disabled:opacity-50 sm:col-span-2 sm:justify-self-start">
            {saving ? "Registering…" : "Register project"}
          </button>
        </fieldset>
      </form>
      {error && (
        <p role="alert" className="mt-3 text-amber-300">
          {error}
        </p>
      )}
      <div className="mt-4 text-slate-400" aria-live="polite">
        {loading ? (
          "Loading projects…"
        ) : failed ? (
          "Unable to load projects. Use Refresh to retry."
        ) : projects.length === 0 ? (
          "No projects registered yet."
        ) : (
          <ul className="divide-y divide-white/10">
            {projects.map((project) => (
              <li className="py-4 wrap-anywhere" key={project.id}>
                {editing === project.id ? (
                  <form onSubmit={(event) => submit(event, project)}>
                    <fieldset disabled={saving} className="space-y-4 text-sm">
                      <label className="block">
                        Project name
                        <input
                          className={field}
                          name="name"
                          required
                          defaultValue={project.name}
                        />
                      </label>
                      <label className="block">
                        Directory on this server
                        <input
                          className={field}
                          name="path"
                          required
                          spellCheck={false}
                          defaultValue={project.path}
                        />
                      </label>
                      <p>
                        Changing this path only updates the registry. Files stay
                        where they are.
                      </p>
                      <button className="rounded-lg bg-emerald-300 px-4 py-2 font-semibold text-slate-950">
                        Save changes
                      </button>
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
                    </fieldset>
                  </form>
                ) : (
                  <div className="flex flex-col gap-2 sm:flex-row sm:items-center sm:justify-between">
                    <div className="min-w-0">
                      <h3 className="font-medium text-white">{project.name}</h3>
                      <code className="text-sm">{project.path}</code>
                      <p
                        className={
                          project.available
                            ? "text-sm text-emerald-300"
                            : "text-sm text-amber-300"
                        }
                      >
                        {project.available
                          ? "Directory available"
                          : "Directory unavailable or redirected. Check the path."}
                      </p>
                    </div>
                    <div className="flex shrink-0 gap-5 text-sm">
                      <button
                        className="py-2 text-white disabled:opacity-50"
                        disabled={saving || editing !== null}
                        onClick={() => {
                          setEditing(project.id);
                          setError("");
                        }}
                      >
                        Edit
                      </button>
                      <button
                        className="py-2 text-rose-300 disabled:opacity-50"
                        disabled={saving || editing !== null}
                        onClick={() => unregister(project)}
                      >
                        Unregister
                      </button>
                    </div>
                  </div>
                )}
                {editing !== project.id && (
                  <>
                    {" "}
                    <Repository id={project.id} />
                    <Tasks
                      path={project.path}
                      projectId={project.id}
                      counts={project.task_counts}
                      onCounts={(counts) =>
                        setProjects((current) =>
                          current.map((row) =>
                            row.id === project.id
                              ? { ...row, task_counts: counts }
                              : row,
                          ),
                        )
                      }
                    />
                  </>
                )}
              </li>
            ))}
          </ul>
        )}
      </div>
    </section>
  );
}
