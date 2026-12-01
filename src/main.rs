#![warn(missing_docs, clippy::missing_docs_in_private_items)]
#![doc = include_str!("../README.md")]
use std::{env, path::PathBuf, process::ExitCode};

use kitty_media::{
    http_server::{config::Config, create_http_server},
    task_queue::TaskQueueDatabase,
};
use tokio::select;

/// Exit code for configuration errors.
pub const EXIT_CODE_CONFIG_ERROR: u8 = 1;
/// Exit code for database errors.
pub const EXIT_CODE_DATABASE_ERROR: u8 = 2;
/// Exit code for server setup errors.
pub const EXIT_CODE_SERVER_SETUP_ERROR: u8 = 3;
/// Exit code for server runtime errors.
pub const EXIT_CODE_SERVER_RUNTIME_ERROR: u8 = 4;

#[cfg(feature = "logger")]
/// Initializes the logger using the [`tracing`] crate.
fn init_logger() {
    use tracing_subscriber::{EnvFilter, fmt, layer::SubscriberExt, util::SubscriberInitExt};

    tracing_subscriber::registry()
        .with(fmt::layer())
        .with(
            EnvFilter::try_from_env("KITTY_MEDIA_LOG").unwrap_or(EnvFilter::new(
                if cfg!(debug_assertions) {
                    "kitty_media=trace"
                } else {
                    "kitty_media=info"
                },
            )),
        )
        .init();
}

/// The main entry point of the application.
#[tokio::main]
async fn main() -> ExitCode {
    #[cfg(feature = "logger")]
    init_logger();

    let connection_string = match env::var("KITTY_MEDIA_DATABASE_URL") {
        Ok(url) => url,
        Err(e) => {
            tracing::error!("Failed to read KITTY_MEDIA_DATABASE_URL: {e}");
            return ExitCode::from(EXIT_CODE_CONFIG_ERROR);
        }
    };

    let machine_id = match env::var("KITTY_MEDIA_MACHINE_ID").map(|v| v.parse::<u16>()) {
        Ok(Ok(v)) => v,
        Ok(Err(e)) => {
            tracing::error!("Failed to parse KITTY_MEDIA_MACHINE_ID: {e}");
            return ExitCode::from(EXIT_CODE_CONFIG_ERROR);
        }
        Err(_) => {
            tracing::warn!("KITTY_MEDIA_MACHINE_ID not provided, defaulting to 0");
            0
        }
    };

    let max_attempts = match env::var("KITTY_MEDIA_MAX_ATTEMPTS").map(|v| v.parse::<i8>()) {
        Ok(Ok(v)) => v,
        Ok(Err(e)) => {
            tracing::error!("Failed to parse KITTY_MEDIA_MAX_ATTEMPTS: {e}");
            return ExitCode::from(EXIT_CODE_CONFIG_ERROR);
        }
        Err(_) => 3,
    };

    let remote_task_queue =
        match TaskQueueDatabase::new(&connection_string, machine_id, max_attempts).await {
            Ok(db) => db,
            Err(e) => {
                tracing::error!("Failed to initialize task queue database: {e}");
                return ExitCode::from(EXIT_CODE_DATABASE_ERROR);
            }
        };

    let host = env::var("KITTY_MEDIA_HOST").unwrap_or_else(|_| "127.0.0.1:8080".to_string());
    let token =
        env::var("KITTY_MEDIA_AUTH_TOKEN").unwrap_or_else(|_| "your_token_here".to_string());

    let config_path = match env::var("KITTY_MEDIA_CONFIG_PATH") {
        Ok(path) => PathBuf::from(path),
        Err(_) => {
            if cfg!(windows) {
                tracing::error!("KITTY_MEDIA_CONFIG_PATH not set and is required on Windows.");
                return ExitCode::from(EXIT_CODE_CONFIG_ERROR);
            } else {
                "/etc/kitty-media/config.toml".into()
            }
        }
    };

    let config = match Config::read(&config_path) {
        Ok(cfg) => cfg,
        Err(e) => {
            tracing::error!(
                "Failed to read configuration from {}: {e}",
                config_path.display()
            );
            return ExitCode::from(EXIT_CODE_CONFIG_ERROR);
        }
    };

    tracing::debug!("Creating http server instance...");
    match create_http_server(&host, remote_task_queue, token) {
        Ok(v) => {
            tracing::info!("Initialized HTTP server, listening on {host}");

            select! {
                _ = v => {
                    tracing::error!("HTTP server exited unexpectedly");
                    return ExitCode::from(EXIT_CODE_SERVER_RUNTIME_ERROR);
                }
                _ = tokio::signal::ctrl_c() => {
                    tracing::info!("Received Ctrl+C, shutting down...");
                }
            }
        }
        Err(e) => {
            tracing::error!("Failed to create HTTP server: {e}");
            return ExitCode::from(EXIT_CODE_SERVER_SETUP_ERROR);
        }
    }

    ExitCode::SUCCESS
}
