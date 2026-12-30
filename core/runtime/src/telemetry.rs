// Classification: SHARED_ENGINEERING
//! K12 Observability, minimal: structured `tracing` output to stderr on the
//! local host (TPS §34.5: metrics, logs and traces stay in the institution).
//! Nothing is exported. Metrics, SLOs and dashboards are not implemented.
//!
//! `HARMONYCARE_LOG` sets the filter (default `info`), using `tracing` directive
//! syntax. `HARMONYCARE_LOG_FORMAT=json` selects one JSON object per line.

use tracing_subscriber::EnvFilter;

pub fn init() {
    let filter = EnvFilter::try_from_env("HARMONYCARE_LOG").unwrap_or_else(|_| EnvFilter::new("info"));
    let json = std::env::var("HARMONYCARE_LOG_FORMAT").is_ok_and(|v| v == "json");
    let builder = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .with_target(true);
    // try_init: a second initialisation (for example in tests) is not an error.
    let _ = if json {
        builder.json().try_init()
    } else {
        builder.try_init()
    };
}
