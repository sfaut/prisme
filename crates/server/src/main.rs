//! Entry point of Prisme.
//!
//! Reads the configuration, starts the log (with that of the API under
//! `--verbose`, `api_log.rs`, and the history of the queries for the
//! console, `console.rs`), announces the version of Prisme, prepares the
//! data folder (master key and internal database), settles the listening
//! port and the single user of the workstation mode, asked on first launch
//! (`setup.rs`), marks the exports left running by the last stop as
//! interrupted (`exports.rs`), then starts the console's writer and its
//! purge, and the web server: the API and the interface (`web_assets.rs`).
//! See `docs/roadmaps/V1.md`, section 2.8.

mod analyze;
mod api;
mod api_error;
mod api_log;
mod auth;
mod chart_settings;
mod config;
mod connection_urls;
mod connections;
mod console;
mod default_namespace;
mod documents;
mod editor_display;
mod editors;
mod error_detail;
mod exports;
mod grid_display;
mod library;
mod master_key;
mod navigator;
mod new_files;
mod notebooks;
mod profile;
mod progress;
mod query_session;
mod recorder;
mod remote_cache;
mod request_guard;
mod result_chart;
mod secrets;
mod session_relay;
mod sessions;
mod settings;
mod setup;
mod store;
mod tab_pivot;
#[cfg(test)]
mod test_support;
mod updater;
mod user_display;
mod web_assets;

use std::io::IsTerminal;

use anyhow::Context;
use clap::Parser;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, Layer};

use crate::config::Config;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let config = Config::parse();

    // Log level adjustable through the RUST_LOG variable (e.g. RUST_LOG=debug);
    // --verbose adds the log of the API to it. The debug log of the console
    // receives the same lines as the terminal; the history of the queries has
    // its own filter: it receives the queries whatever the level of the log.
    let (console_sender, console_receiver) = console::channel();
    tracing_subscriber::registry()
        .with(tracing_subscriber::fmt::layer().with_filter(log_filter(&config)))
        .with(console::debug_layer(
            console_sender.clone(),
            log_filter(&config),
        ))
        .with(console::layer(console_sender))
        .init();

    // A panic goes to the logs, with its location and message, before the default
    // hook prints its backtrace on the standard error output.
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        tracing::error!("{info}");
        default_hook(info);
    }));

    tracing::info!("Prisme v{}", env!("CARGO_PKG_VERSION"));
    config.validate()?;

    let data_dir = config.data_dir()?;
    std::fs::create_dir_all(&data_dir)
        .with_context(|| format!("creating the data folder {}", data_dir.display()))?;
    tracing::info!("data folder: {}", data_dir.display());

    let master_key = master_key::load_or_create(&data_dir.join(master_key::FILE_NAME))?;

    // At startup, nothing else runs: synchronous access to SQLite is safe here.
    let db_path = data_dir.join(store::FILE_NAME);
    // After an update that went back, the database may be newer than this
    // executable: the copy made before the update takes its place.
    if let Ok(executable) = updater::executable() {
        updater::clean_leftovers(&executable);
    }
    let updates_dir = data_dir.join(updater::FOLDER_NAME);
    if updater::restore_if_newer(&db_path, &updates_dir)? == updater::Restoration::Restored {
        tracing::warn!(
            "the internal database came from a newer version of Prisme: the copy made before the update was restored"
        );
    }
    let first_launch = !db_path.exists();
    let db = store::open(&db_path)?;
    tracing::info!("internal database: {}", db_path.display());

    // Port and user: asked on first launch or with --setup, if a terminal
    // allows answering (setup.rs).
    let mut input = std::io::stdin().lock();
    let mut output = std::io::stdout();
    let interactive = input.is_terminal() && output.is_terminal();
    let terminal = interactive.then_some(setup::Terminal {
        input: &mut input,
        output: &mut output,
        introduced: false,
    });
    let startup = setup::settle(&db, &config, first_launch, terminal, &setup::port_free)?;
    tracing::info!(user_id = startup.user_id, "local user: {}", startup.email);

    // Exports that were running when Prisme stopped: their partial files stay.
    let folders = api::Folders::of(&data_dir);
    let interrupted = exports::interrupt_unfinished(&db, &folders.exports)?;
    if interrupted > 0 {
        tracing::info!("{interrupted} export(s) interrupted by the last stop");
    }

    let interrupted = notebooks::runs::interrupt_unfinished(&db)?;
    if interrupted > 0 {
        tracing::info!("{interrupted} run(s) of notebooks interrupted by the last stop");
    }

    let state = api::AppState::new(db, master_key, startup.user_id, folders);
    tokio::spawn(console::write(state.clone(), console_receiver));
    tokio::spawn(console::purge_regularly(state.clone()));
    tokio::spawn(remote_cache::purge_regularly(state.clone()));
    if config.no_update_check {
        state.updates.disable();
        tracing::info!("no check for updates (--no-update-check)");
    } else {
        tokio::spawn(updater::check_regularly(state.clone()));
    }
    let app = api::router(state.clone());

    let listener = tokio::net::TcpListener::bind(startup.listen)
        .await
        .with_context(|| format!("listening on {}", startup.listen))?;
    tracing::info!(
        "Prisme listens on {}: open http://{}:{}",
        startup.listen,
        setup::HOST_NAME,
        startup.listen.port()
    );
    state.updates.set_listen(startup.listen);
    // Once the server listens: after an update, the former version could not
    // read files migrated by one that did not start.
    tokio::spawn(notebooks::files::bring_up_to_date(state.clone()));
    // The web server runs until an installation asks for a restart: it then
    // lets go of the port, for the new executable to take it.
    tokio::select! {
        served = std::future::IntoFuture::into_future(axum::serve(listener, app)) => served?,
        () = state.updates.restart_requested() => {}
    }
    state.updates.restart_if_asked().await;

    Ok(())
}

/// Filter of the log: `RUST_LOG`, `info` by default, plus the log of the API
/// under `--verbose`.
fn log_filter(config: &Config) -> EnvFilter {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    if config.verbose {
        filter.add_directive(api_log::directive())
    } else {
        filter
    }
}
