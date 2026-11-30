//! This module contains the implementation of the authorization middleware for [`actix_web`].

use actix_web::{
    Error, HttpMessage,
    dev::{Service, ServiceRequest, ServiceResponse, forward_ready},
    http::header,
};
use futures_util::future::LocalBoxFuture;

use crate::http_server::middleware::authorization::AuthContext;

/// The middleware itself, which checks for the presence of a valid authorization token in incoming requests.
pub struct AuthMiddleware<S> {
    /// The inner service that this middleware wraps.
    pub(super) service: S,
    /// The expected authorization token that incoming requests must provide.
    pub(super) token: String,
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
        let is_authorized = req
            .headers()
            .get(header::AUTHORIZATION)
            .is_some_and(|auth_header| auth_header == self.token.as_str());

        req.extensions_mut().insert(if is_authorized {
            AuthContext::Authenticated {
                token: self.token.clone(),
            }
        } else {
            AuthContext::Not
        });

        let fut = self.service.call(req);

        Box::pin(async move { fut.await })
    }
}
