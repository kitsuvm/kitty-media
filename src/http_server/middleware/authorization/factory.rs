//! This module provides the factory for creating instances of the [`AuthMiddleware`].

use actix_web::{
    Error,
    dev::{Service, ServiceRequest, ServiceResponse, Transform},
};
use futures_util::future::{Ready, ready};

use crate::http_server::middleware::authorization::middleware::AuthMiddleware;

/// The factory for creating instances of the [`AuthMiddleware`].
pub struct AuthMiddlewareFactory {
    /// The expected authorization token that incoming requests must provide.
    pub token: String,
}

impl<S, B> Transform<S, ServiceRequest> for AuthMiddlewareFactory
where
    S: Service<ServiceRequest, Response = ServiceResponse<B>, Error = Error>,
    S::Future: 'static,
    B: 'static,
{
    type Response = ServiceResponse<B>;
    type Error = actix_web::Error;
    type InitError = ();
    type Transform = AuthMiddleware<S>;
    type Future = Ready<Result<Self::Transform, Self::InitError>>;

    fn new_transform(&self, service: S) -> Self::Future {
        ready(Ok(AuthMiddleware {
            service,
            token: self.token.clone(),
        }))
    }
}
