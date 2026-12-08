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
    let input_repo = match task.input() {
        Ok((v, _)) => v,
        Err(e) => {
            tracing::warn!("Invalid task input: {task:?}");
            return HttpResponse::BadRequest().json(e);
        }
    };

    let output_repo = match task.output() {
        Ok((v, _)) => v,
        Err(e) => {
            tracing::warn!("Invalid task output: {task:?}");
            return HttpResponse::BadRequest().json(e);
        }
    };

    if let Err(e) = auth.can_read(&input_repo) {
        tracing::warn!("Unauthorized read to input repository");
        return e;
    }

    if let Err(e) = auth.can_write(&output_repo) {
        tracing::warn!("Unauthorized write to output repository");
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
