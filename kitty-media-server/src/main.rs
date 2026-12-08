#![warn(missing_docs, clippy::missing_docs_in_private_items)]
#![doc = include_str!("../README.md")]
use std::{env, num::ParseIntError, path::PathBuf, process::ExitCode};

use actix_web::{App, HttpResponse, HttpServer, post, web};
use kitty_media_wire::ServerTask;
use tokio::select;
use tracing_subscriber::{EnvFilter, fmt, layer::SubscriberExt, util::SubscriberInitExt};

use crate::{
    config::Config,
    middleware::authorization::{AuthContext, AuthMiddlewareFactory},
    task_queue::TaskQueueDatabase,
};

mod config;
mod middleware;
mod task_queue;

/// Exit code for configuration errors.
pub const EXIT_CODE_CONFIG_ERROR: u8 = 1;
/// Exit code for database errors.
pub const EXIT_CODE_DATABASE_ERROR: u8 = 2;
/// Exit code for server setup errors.
pub const EXIT_CODE_SERVER_SETUP_ERROR: u8 = 3;
/// Exit code for server runtime errors.
pub const EXIT_CODE_SERVER_RUNTIME_ERROR: u8 = 4;

/// Represents the shared application state, including the task queue database.
pub struct AppState {
    /// The task queue database used for managing tasks.
    pub task_queue: TaskQueueDatabase,
}

/// Handles the creation of a new task. This endpoint is protected by the authorization middleware.
#[post("/task")]
async fn create_task(
    task: web::Json<ServerTask>,
    remote_task_queue: web::Data<AppState>,
    auth: web::ReqData<AuthContext>,
) -> HttpResponse {
    if let Some(response) = auth.to_response_error() {
        return response;
    }

    match remote_task_queue.task_queue.insert(&task).await {
        Ok(v) => HttpResponse::Ok().body(v.to_string()),
        Err(e) => {
            tracing::error!("Failed to insert task: {}", e);
            HttpResponse::InternalServerError().finish()
        }
    }
}

/// The main entry point of the application.
#[tokio::main]
async fn main() -> ExitCode {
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

    let host = config.server.unwrap_or_default().host;

    tracing::debug!("Binding HTTP server to {host}...");
    match HttpServer::new(move || {
        App::new()
            .wrap(AuthMiddlewareFactory {
                token: token.clone(),
            })
            .app_data(app_state.clone())
            .service(web::scope("/v1").service(create_task))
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
