//! This module contains the route definitions for the Kitty Media Server application.

use crate::task_queue::TaskQueueDatabase;

pub mod task;

/// Represents the shared application state, including the task queue database.
pub struct AppState {
    /// The task queue database used for managing tasks.
    pub task_queue: TaskQueueDatabase,
}
