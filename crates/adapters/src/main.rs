//! The `gold-ballot` binary: serves the app, or prints its OpenAPI document.

use std::error::Error;
use std::net::{Ipv4Addr, SocketAddr};
use std::process::ExitCode;

use std::sync::Arc;

use adapters::clock::SystemClock;
use adapters::config::ServerConfig;
use adapters::google::{GoogleEndpoints, GoogleSignIn};
use adapters::http::{self, ApiState, Spa};
use adapters::postgres::{self, PostgresStorage};
use adapters::telemetry::Telemetry;
use tokio::net::TcpListener;
use tokio::runtime::Runtime;
use tokio::signal::unix::{SignalKind, signal};

const USAGE: &str = "usage: gold-ballot [serve | openapi]";

fn main() -> ExitCode {
    let command = std::env::args().nth(1);
    let outcome = match command.as_deref() {
        None | Some("serve") => serve(),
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
