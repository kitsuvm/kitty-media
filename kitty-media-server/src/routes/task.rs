use actix_web::{HttpResponse, post, web};
use kitty_media_wire::ServerTask;

use crate::{middleware::authorization::AuthContext, routes::AppState};

/// Handles the creation of a new task. This endpoint is protected by the authorization middleware.
#[post("/task")]
async fn create_task(
    task: web::Json<ServerTask>,
    remote_task_queue: web::Data<AppState>,
    auth: web::ReqData<AuthContext>,
) -> HttpResponse {
    if let Err(e) = auth.can_execute(&task) {
        return e;
    }

    match remote_task_queue.task_queue.insert(&task).await {
        Ok(v) => HttpResponse::Ok().body(v.to_string()),
        Err(e) => {
            tracing::error!("Failed to insert task: {e}");
            HttpResponse::InternalServerError().finish()
        }
    }
}
