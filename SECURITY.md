# Security

Run DevOrchestrator as a dedicated, unprivileged user on a trusted Linux host. Restrict its project root to repositories you control. The local access token grants full operator privileges. Do not expose the HTTP listener to a network or forward it to other users.

The project root is a launch restriction. It cannot isolate untrusted repositories, Git filters, provider configuration, plugins or other processes running under the same account. Read-only model policies are not an OS security boundary. Only use trusted local images for checks. Treat generated code, diffs and model reviews as untrusted. Check every patch before approving it, including CI changes. Do not put credentials in the project tree, prompts, attachments, logs or bug reports.

Backups and the database contain plaintext project data. Protect them and rotate access after suspected disclosure. See [operations](deploy/README.md).

Report suspected vulnerabilities privately to the repository owner. Use GitHub private vulnerability reporting when available. Do not open a public issue with details of an unpatched vulnerability or sensitive data.
