//! The `gold-ballot` binary: serves the app, imports a season file, or prints its OpenAPI document.

use std::error::Error;
use std::net::{Ipv4Addr, SocketAddr};
use std::process::ExitCode;

use std::sync::Arc;

use adapters::clock::SystemClock;
use adapters::config::{DatabaseUrl, ServerConfig};
use adapters::google::{GoogleEndpoints, GoogleSignIn};
use adapters::http::{self, ApiState, Spa};
use adapters::import_command::{ImportCommand, read_season, report_text};
use adapters::postgres::{self, PostgresStorage};
use adapters::telemetry::Telemetry;
use application::season_import::{ImportError, import_season};
use tokio::net::TcpListener;
use tokio::runtime::Runtime;
use tokio::signal::unix::{SignalKind, signal};

const USAGE: &str = "usage: gold-ballot [serve | import <season file> [--apply [--force]] | openapi]";

fn main() -> ExitCode {
    let command = std::env::args().nth(1);
    let outcome = match command.as_deref() {
        None | Some("serve") => serve(),
        Some("import") => import(std::env::args().skip(2)),
        Some("openapi") => print_openapi(),
        Some(unknown) => Err(format!("unknown command `{unknown}`\n{USAGE}").into()),
    };
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("gold-ballot: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Imports a season file (spec rules 4.1.3 to 4.1.6). The file is read and checked before the database is reached,
/// and the import neither migrates nor starts telemetry, so a dry run writes nothing anywhere.
fn import(arguments: impl IntoIterator<Item = String>) -> Result<(), Box<dyn Error>> {
    let command = ImportCommand::parse(arguments)?;
    let season = read_season(&command.file)?;
    let database_url = DatabaseUrl::from_env()?;
    Runtime::new()?.block_on(async {
        let database = postgres::connect(&database_url)
            .await
            .map_err(|error| format!("cannot connect to the database: {error}"))?;
        // The import does not migrate: the service does as it starts. The production job may run a build newer than
        // the service, before its deploy, or older, when a deploy migrated the database while an apply awaited approval.
        let unmatched = postgres::unmatched_migrations(&database)
            .await
            .map_err(|error| format!("cannot read the database's migrations: {error}"))?;
        if !unmatched.missing.is_empty() {
            return Err(format!(
                "refused: the database lacks the migrations {} of this build; deploy it first, so the service applies them",
                versions(&unmatched.missing)
            )
            .into());
        }
        if !unmatched.unknown.is_empty() {
            return Err(format!(
                "refused: the database has the migrations {}, which this build lacks; import from the build that has them",
                versions(&unmatched.unknown)
            )
            .into());
        }
        match import_season(&season, command.mode, &PostgresStorage::new(database)).await {
            Ok(report) => {
                print!("{}", report_text(&season, &report, command.mode));
                Ok(())
            }
            Err(ImportError::NeedsForce(report)) => {
                print!("{}", report_text(&season, &report, command.mode));
                Err("refused: the removals above delete picks or results".into())
            }
            Err(ImportError::Storage(error)) => Err(format!("the import failed: {error}").into()),
        }
    })
}

fn versions(versions: &[i64]) -> String {
    versions.iter().map(i64::to_string).collect::<Vec<_>>().join(", ")
}

/// Runs the server until SIGTERM or SIGINT, then exports the telemetry still in memory (spec rule 2.4.4).
fn serve() -> Result<(), Box<dyn Error>> {
    let config = ServerConfig::from_env()?;
    // Telemetry starts before the runtime and stops after it, because its exporter blocks.
    let telemetry =
        Telemetry::install(&config.telemetry).map_err(|error| format!("cannot start telemetry: {error}"))?;

    let outcome = Runtime::new()?.block_on(serve_until_shutdown(config, telemetry.clone()));
    if let Err(error) = &outcome {
        tracing::error!(%error, "the server stopped with an error");
    }
    telemetry.shutdown();
    outcome
}

async fn serve_until_shutdown(config: ServerConfig, telemetry: Telemetry) -> Result<(), Box<dyn Error>> {
    let spa = config.spa_dir.map(Spa::load).transpose()?;

    let database = postgres::connect(&config.database_url)
        .await
        .map_err(|error| format!("cannot connect to the database: {error}"))?;
    postgres::migrate(&database)
        .await
        .map_err(|error| format!("cannot migrate the database: {error}"))?;

    let shutdown_requested =
        shutdown_signals().map_err(|error| format!("cannot listen for the shutdown signals: {error}"))?;
    let google = config
        .google
        .map(|credentials| GoogleSignIn::new(credentials, GoogleEndpoints::google(), &config.canonical_origin))
        .transpose()
        .map_err(|error| format!("cannot set up sign-in with Google: {error}"))?;
    let listener = TcpListener::bind(SocketAddr::from((Ipv4Addr::UNSPECIFIED, config.port))).await?;
    tracing::info!(port = config.port, "listening");
    let mut state = ApiState::new(
        PostgresStorage::new(database.clone()),
        Arc::new(SystemClock),
        config.admin_emails,
        config.canonical_origin,
    );
    match google {
        Some(google) => state = state.with_google_sign_in(google),
        None => tracing::warn!("no Google client is configured, so sign-in with Google is unavailable"),
    }
    axum::serve(listener, http::router(spa, state, telemetry))
        .with_graceful_shutdown(shutdown_requested)
        .await?;
    tracing::info!("every in-flight request has finished");

    database.close().await;
    Ok(())
}

fn print_openapi() -> Result<(), Box<dyn Error>> {
    println!("{}", http::openapi().to_pretty_json()?);
    Ok(())
}

/// Starts listening for SIGTERM (Cloud Run stopping the instance) and SIGINT (Ctrl-C).
/// The returned future resolves on the first of them;
/// in-flight requests then finish before the process exits (spec rule 2.4.4).
fn shutdown_signals() -> std::io::Result<impl Future<Output = ()>> {
    let mut terminate = signal(SignalKind::terminate())?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    Ok(async move {
        tokio::select! {
            _ = terminate.recv() => {}
            _ = interrupt.recv() => {}
        }
    })
}
