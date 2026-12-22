//! file: crates/client/src/locations.rs
//! importable: yes
//!
//! description: The application identity and the folders derived from it.

// TODO: APP_ID is a placeholder until the product has a name. The identifier in tauri.conf.json
// repeats it because the packager reads only that file, a test in the desktop crate compares both.

use std::env;
use std::io;
use std::path::PathBuf;

/// Name of every folder the application owns.
pub const APP_ID: &str = "workspace-dev";

/// Folders of the application on Linux.
#[derive(Debug, Clone)]
pub struct Locations {
    /// Databases and user content.
    pub data: PathBuf,
    /// Logs and recovery state.
    pub state: PathBuf,
    /// The local socket.
    pub runtime: PathBuf,
}

impl Locations {
    /// Reads the XDG variables and falls back to their documented defaults.
    ///
    /// The runtime folder has no safe default, so its absence is an error.
    pub fn from_env() -> io::Result<Self> {
        let folder = |name: &str| env::var_os(name).map(PathBuf::from).filter(|p| p.is_absolute());
        let missing = |name: &str| io::Error::new(io::ErrorKind::NotFound, format!("{name} is not set"));
        let home = folder("HOME").ok_or_else(|| missing("HOME"))?;
        Ok(Locations {
            data: folder("XDG_DATA_HOME").unwrap_or_else(|| home.join(".local/share")).join(APP_ID),
            state: folder("XDG_STATE_HOME").unwrap_or_else(|| home.join(".local/state")).join(APP_ID),
            runtime: folder("XDG_RUNTIME_DIR").ok_or_else(|| missing("XDG_RUNTIME_DIR"))?.join(APP_ID),
        })
    }

    /// Empty folder in which side questions run.
    pub fn aside(&self) -> PathBuf {
        self.state.join("aside")
    }

    pub fn socket(&self) -> PathBuf {
        self.runtime.join("core.sock")
    }
}
