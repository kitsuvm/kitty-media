//! This module provides the factory for creating instances of the [`AuthMiddleware`].

use std::sync::Arc;

use actix_web::dev::{Service, ServiceRequest, ServiceResponse, Transform};
use futures_util::future::{Ready, ready};

use crate::{
    config::Config,
    middleware::authorization::{Credentials, Error, middleware::AuthMiddleware},
};

/// The factory for creating instances of the [`AuthMiddleware`].
#[derive(Debug, Clone)]
pub struct AuthMiddlewareFactory {
    /// The expected authorization token that incoming requests must provide.
    pub credentials: Arc<Credentials>,
}

impl TryFrom<&Config> for AuthMiddlewareFactory {
    type Error = Error;

    fn try_from(value: &Config) -> Result<Self, Self::Error> {
        Ok(Self {
            credentials: Arc::new(Credentials::try_from(value)?),
        })
    }
}

impl<S, B> Transform<S, ServiceRequest> for AuthMiddlewareFactory
where
    S: Service<ServiceRequest, Response = ServiceResponse<B>, Error = actix_web::Error>,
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
            credentials: self.credentials.clone(),
        }))
    }
}
