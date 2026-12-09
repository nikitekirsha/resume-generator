//! The connection file `.agent-server.json`: how the stdio bridge finds the running app.

use std::fmt::Write as _;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use rand::Rng;
use serde::{Deserialize, Serialize};

/// The file's name inside the folder the app and the bridge agree on.
pub const FILE_NAME: &str = ".agent-server.json";

/// Version of the handshake: the token line followed by newline-delimited JSON-RPC.
pub const PROTOCOL_VERSION: u32 = 1;

/// What the app tells the bridge: where to connect and the secret to start with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectionInfo {
    /// Version of the handshake.
    pub protocol_version: u32,
    /// The port on 127.0.0.1.
    pub port: u16,
    /// 256 random bits in hex; a connection must send it as its first line.
    pub token: String,
    /// The app's process id.
    pub pid: u32,
}

impl ConnectionInfo {
    /// Info for a server on `port` with a fresh random token.
    pub fn new(port: u16) -> Self {
        Self {
            protocol_version: PROTOCOL_VERSION,
            port,
            token: new_token(),
            pid: std::process::id(),
        }
    }
}

/// 256 bits from the operating system's random generator, in hex.
pub fn new_token() -> String {
    let mut bytes = [0_u8; 32];
    rand::rng().fill_bytes(&mut bytes);
    bytes.iter().fold(String::new(), |mut hex, byte| {
        let _ = write!(hex, "{byte:02x}");
        hex
    })
}

/// Where the file lives in `folder`.
pub fn path_in(folder: &Path) -> PathBuf {
    folder.join(FILE_NAME)
}

/// Writes the file with owner-only permissions (0600 on Unix; elsewhere the folder's own
/// permissions apply, which is the user's profile). The file appears whole or not at all.
pub fn write(folder: &Path, info: &ConnectionInfo) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    let target = path_in(folder);
    let temporary = folder.join(format!("{FILE_NAME}.tmp"));
    let mut json = serde_json::to_string_pretty(info).map_err(io::Error::other)?;
    json.push('\n');
    // A leftover temporary file would keep its old permissions: start from a new one.
    let _ = fs::remove_file(&temporary);
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&temporary)?;
    file.write_all(json.as_bytes())?;
    file.sync_all()?;
    drop(file);
    fs::rename(&temporary, &target)
}

/// Removes the file when it still holds `token`: another copy of the app that started its own
/// server since keeps its file. A missing file is not an error.
pub fn remove(folder: &Path, token: &str) {
    if read(folder).is_ok_and(|info| info.token == token) {
        let _ = fs::remove_file(path_in(folder));
    }
}

/// Why the file could not be used.
#[derive(Debug, thiserror::Error)]
pub enum ReadError {
    /// There is no file: the app is not running or its agent server is off.
    #[error("there is no connection file")]
    Missing,
    /// The file is not what this version of the bridge understands.
    #[error("the connection file cannot be read: {0}")]
    Unreadable(String),
}

/// Reads the file in `folder`.
pub fn read(folder: &Path) -> Result<ConnectionInfo, ReadError> {
    let bytes = match fs::read(path_in(folder)) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Err(ReadError::Missing),
        Err(error) => return Err(ReadError::Unreadable(error.to_string())),
    };
    let info: ConnectionInfo =
        serde_json::from_slice(&bytes).map_err(|error| ReadError::Unreadable(error.to_string()))?;
    if info.protocol_version != PROTOCOL_VERSION {
        return Err(ReadError::Unreadable(format!(
            "protocol version {} is not supported",
            info.protocol_version
        )));
    }
    Ok(info)
}
