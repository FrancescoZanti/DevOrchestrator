use std::{
    env,
    fs::{self, OpenOptions},
    io::{Read, Write},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::PathBuf,
};

pub fn token() -> Result<String, Box<dyn std::error::Error>> {
    if let Ok(value) = env::var("DEVORCH_TOKEN") {
        return Ok(value);
    }
    let directory = PathBuf::from(env::var("HOME")?).join(".config/devorchestrator");
    fs::create_dir_all(&directory)?;
    let path = directory.join("token");
    match OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&path)
    {
        Ok(mut file) => {
            let mut bytes = [0u8; 32];
            fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
            let token: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
            writeln!(file, "{token}")?;
            tracing::info!("Created local token at {}", path.display());
            Ok(token)
        }
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            let mut file = OpenOptions::new()
                .read(true)
                .custom_flags(libc::O_NOFOLLOW)
                .open(path)?;
            let meta = file.metadata()?;
            if !meta.is_file() || meta.permissions().mode() & 0o077 != 0 || meta.len() > 1024 {
                return Err("Token must be a private regular file (0600)".into());
            }
            let mut value = String::new();
            file.read_to_string(&mut value)?;
            Ok(value.trim().to_owned())
        }
        Err(e) => Err(e.into()),
    }
}
