//! The stdio bridge: what `resume-generator mcp` does. It connects to the running app, sends the
//! token and copies standard input to the socket and the socket to standard output until either
//! side closes.

use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpStream};
use std::path::Path;

use crate::connection::{self, ReadError};

/// What the bridge says when there is nothing to connect to.
pub const NOT_RUNNING: &str = "Resume Generator is not running or its agent server is off. Turn it on in Settings \u{2192} Agents.";

/// Why the bridge could not connect; the message is the one line the person sees.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct ConnectError(pub String);

/// Why the bridge ended without the agent closing it; the message is the one line the agent's
/// log shows.
#[derive(Debug, thiserror::Error)]
pub enum BridgeError {
    /// There is no app to connect to.
    #[error(transparent)]
    Connect(#[from] ConnectError),
    /// The connection broke while it was in use.
    #[error("The connection to Resume Generator was lost: {0}")]
    Lost(#[from] io::Error),
}

/// The bridge: connects to the app whose connection file is in `folder`, then relays `input`
/// and `output` until either side closes.
pub fn run(
    folder: &Path,
    input: impl Read + Send + 'static,
    output: impl Write,
) -> Result<(), BridgeError> {
    let stream = connect(folder)?;
    relay(&stream, input, output)?;
    Ok(())
}

/// Connects to the app whose connection file is in `folder` and sends the token.
pub fn connect(folder: &Path) -> Result<TcpStream, ConnectError> {
    let info = match connection::read(folder) {
        Ok(info) => info,
        Err(ReadError::Missing) => return Err(ConnectError(NOT_RUNNING.to_owned())),
        Err(ReadError::Unreadable(reason)) => {
            return Err(ConnectError(format!(
                "Resume Generator's agent server file cannot be used ({reason}). Turn the agent server off and on again in Settings \u{2192} Agents."
            )));
        }
    };
    let mut stream = TcpStream::connect(("127.0.0.1", info.port))
        .map_err(|_| ConnectError(NOT_RUNNING.to_owned()))?;
    stream
        .write_all(format!("{}\n", info.token).as_bytes())
        .and_then(|()| stream.flush())
        .map_err(|_| ConnectError(NOT_RUNNING.to_owned()))?;
    Ok(stream)
}

/// Copies `input` to `stream` and `stream` to `output` until either side closes. When the input
/// ends the stream's writing half is closed, so the app finishes the session; the function
/// returns when the app has closed its side.
pub fn relay(
    stream: &TcpStream,
    mut input: impl Read + Send + 'static,
    mut output: impl Write,
) -> io::Result<()> {
    let mut writer = stream.try_clone()?;
    std::thread::spawn(move || {
        let _ = io::copy(&mut input, &mut writer);
        let _ = writer.shutdown(Shutdown::Write);
    });
    let mut reader = stream.try_clone()?;
    let mut buffer = [0_u8; 8192];
    loop {
        let read = reader.read(&mut buffer)?;
        if read == 0 {
            return Ok(());
        }
        output.write_all(&buffer[..read])?;
        output.flush()?;
    }
}
