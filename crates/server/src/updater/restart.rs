//! The restart of Prisme after an installation or a revert, and the return
//! to the previous executable when the new one does not start
//! (`docs/roadmaps/UPDATE.md`, decisions 6 and 10).
//!
//! `main` runs the plan once the web server has let go of its port: the new
//! executable is started with the same arguments (but `--setup`), on the same
//! port. After an installation, the running Prisme stays alive until the new
//! one answers `GET /api/health`; if it exits, or stays silent, the old
//! executable is put back and started again, and restores the copy of the
//! database if the new version had changed its schema (`files.rs`).

use std::ffi::OsString;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::Duration;

use super::files;

/// Time the new executable has to answer.
const START_TIMEOUT: Duration = Duration::from_secs(30);

/// Time between two looks at the new executable.
const START_POLL: Duration = Duration::from_millis(500);

/// Time allowed to a request of the health check.
const HEALTH_TIMEOUT: Duration = Duration::from_secs(2);

/// What to restart, and whether to watch the new executable start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RestartPlan {
    /// The executable to start.
    pub executable: PathBuf,
    /// Watch it start, and go back to the previous executable if it does not
    /// (after an installation; not after a revert, there being nothing older).
    pub supervise: bool,
}

impl RestartPlan {
    /// Plan after an installation: the new executable, watched.
    pub(crate) fn after_install(executable: PathBuf) -> Self {
        Self {
            executable,
            supervise: true,
        }
    }

    /// Plan after a revert: the previous executable, not watched.
    pub(crate) fn after_revert(executable: PathBuf) -> Self {
        Self {
            executable,
            supervise: false,
        }
    }
}

/// The arguments of this launch, to start the next one with: the same, but
/// `--setup`, which only asks the questions of the first launch again.
pub(crate) fn launch_arguments() -> Vec<OsString> {
    std::env::args_os()
        .skip(1)
        .filter(|argument| argument != "--setup")
        .collect()
}

/// Starts `executable` with `arguments`.
fn start(executable: &Path, arguments: &[OsString]) -> std::io::Result<Child> {
    Command::new(executable).args(arguments).spawn()
}

/// Does the Prisme that listens on `listen` answer its health check?
async fn answers(client: &reqwest::Client, listen: SocketAddr) -> bool {
    let Ok(response) = client
        .get(format!("http://{listen}/api/health"))
        .send()
        .await
    else {
        return false;
    };
    response.status().is_success()
}

/// Did the new Prisme, `child`, start? `true` when it answers the health
/// check, `false` when it exits first or stays silent for `START_TIMEOUT`.
async fn started(child: &mut Child, listen: SocketAddr) -> bool {
    let Ok(client) = reqwest::Client::builder().timeout(HEALTH_TIMEOUT).build() else {
        return false;
    };
    let mut waited = Duration::ZERO;
    while waited < START_TIMEOUT {
        if !matches!(child.try_wait(), Ok(None)) {
            return false;
        }
        if answers(&client, listen).await {
            return true;
        }
        tokio::time::sleep(START_POLL).await;
        waited += START_POLL;
    }
    false
}

/// Runs the plan: starts the executable, then ends this process. After an
/// installation whose new executable does not start, puts the previous one
/// back and starts it instead. Never returns.
pub(crate) async fn run(plan: RestartPlan, listen: SocketAddr) -> ! {
    let arguments = launch_arguments();
    let mut child = match start(&plan.executable, &arguments) {
        Ok(child) => child,
        Err(error) => {
            tracing::error!(
                "restart: cannot start {}: {error}",
                plan.executable.display()
            );
            give_up(&plan, &arguments)
        }
    };
    if !plan.supervise || started(&mut child, listen).await {
        std::process::exit(0);
    }
    tracing::error!("restart: the new version did not start, going back to the previous one");
    let _ = child.kill();
    let _ = child.wait();
    give_up(&plan, &arguments)
}

/// The new executable could not be started or did not answer: puts the
/// previous one back and starts it (after an installation only), then ends
/// this process.
fn give_up(plan: &RestartPlan, arguments: &[OsString]) -> ! {
    if plan.supervise {
        match files::revert_executable(&plan.executable) {
            Ok(()) => {
                if let Err(error) = start(&plan.executable, arguments) {
                    tracing::error!("restart: cannot start the previous version: {error}");
                }
            }
            Err(error) => tracing::error!("restart: cannot put the previous version back: {error}"),
        }
    }
    std::process::exit(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn watches_the_start_after_an_installation_only() {
        assert!(RestartPlan::after_install(PathBuf::from("prisme")).supervise);
        assert!(!RestartPlan::after_revert(PathBuf::from("prisme")).supervise);
    }

    #[test]
    fn restarts_without_the_first_launch_questions() {
        // The arguments of the test run hold no `--setup`; the filter keeps the others.
        assert!(
            launch_arguments()
                .iter()
                .all(|argument| argument != "--setup")
        );
    }

    #[tokio::test]
    async fn tells_a_new_version_that_exits_at_once_from_one_that_answers() {
        // A process that ends at once never answers the health check.
        let program = if cfg!(windows) { "cmd" } else { "true" };
        let arguments: &[&str] = if cfg!(windows) { &["/C", "exit"] } else { &[] };
        let mut child = Command::new(program).args(arguments).spawn().unwrap();
        // Nobody listens on port 1: the check fails whatever the process does.
        let listen: SocketAddr = "127.0.0.1:1".parse().unwrap();
        assert!(!started(&mut child, listen).await);
    }
}
