//! Contains the HTTP server implementation for Kitty Media using [`actix_web`].

use std::{io, net::ToSocketAddrs};

use actix_web::{App, HttpResponse, HttpServer, dev::Server, post, web};

use crate::{
    http_server::middleware::authorization::{AuthContext, AuthMiddlewareFactory},
    models::Task,
    task_queue::TaskQueueDatabase,
};

mod middleware;

/// Represents the shared application state, including the task queue database.
pub struct AppState {
    /// The task queue database used for managing tasks.
    pub task_queue: TaskQueueDatabase,
}

/// Handles the creation of a new task. This endpoint is protected by the authorization middleware.
#[post("/task")]
async fn create_task(
    task: web::Json<Task>,
    remote_task_queue: web::Data<AppState>,
    auth: web::ReqData<AuthContext>,
) -> HttpResponse {
    if let Some(response) = auth.to_response_error() {
        return response;
    }

    match remote_task_queue.task_queue.insert(&task).await {
        Ok(v) => HttpResponse::Ok().body(v.to_string()).map_into_boxed_body(),
        Err(e) => {
            tracing::error!("Failed to insert task: {}", e);
            HttpResponse::InternalServerError().finish()
        }
    }
}

/// Creates and configures the HTTP server.
pub fn create_http_server<T: ToSocketAddrs>(
    host: T,
    remote_task_queue: TaskQueueDatabase,
    token: String,
) -> io::Result<Server> {
    let app_state = web::Data::new(AppState {
        task_queue: remote_task_queue,
    });

    Ok(HttpServer::new(move || {
        App::new()
            .wrap(AuthMiddlewareFactory {
                token: token.clone(),
            })
            .app_data(app_state.clone())
            .service(web::scope("/v1").service(create_task))
    })
    .bind(host)?
    .run())
}
