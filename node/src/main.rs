// Classification: SHARED_ENGINEERING
//! `harmonycare-node`: the development-node process.
//!
//! ```text
//! harmonycare-node [serve]              migrate, verify the Journal, then serve the local API
//! harmonycare-node verify-journal       verify the Journal hash chain and print the head
//! harmonycare-node rebuild-projections  rebuild every projection from the Journal
//! ```
//!
//! Configuration comes from the environment; see `core/README.md`.

use std::error::Error;
use std::process::ExitCode;

use harmonycare_node::node_spec;
use harmonycare_runtime::app::App;
use harmonycare_runtime::config::Config;
use harmonycare_runtime::{projection, telemetry};
use tokio::net::TcpListener;
use tracing::{error, info};

const USAGE: &str = "usage: harmonycare-node [serve | verify-journal | rebuild-projections]";

#[tokio::main]
async fn main() -> ExitCode {
    telemetry::init();
    let command = std::env::args().nth(1);
    let result = match command.as_deref() {
        None | Some("serve") => serve().await,
        Some("verify-journal") => verify_journal().await,
        Some("rebuild-projections") => rebuild_projections().await,
        Some("help" | "--help" | "-h") => {
            println!("{USAGE}");
            Ok(())
        }
        Some(other) => {
            eprintln!("harmonycare-node: unknown command {other:?}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            error!(error = %err, "harmonycare-node stopped on an error");
            eprintln!("harmonycare-node: {err}");
            ExitCode::FAILURE
        }
    }
}

async fn serve() -> Result<(), Box<dyn Error>> {
    let config = Config::from_env()?;
    let app = App::start(&config, node_spec()).await?;
    let listener = TcpListener::bind(config.bind).await?;
    info!(address = %config.bind, "listening");
    axum::serve(listener, app.router())
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    app.close().await;
    info!("stopped cleanly");
    Ok(())
}

/// Startup already verifies the chain; this prints the verified head.
async fn verify_journal() -> Result<(), Box<dyn Error>> {
    let config = Config::from_env()?;
    let app = App::start(&config, node_spec()).await?;
    println!(
        "{}",
        serde_json::json!({ "verified": true, "head": app.verified_head() })
    );
    app.close().await;
    Ok(())
}

async fn rebuild_projections() -> Result<(), Box<dyn Error>> {
    let config = Config::from_env()?;
    let app = App::start(&config, node_spec()).await?;
    let mut rebuilt = serde_json::Map::new();
    for p in app.core().projections() {
        let replayed = projection::rebuild(app.pool(), p.as_ref()).await?;
        info!(
            projection = p.name(),
            replayed, "projection rebuilt from the Journal"
        );
        rebuilt.insert(p.name().to_owned(), replayed.into());
    }
    println!(
        "{}",
        serde_json::json!({ "rebuilt": true, "events_replayed": rebuilt })
    );
    app.close().await;
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
    info!("shutdown signal received; finishing in-flight requests");
}
