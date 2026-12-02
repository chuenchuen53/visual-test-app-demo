use crate::error::AppError;
use axum::extract::{FromRequest, Request};
use axum::response::IntoResponse;
use serde::de::DeserializeOwned;

pub struct JsonBody<T>(pub T);

impl<T, S> FromRequest<S> for JsonBody<T>
where
    T: DeserializeOwned,
    S: Send + Sync,
{
    type Rejection = AppError;

    async fn from_request(request: Request, state: &S) -> Result<Self, Self::Rejection> {
        match axum::Json::<T>::from_request(request, state).await {
            Ok(axum::Json(value)) => Ok(Self(value)),
            Err(rejection) => {
                let response = rejection.into_response();
                if response.status() == axum::http::StatusCode::PAYLOAD_TOO_LARGE {
                    Err(AppError::payload_too_large(
                        "The JSON body exceeds the size limit.",
                    ))
                } else {
                    Err(AppError::bad_request("The request body is not valid JSON."))
                }
            }
        }
    }
}
