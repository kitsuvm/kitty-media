use actix_web::{HttpResponse, delete, post, web};
use kitty_media_wire::ServerTask;

use crate::{middleware::authorization::AuthContext, routes::AppState};

/// Handles the creation of a new task.
#[post("/task")]
async fn create_task(
    task: web::Json<ServerTask>,
    state: web::Data<AppState>,
    auth: web::ReqData<AuthContext>,
) -> HttpResponse {
    if let Err(e) = auth.can_execute(&task) {
        return e;
    }

    match state.task_queue.insert(&task).await {
        Ok(v) => HttpResponse::Ok().body(v.to_string()),
        Err(e) => {
            tracing::error!("Failed to insert task: {e}");
            HttpResponse::InternalServerError().finish()
        }
    }
}

/// Handles the deletion of a task by its ID.
#[delete("/task/{id}")]
async fn delete_task(
    task_id: web::Path<i64>,
    state: web::Data<AppState>,
    auth: web::ReqData<AuthContext>,
) -> HttpResponse {
    let task_id = task_id.into_inner();

    let task = match state.task_queue.get(task_id).await {
        Ok(Some(t)) => t,
        Ok(None) => return HttpResponse::NotFound().finish(),
        Err(e) => {
            tracing::error!("Failed to retrieve task: {e}");
            return HttpResponse::InternalServerError().finish();
        }
    };

    if let Err(e) = auth.can_execute(&task) {
        return e;
    }

    match state.task_queue.delete(task_id).await {
        Ok(_) => HttpResponse::Ok().finish(),
        Err(e) => {
            tracing::error!("Failed to delete task: {e}");
            HttpResponse::InternalServerError().finish()
        }
    }
}
