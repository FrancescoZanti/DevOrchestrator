import { createContext } from "react";

// Memory only. Reloading the page locks the execution dashboard.
let token = "";
export function setToken(value: string) {
  token = value;
}
export function api(url: string, options: RequestInit = {}) {
  const headers = new Headers(options.headers);
  headers.set("X-DevOrchestrator", "dashboard");
  if (token) headers.set("Authorization", "Bearer " + token);
  return fetch(url, {
    ...options,
    headers,
    redirect: "error",
    cache: "no-store",
  });
}
export const RequestRun = createContext<
  | ((
      task: { id: number; title: string; description: string },
      path: string,
    ) => Promise<void>)
  | null
>(null);
