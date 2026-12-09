#![warn(missing_docs, clippy::missing_docs_in_private_items)]
#![doc = include_str!("../README.md")]
use std::{env, path::PathBuf, process::ExitCode};

use actix_web::{App, HttpServer, web};
use tokio::select;
use tracing_subscriber::{EnvFilter, fmt, layer::SubscriberExt, util::SubscriberInitExt};

use crate::{
    config::Config, middleware::authorization::AuthMiddlewareFactory, routes::AppState,
    task_queue::TaskQueueDatabase,
};

mod config;
mod middleware;
mod routes;
mod task_queue;

/// Exit code for configuration errors.
pub const EXIT_CODE_CONFIG_ERROR: u8 = 1;
/// Exit code for database errors.
pub const EXIT_CODE_DATABASE_ERROR: u8 = 2;
/// Exit code for server setup errors.
pub const EXIT_CODE_SERVER_SETUP_ERROR: u8 = 3;
/// Exit code for server runtime errors.
pub const EXIT_CODE_SERVER_RUNTIME_ERROR: u8 = 4;

/// The main entry point of the application.
#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::registry()
        .with(fmt::layer())
        .with(
            EnvFilter::try_from_env("KITTY_MEDIA_LOG").unwrap_or(EnvFilter::new(
                if cfg!(debug_assertions) {
                    "kitty_media_server=trace,kitty_media=trace"
                } else {
                    "kitty_media_server=info,kitty_media=info"
                },
            )),
        )
        .init();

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

    let mut config = match Config::read(&config_path) {
        Ok(cfg) => cfg,
        Err(e) => {
            tracing::error!(
                "Failed to read configuration from {}: {e}",
                config_path.display()
            );
            return ExitCode::from(EXIT_CODE_CONFIG_ERROR);
        }
    };

    if let Err(e) = config.process_files() {
        tracing::error!("Failed to process configuration files: {e}");
        return ExitCode::from(EXIT_CODE_CONFIG_ERROR);
    }

    if let Err(e) = config.validate() {
        tracing::error!("Configuration validation failed: {e}");
        return ExitCode::from(EXIT_CODE_CONFIG_ERROR);
    }

    let instance_id = match env::var("KITTY_MEDIA_INSTANCE_ID")
        .map(|v| v.parse::<u16>())
        .ok()
        .or(config
            .server
            .as_ref()
            .and_then(|v| v.instance_id)
            .map(|v| Ok(v)))
        .unwrap_or(Ok(0))
    {
        Ok(id) => id,
        Err(e) => {
            tracing::error!("Failed to parse instance ID: {e}");
            return ExitCode::from(EXIT_CODE_CONFIG_ERROR);
        }
    };

    let Some(database_url) = config.server.as_ref().and_then(|v| v.database_url.as_ref()) else {
        tracing::error!("Database URL is not specified in the configuration.");
        return ExitCode::from(EXIT_CODE_CONFIG_ERROR);
    };

    let remote_task_queue = match TaskQueueDatabase::new(
        &database_url,
        instance_id,
        config
            .server
            .as_ref()
            .and_then(|v| v.max_attempts)
            .unwrap_or(3),
        config
            .server
            .as_ref()
            .and_then(|v| v.disable_named_messagepack)
            .unwrap_or_default(),
    )
    .await
    {
        Ok(db) => db,
        Err(e) => {
            tracing::error!("Failed to initialize task queue database: {e}");
            return ExitCode::from(EXIT_CODE_DATABASE_ERROR);
        }
    };

    tracing::debug!("Creating http server instance...");
    let app_state = web::Data::new(AppState {
        task_queue: remote_task_queue,
    });

    let auth_middleware = match AuthMiddlewareFactory::try_from(&config) {
        Ok(middleware) => middleware,
        Err(e) => {
            tracing::error!("Failed to initialize authorization middleware: {e}");
            return ExitCode::from(EXIT_CODE_CONFIG_ERROR);
        }
    };

    let host = config.server.unwrap_or_default().host;

    tracing::debug!("Binding HTTP server to {host}...");
    match HttpServer::new(move || {
        App::new()
            .wrap(auth_middleware.clone())
            .app_data(app_state.clone())
            .service(
                web::scope("/v1")
                    .service(crate::routes::task::create_task)
                    .service(crate::routes::task::get_task)
                    .service(crate::routes::task::list_tasks)
                    .service(crate::routes::task::delete_task),
            )
    })
    .bind(&host)
    {
        Ok(v) => {
            tracing::info!("Initialized HTTP server, listening on {host}");

            select! {
                _ = v.run() => {
                    tracing::error!("HTTP server exited unexpectedly");
                    return ExitCode::from(EXIT_CODE_SERVER_RUNTIME_ERROR);
                }
                _ = tokio::signal::ctrl_c() => {
                    tracing::info!("Received Ctrl+C, shutting down...");
                }
            }

            ExitCode::SUCCESS
        }
        Err(e) => {
            tracing::error!("Failed to bind HTTP server: {e}");
            ExitCode::from(EXIT_CODE_SERVER_SETUP_ERROR)
        }
    }
}
