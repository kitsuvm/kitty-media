//! This module contains the implementation of the authorization middleware for [`actix_web`].

use std::sync::Arc;

use actix_web::{
    Error, HttpMessage,
    dev::{Service, ServiceRequest, ServiceResponse, forward_ready},
    http::header,
};
use futures_util::future::LocalBoxFuture;

use crate::middleware::authorization::{AuthContext, Credentials};

/// The middleware itself, which checks for the presence of a valid authorization token in incoming requests.
pub struct AuthMiddleware<S> {
    /// The inner service that this middleware wraps.
    pub(super) service: S,
    /// The expected authorization token that incoming requests must provide.
    pub(super) credentials: Arc<Credentials>,
}

impl<S, B> Service<ServiceRequest> for AuthMiddleware<S>
where
    S: Service<ServiceRequest, Response = ServiceResponse<B>, Error = Error>,
    S::Future: 'static,
    B: 'static,
{
    type Response = ServiceResponse<B>;
    type Error = Error;
    type Future = LocalBoxFuture<'static, Result<Self::Response, Self::Error>>;

    forward_ready!(service);

    fn call(&self, req: ServiceRequest) -> Self::Future {
        req.extensions_mut().insert(
            if let Some(token) = req
                .headers()
                .get(header::AUTHORIZATION)
                .and_then(|auth_header| auth_header.to_str().ok())
                && let Some(permissions) = self.credentials.authenticate(token)
            {
                AuthContext::Authenticated { permissions }
            } else {
                AuthContext::Not
            },
        );

        Box::pin(self.service.call(req))
    }
}
