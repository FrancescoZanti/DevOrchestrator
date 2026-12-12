//! Optional private ingress. The ordinary HTTP port never trusts proxy headers.
use axum::{
    Router,
    extract::{Request, State},
    http::{StatusCode, header},
    middleware::{self, Next},
    response::Response,
    serve::Listener,
};
use std::{fs, io, net::SocketAddr, path::PathBuf};
use tokio::net::{TcpListener, TcpStream, UnixStream};

#[derive(Clone)]
pub struct Owner;

#[derive(Clone)]
struct Identity {
    host: String,
    login: String,
}

fn matches(req: &Request, identity: &Identity) -> bool {
    let single = |name: &str, expected: &str| {
        let mut values = req.headers().get_all(name).iter();
        values
            .next()
            .is_some_and(|v| v.as_bytes() == expected.as_bytes())
            && values.next().is_none()
    };
    single("host", &identity.host)
        && single("tailscale-user-login", &identity.login)
        && (!req.headers().contains_key(header::ORIGIN)
            || single("origin", &format!("https://{}", identity.host)))
        && (req.method() == axum::http::Method::GET || single("x-devorchestrator", "dashboard"))
}

async fn owner(
    State(identity): State<Identity>,
    mut request: Request,
    next: Next,
) -> Result<Response, StatusCode> {
    if !matches(&request, &identity) {
        return Err(StatusCode::FORBIDDEN);
    }
    request.extensions_mut().insert(Owner);
    Ok(next.run(request).await)
}

// The user-mode daemon cannot proxy to a Unix socket. Verify its end of
// each TCP connection against the PID behind its private control socket.
struct PrivateListener {
    inner: TcpListener,
    socket: PathBuf,
}
fn holds_connection(pid: i32, client: u16, server: u16) -> bool {
    let Ok(table) = fs::read_to_string("/proc/net/tcp") else {
        return false;
    };
    let client = format!("0100007F:{client:04X}");
    let server = format!("0100007F:{server:04X}");
    let Some(inode) = table.lines().find_map(|line| {
        let mut fields = line.split_whitespace().skip(1);
        if fields.next()? != client || fields.next()? != server || fields.next()? != "01" {
            return None;
        }
        fields.nth(5)
    }) else {
        return false;
    };
    let target = PathBuf::from(format!("socket:[{inode}]"));
    let Ok(entries) = fs::read_dir(format!("/proc/{pid}/fd")) else {
        return false;
    };
    entries
        .flatten()
        .any(|entry| fs::read_link(entry.path()).is_ok_and(|link| link == target))
}

impl Listener for PrivateListener {
    type Io = TcpStream;
    type Addr = SocketAddr;
    async fn accept(&mut self) -> (TcpStream, SocketAddr) {
        loop {
            let (stream, peer) = Listener::accept(&mut self.inner).await;
            let Ok(control) = UnixStream::connect(&self.socket).await else {
                continue;
            };
            let Some(pid) = control.peer_cred().ok().and_then(|cred| cred.pid()) else {
                continue;
            };
            let Ok(local) = stream.local_addr() else {
                continue;
            };
            if peer.ip().is_loopback()
                && tokio::task::spawn_blocking(move || {
                    holds_connection(pid, peer.port(), local.port())
                })
                .await
                .unwrap_or(false)
            {
                return (stream, peer);
            }
        }
    }
    fn local_addr(&self) -> io::Result<SocketAddr> {
        self.inner.local_addr()
    }
}

pub async fn start(router: Router) -> io::Result<()> {
    let Ok(host) = std::env::var("DEVORCH_TS_HOST") else {
        return Ok(());
    };
    let login = std::env::var("DEVORCH_TS_LOGIN").unwrap_or_default();
    if login.is_empty() || !host.ends_with(".ts.net") {
        return Err(io::Error::other("Invalid Tailscale identity"));
    }
    let socket = PathBuf::from(std::env::var_os("HOME").ok_or(io::Error::other("Missing home"))?)
        .join(".local/share/devorchestrator-net/tailscaled.sock");
    let inner = TcpListener::bind("127.0.0.1:38271").await?;
    let private = router.layer(middleware::from_fn_with_state(
        Identity { host, login },
        owner,
    ));
    tokio::spawn(async move {
        if let Err(error) = axum::serve(PrivateListener { inner, socket }, private).await {
            tracing::error!(%error,"Mobile access stopped")
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn require_owner_host_and_safe_origin() {
        let identity = Identity {
            host: "demo.test.ts.net".into(),
            login: "me@example.org".into(),
        };
        let mut req = Request::post("/api/runs")
            .header("host", &identity.host)
            .header("tailscale-user-login", &identity.login)
            .body(axum::body::Body::empty())
            .unwrap();
        assert!(!matches(&req, &identity));
        req.headers_mut()
            .insert("x-devorchestrator", "dashboard".parse().unwrap());
        assert!(matches(&req, &identity));
        req.headers_mut()
            .insert("origin", "https://other.invalid".parse().unwrap());
        assert!(!matches(&req, &identity));
        req.headers_mut().remove("origin");
        req.headers_mut().insert(
            "tailscale-user-login",
            "another@example.org".parse().unwrap(),
        );
        assert!(!matches(&req, &identity));
    }
    #[tokio::test]
    async fn checks_socket_owner() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let client = TcpStream::connect(addr).await.unwrap();
        let (_connection, peer) = listener.accept().await.unwrap();
        assert!(holds_connection(
            std::process::id() as i32,
            peer.port(),
            addr.port()
        ));
        assert!(!holds_connection(-1, peer.port(), addr.port()));
        drop(client);
    }
}
