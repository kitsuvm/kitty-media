//! This module defines the `AuthContext` enum, which is inserted into the request extensions to indicate whether a request is authenticated or not.

use std::{collections::HashMap, sync::Arc};

use actix_web::HttpResponse;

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
