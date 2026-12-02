//! Process launcher for GPUI Storybook automation sessions.
//!
//! This Linux-only crate runs Wayland applications on a private Fakeland display.

#[cfg(not(target_os = "linux"))]
compile_error!(
    "gpui-storybook-launch supports Linux only; macOS, Windows, and other targets are unsupported"
);

use std::{
    ffi::{OsStr, OsString},
    io,
    process::ExitStatus,
};

/// Environment variable that overrides the Fakeland executable.
pub const FAKELAND_ENV_VAR: &str = "GPUI_STORYBOOK_FAKELAND";

/// One child command to execute inside the private Fakeland session.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LaunchCommand {
    program: OsString,
    args: Vec<OsString>,
}

impl LaunchCommand {
    /// Construct a command and its arguments.
    pub fn new(
        program: impl Into<OsString>,
        args: impl IntoIterator<Item = impl Into<OsString>>,
    ) -> Self {
        Self {
            program: program.into(),
            args: args.into_iter().map(Into::into).collect(),
        }
    }

    /// Child executable.
    pub fn program(&self) -> &OsStr {
        &self.program
    }

    /// Child arguments.
    pub fn args(&self) -> &[OsString] {
        &self.args
    }
}

/// Private Fakeland launcher options.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct LaunchOptions {
    /// Explicit Fakeland executable. The environment override and then `fakeland` are
    /// used when omitted.
    pub fakeland: Option<OsString>,
}

/// Run one child command and return its exit status.
pub fn run(command: &LaunchCommand, options: &LaunchOptions) -> io::Result<ExitStatus> {
    platform::run(command, options)
}

#[cfg(not(target_os = "linux"))]
mod platform {
    use super::*;

    pub(super) fn run(
        _command: &LaunchCommand,
        _options: &LaunchOptions,
    ) -> io::Result<ExitStatus> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "gpui-storybook-launch supports Linux only",
        ))
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use super::*;
    use std::{
        fs::{self, File},
        os::unix::{fs::PermissionsExt as _, net::UnixStream},
        path::Path,
        process::{Child, Command, Stdio},
        thread,
        time::{Duration, Instant},
    };
    use tempfile::TempDir;

    const READY_TIMEOUT: Duration = Duration::from_secs(5);
    const READY_POLL_INTERVAL: Duration = Duration::from_millis(50);
    const WAYLAND_DISPLAY: &str = "wayland-0";
    const CONTROL_SOCKET: &str = "fakeland.sock";

    struct HeadlessSession {
        fakeland: Child,
        runtime: TempDir,
    }

    impl Drop for HeadlessSession {
        fn drop(&mut self) {
            let _ = self.fakeland.kill();
            let _ = self.fakeland.wait();
        }
    }

    pub(super) fn run(command: &LaunchCommand, options: &LaunchOptions) -> io::Result<ExitStatus> {
        let mut session = start_fakeland(options)?;
        wait_until_ready(&mut session)?;
        let status = Command::new(command.program())
            .args(command.args())
            .env("XDG_RUNTIME_DIR", session.runtime.path())
            .env("WAYLAND_DISPLAY", WAYLAND_DISPLAY)
            .env(
                "FAKELAND_SOCKET",
                session.runtime.path().join(CONTROL_SOCKET),
            )
            .env("LIBGL_ALWAYS_SOFTWARE", "1")
            .env_remove("DISPLAY")
            .env_remove("I3SOCK")
            .env_remove("SWAYSOCK")
            .env_remove("WAYLAND_SOCKET")
            .env_remove("ZED_HEADLESS")
            .status();
        drop(session);
        status
    }

    fn start_fakeland(options: &LaunchOptions) -> io::Result<HeadlessSession> {
        let runtime = tempfile::Builder::new()
            .prefix("gpui-storybook-")
            .tempdir()?;
        fs::set_permissions(runtime.path(), fs::Permissions::from_mode(0o700))?;
        let log_path = runtime.path().join("fakeland.log");
        let log = File::create(log_path)?;
        let fakeland = options
            .fakeland
            .clone()
            .or_else(|| std::env::var_os(FAKELAND_ENV_VAR))
            .unwrap_or_else(|| OsString::from("fakeland"));
        let child = Command::new(&fakeland)
            .args([
                "serve",
                "--output",
                "1920x1200",
                "--window-policy",
                // Match Storybook's default window on this output.
                "floating:1600x1020",
                "--renderer",
                "pixman",
                "--socket-name",
                WAYLAND_DISPLAY,
                // The launcher owns the child, so Fakeland needs no bus helpers.
                "--host-dbus",
                "--no-a11y",
                "--socket",
            ])
            .arg(runtime.path().join(CONTROL_SOCKET))
            .env("XDG_RUNTIME_DIR", runtime.path())
            .env_remove("DISPLAY")
            .env_remove("I3SOCK")
            .env_remove("SWAYSOCK")
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("WAYLAND_SOCKET")
            .env_remove("ZED_HEADLESS")
            .stdin(Stdio::null())
            .stdout(Stdio::from(log.try_clone()?))
            .stderr(Stdio::from(log))
            .spawn()
            .map_err(|error| {
                io::Error::new(
                    error.kind(),
                    format!("could not start Fakeland {fakeland:?}: {error}"),
                )
            })?;
        Ok(HeadlessSession {
            fakeland: child,
            runtime,
        })
    }

    fn wait_until_ready(session: &mut HeadlessSession) -> io::Result<()> {
        let deadline = Instant::now() + READY_TIMEOUT;
        // Fakeland binds its control socket after initializing the Wayland session.
        let control_socket = session.runtime.path().join(CONTROL_SOCKET);
        loop {
            if let Some(status) = session.fakeland.try_wait()? {
                return Err(fakeland_start_error(
                    session.runtime.path(),
                    format!("Fakeland exited before its session was ready ({status})"),
                ));
            }
            match UnixStream::connect(&control_socket) {
                Ok(_) => return Ok(()),
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
                    ) => {},
                Err(error) => return Err(error),
            }
            if Instant::now() >= deadline {
                return Err(fakeland_start_error(
                    session.runtime.path(),
                    "Fakeland did not start its session within 5 seconds".to_owned(),
                ));
            }
            thread::sleep(READY_POLL_INTERVAL);
        }
    }

    fn fakeland_start_error(runtime: &Path, message: String) -> io::Error {
        let log = fs::read(runtime.join("fakeland.log"))
            .map(String::from_utf8_lossy_owned)
            .unwrap_or_default();
        if log.trim().is_empty() {
            io::Error::other(message)
        } else {
            io::Error::other(format!("{message}\n{log}"))
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn startup_errors_preserve_available_log_diagnostics() {
            let runtime = tempfile::tempdir().expect("runtime should be created");
            let log_path = runtime.path().join("fakeland.log");
            let message = "Fakeland exited before readiness";
            assert_eq!(
                fakeland_start_error(runtime.path(), message.to_owned()).to_string(),
                message,
            );
            for (bytes, expected) in [
                (b"".as_slice(), message.to_owned()),
                (b" \n".as_slice(), message.to_owned()),
                (
                    b"renderer failed".as_slice(),
                    format!("{message}\nrenderer failed"),
                ),
                (
                    b"bad \xff log".as_slice(),
                    format!("{message}\nbad \u{fffd} log"),
                ),
                (
                    b"truncated \xe2\x82".as_slice(),
                    format!("{message}\ntruncated \u{fffd}"),
                ),
            ] {
                fs::write(&log_path, bytes).expect("log fixture should be written");
                let error = fakeland_start_error(runtime.path(), message.to_owned());
                assert_eq!(error.kind(), io::ErrorKind::Other);
                assert_eq!(error.to_string(), expected);
            }
        }
    }
}
