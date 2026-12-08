//! This module defines the `AuthContext` enum, which is inserted into the request extensions to indicate whether a request is authenticated or not.

use std::{collections::HashMap, sync::Arc};

use actix_web::HttpResponse;
use kitty_media_wire::ServerTask;

use crate::middleware::authorization::Permission;

/// Represents the context of an authorized request, containing the authorization token.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AuthContext {
    /// Represents an authenticated request with the provided token.
    Authenticated {
        permissions: Arc<HashMap<String, Permission>>,
    },
    /// Represents a request that is not authenticated.
    Not,
}

impl AuthContext {
    /// Checks if the request is authenticated.
    pub fn is_authenticated(&self) -> Result<(), HttpResponse> {
        match self {
            AuthContext::Authenticated { .. } => Ok(()),
            _ => Err(HttpResponse::Unauthorized().finish()),
        }
    }

    /// Checks if the request has the necessary permissions to execute the specified task.
    pub fn can_execute(&self, task: &ServerTask) -> Result<(), HttpResponse> {
        let input_repo = task.input().map(|(v, _)| v).map_err(|e| {
            tracing::warn!("Invalid task input: {task:?}");
            HttpResponse::BadRequest().json(e)
        })?;

        let output_repo = task.output().map(|(v, _)| v).map_err(|e| {
            tracing::warn!("Invalid task output: {task:?}");
            HttpResponse::BadRequest().json(e)
        })?;

        self.can_operate(&input_repo, &output_repo)
    }

    /// Checks if the request has read and write permissions for the specified repositories.
    pub fn can_operate(
        &self,
        read_repository: &str,
        write_repository: &str,
    ) -> Result<(), HttpResponse> {
        self.can_read(read_repository)?;
        self.can_write(write_repository)
    }

    /// Checks if the request has write permission for the specified repository.
    pub fn can_read(&self, repository: &str) -> Result<(), HttpResponse> {
        match self {
            AuthContext::Authenticated { permissions } => permissions
                .get(repository)
                .and_then(|p| {
                    if p.contains(Permission::READ) {
                        Some(())
                    } else {
                        None
                    }
                })
                .ok_or_else(|| HttpResponse::Forbidden().finish()),
            _ => Err(HttpResponse::Unauthorized().finish()),
        }
    }

    /// Checks if the authenticated context has write permission for the specified repository.
    pub fn can_write(&self, repository: &str) -> Result<(), HttpResponse> {
        match self {
            AuthContext::Authenticated { permissions } => permissions
                .get(repository)
                .and_then(|p| {
                    if p.contains(Permission::WRITE) {
                        Some(())
                    } else {
                        None
                    }
                })
                .ok_or_else(|| HttpResponse::Forbidden().finish()),
            _ => Err(HttpResponse::Unauthorized().finish()),
        }
    }
}
