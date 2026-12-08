//! This module defines the `AuthContext` enum, which is inserted into the request extensions to indicate whether a request is authenticated or not.

use actix_web::HttpResponse;

/// Represents the context of an authorized request, containing the authorization token.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AuthContext {
    /// Represents an authenticated request with the provided token.
    Authenticated {
        /// The authorization token associated with the authenticated request.
        token: String,
    },
    /// Represents an unauthorized request.
    Forbidden,
    /// Represents a request that is not authenticated.
    Not,
}

impl AuthContext {
    /// Converts the [`AuthContext`] into an [`HttpResponse`] if the request is not authenticated or forbidden.
    pub fn to_response_error(&self) -> Option<HttpResponse> {
        match self {
            AuthContext::Authenticated { .. } => None,
            AuthContext::Forbidden => Some(HttpResponse::Forbidden().finish()),
            AuthContext::Not => Some(HttpResponse::Unauthorized().finish()),
        }
    }
}
