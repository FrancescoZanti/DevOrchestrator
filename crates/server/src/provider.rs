use std::{
    path::{Path, PathBuf},
    process::Stdio,
};
use tokio::process::Command;

pub trait Provider: Send + Sync {
    fn name(&self) -> &'static str;
    fn binary(&self) -> &Path;
    fn arguments(&self) -> &'static [&'static str];
    fn command(&self, directory: &Path) -> Command {
        let mut cmd = Command::new(self.binary());
        cmd.env_clear().env("PATH", "/usr/bin:/bin");
        for key in ["HOME", "XDG_RUNTIME_DIR", "DBUS_SESSION_BUS_ADDRESS"] {
            if let Some(value) = std::env::var_os(key) {
                cmd.env(key, value);
            }
        }
        cmd.current_dir(directory)
            .args(self.arguments())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0)
            .kill_on_drop(true);
        cmd
    }
}

pub struct Codex(pub PathBuf);
impl Provider for Codex {
    fn name(&self) -> &'static str {
        "codex"
    }
    fn binary(&self) -> &Path {
        &self.0
    }
    fn arguments(&self) -> &'static [&'static str] {
        &[
            "exec",
            "--sandbox",
            "read-only",
            "--ephemeral",
            "--ignore-user-config",
            "--color",
            "never",
            "--json",
            "-",
        ]
    }
}

pub struct Copilot(pub PathBuf);
impl Provider for Copilot {
    fn name(&self) -> &'static str {
        "copilot"
    }
    fn binary(&self) -> &Path {
        &self.0
    }
    fn arguments(&self) -> &'static [&'static str] {
        &[
            "--no-auto-update",
            "--no-color",
            "--no-custom-instructions",
            "--no-ask-user",
            "--disable-builtin-mcps",
            "--disable-client-telemetry",
            "--sync-session=off",
            "--deny-tool=shell",
            "--deny-tool=write",
            "--available-tools=view",
            "--output-format",
            "json",
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_review_commands() {
        let providers: [Box<dyn Provider>; 2] = [
            Box::new(Codex("/usr/bin/codex".into())),
            Box::new(Copilot("/usr/bin/copilot".into())),
        ];
        for p in providers {
            let cmd = p.command(Path::new("/tmp/a b"));
            let cmd = cmd.as_std();
            assert_eq!(cmd.get_current_dir(), Some(Path::new("/tmp/a b")));
            let args = p.arguments();
            assert!(
                args.contains(&"read-only")
                    || (args.contains(&"--deny-tool=shell")
                        && args.contains(&"--deny-tool=write")
                        && args.contains(&"--available-tools=view"))
            );
            assert!(!cmd.get_envs().any(|(name, _)| name == "DEVORCH_TOKEN"));
        }
    }
}
