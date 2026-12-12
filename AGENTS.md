# Development constraints

- Phases 2 and 3 cover registry maintenance and directory availability. Keep directory contents untouched and require explicit confirmation before unregistering.
- Keep source and documentation in English. Use stable Rust, small modules, provider-independent models and mobile-first React. Avoid speculative abstractions.
- Keep development listeners on loopback. Never store credentials in source or commit local databases or environment files.
- Do not implement providers, process execution, authentication or orchestration in Phases 0 through 3. Never expose unauthenticated execution routes or invent provider capabilities.
- Future sensitive actions require explicit human approval. Never interpolate untrusted values into shell commands.
- Do not use sudo, install system packages without approval, configure Tailscale or systemd, create additional agents or push to GitHub. Avoid unnecessary web searches.
- Follow the checks in README.md once after implementation. Limit corrective attempts to two per issue. Stop and report unresolved blockers.
- Update docs/STATUS.md with progress and the proposed next task.
