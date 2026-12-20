//! Configuration of Prisme, read from the command line.
//!
//! The v1 only knows the workstation mode: a single user, without
//! authentication, hence listening limited to the local machine so that no
//! other machine of the network can reach the saved connections.

use std::net::SocketAddr;
use std::path::PathBuf;

use anyhow::{Context, bail};
use clap::Parser;

/// Name of the data folder created in the user's data folder.
const DATA_DIR_NAME: &str = "Prisme";

/// Widest line of `prisme --help`, in columns: the help fits a narrower
/// terminal, and goes no wider in a wider one.
const HELP_WIDTH: usize = 120;

/// How the first launch works, shown at the end of `prisme --help`, wrapped
/// at `HELP_WIDTH` columns.
const AFTER_HELP: &str = "\
First launch:
  When the internal database does not exist yet in the data folder, Prisme asks in the terminal for the listening port
  (10000 by default, on 127.0.0.1) and the user's email address (me@local by default). The answers are saved in the
  internal database and read again on the next launches; --setup asks the questions again.
  A --listen or --user-email option replaces its question, without being saved. Without an interactive terminal, the
  defaults apply.
  The interface is then at http://prisme.localhost:<port>.";

/// Launch options of Prisme.
#[derive(Debug, Parser)]
#[command(
    name = "prisme",
    version,
    about = "Multi-database web client shaped like a notebook",
    after_help = AFTER_HELP,
    max_term_width = HELP_WIDTH,
    disable_version_flag = true
)]
pub(crate) struct Config {
    /// Print version
    // Prisme's own version option: -v as the short form (clap offers -V), --version as the long one.
    #[arg(short = 'v', long, action = clap::ArgAction::Version)]
    version: (),

    /// Listening address of the web server, for this launch. It must be
    /// local (127.0.0.1 or ::1). Default: 127.0.0.1 and the saved port
    /// (10000 at first).
    #[arg(long)]
    pub listen: Option<SocketAddr>,

    /// Data folder (internal database and master key).
    /// Default: %APPDATA%\Prisme on Windows, ~/.local/share/Prisme on Linux.
    #[arg(long)]
    pub data_dir: Option<PathBuf>,

    /// Email address of the user, for this launch (created if it does not
    /// exist). Default: the saved user.
    #[arg(long)]
    pub user_email: Option<String>,

    /// Asks the first-launch questions again (port and email address) and
    /// saves the new answers.
    #[arg(long)]
    pub setup: bool,

    /// Writes the use of the API in the log: each request (method, path,
    /// status, duration) and each message of the query sessions, summed up
    /// without SQL texts, values or passwords.
    #[arg(long)]
    pub verbose: bool,

    /// Never checks for a newer version of Prisme: no request is sent to
    /// GitHub, whatever the settings of the user. For installations without
    /// access to the network.
    #[arg(long)]
    pub no_update_check: bool,
}

impl Config {
    /// Checks the consistency of the options: without authentication,
    /// listening must be local; the email address must be well formed.
    pub(crate) fn validate(&self) -> anyhow::Result<()> {
        if let Some(listen) = self.listen
            && !listen.ip().is_loopback()
        {
            bail!(
                "the address {listen} is reachable from the network: without authentication, \
                 Prisme only listens on 127.0.0.1 or ::1"
            );
        }
        if let Some(email) = &self.user_email {
            crate::setup::parse_email(email).map_err(anyhow::Error::msg)?;
        }
        Ok(())
    }

    /// Returns the data folder: that of `--data-dir`, otherwise the default folder.
    pub(crate) fn data_dir(&self) -> anyhow::Result<PathBuf> {
        match &self.data_dir {
            Some(dir) => Ok(dir.clone()),
            None => dirs::data_dir()
                .map(|dir| dir.join(DATA_DIR_NAME))
                .context("user data folder not found: specify --data-dir"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config_listening_on(listen: &str) -> Config {
        Config::parse_from(["prisme", "--listen", listen])
    }

    #[test]
    fn accepts_loopback_addresses() {
        assert!(config_listening_on("127.0.0.1:8484").validate().is_ok());
        assert!(config_listening_on("[::1]:8484").validate().is_ok());
    }

    #[test]
    fn rejects_network_addresses() {
        assert!(config_listening_on("0.0.0.0:8484").validate().is_err());
        assert!(config_listening_on("192.168.1.10:8484").validate().is_err());
    }

    #[test]
    fn help_fits_in_its_width() {
        use clap::CommandFactory;

        let help = Config::command()
            .term_width(HELP_WIDTH)
            .render_long_help()
            .to_string();
        let widest = help.lines().map(|line| line.chars().count()).max();
        assert!(widest.is_some_and(|width| width <= HELP_WIDTH), "{help}");
        assert!(help.contains("http://prisme.localhost:<port>"));
    }

    #[test]
    fn checks_for_updates_unless_told_not_to() {
        assert!(!Config::parse_from(["prisme"]).no_update_check);
        assert!(Config::parse_from(["prisme", "--no-update-check"]).no_update_check);
    }

    #[test]
    fn verbose_is_off_unless_asked() {
        assert!(!Config::parse_from(["prisme"]).verbose);
        assert!(Config::parse_from(["prisme", "--verbose"]).verbose);
    }

    #[test]
    fn version_is_v_or_version() {
        use clap::error::ErrorKind;

        for flag in ["-v", "--version"] {
            let error = Config::try_parse_from(["prisme", flag]).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::DisplayVersion);
        }
        let error = Config::try_parse_from(["prisme", "-V"]).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::UnknownArgument);
    }

    #[test]
    fn explicit_data_dir_wins() {
        let config = Config::parse_from(["prisme", "--data-dir", "D:/prisme-data"]);
        assert_eq!(config.data_dir().unwrap(), PathBuf::from("D:/prisme-data"));
    }
}
