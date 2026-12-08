use std::collections::BTreeMap;

use actix_web::{HttpResponse, delete, get, post, web};
use kitty_media_wire::{ServerError, ServerTask};
use serde::Deserialize;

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
        Ok(v) => HttpResponse::Created().body(v.to_string()),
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
        Ok(_) => HttpResponse::NoContent().finish(),
        Err(e) => {
            tracing::error!("Failed to delete task: {e}");
            HttpResponse::InternalServerError().finish()
        }
    }
}

#[get("/task/{id}")]
/// Handles the retrieval of a task by its ID.
async fn get_task(
    task_id: web::Path<i64>,
    state: web::Data<AppState>,
    auth: web::ReqData<AuthContext>,
) -> HttpResponse {
    let task_id = task_id.into_inner();

    if let Err(e) = auth.is_authenticated() {
        return e;
    }

    let task = match state.task_queue.get(task_id).await {
        Ok(Some(t)) => t,
        Ok(None) => return HttpResponse::NotFound().finish(),
        Err(e) => {
            tracing::error!("Failed to retrieve task: {e}");
            return HttpResponse::InternalServerError().finish();
        }
    };

    HttpResponse::Ok().json(task)
}

/// Query parameters for listing tasks.
#[derive(Deserialize)]
struct TaskListQuery {
    offset: Option<i64>,
    limit: Option<u64>,
}

/// Handles the listing of tasks with optional pagination.
#[get("/tasks")]
async fn list_tasks(
    query: web::Query<TaskListQuery>,
    state: web::Data<AppState>,
    auth: web::ReqData<AuthContext>,
) -> HttpResponse {
    if let Err(e) = auth.is_authenticated() {
        return e;
    }

    let limit = query.limit.unwrap_or(10);

    if limit > 100 {
        tracing::warn!("Limit exceeded: {limit}. Maximum allowed is 100.");
        return HttpResponse::BadRequest().json(ServerError::LIMIT_EXCEEDED);
    }

    match state.task_queue.list(limit, query.offset).await {
        Ok(tasks) => {
            let tasks: BTreeMap<i64, ServerTask> =
                BTreeMap::from_iter(tasks.into_iter().filter_map(|(i, task)| {
                    task.inspect_err(|e| tracing::warn!("Failed to list task {i}: {e}"))
                        .ok()
                        .map(|t| (i, t))
                }));

            HttpResponse::Ok().json(tasks)
        }
        Err(e) => {
            tracing::error!("Failed to list tasks: {e}");
            HttpResponse::InternalServerError().finish()
        }
    }
}
