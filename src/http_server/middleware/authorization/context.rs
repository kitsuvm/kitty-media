//! This module defines the `AuthContext` enum, which is inserted into the request extensions to indicate whether a request is authenticated or not.

/// Represents the context of an authorized request, containing the authorization token.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AuthContext {
    /// Represents an authenticated request with the provided token.
    Authenticated {
        /// The authorization token associated with the authenticated request.
        token: String,
    },
    /// Represents a request that is not authenticated.
    Not,
}
