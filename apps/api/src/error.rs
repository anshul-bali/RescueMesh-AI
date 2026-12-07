use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use rescuemesh_domain::{ApiErrorResponse, AppError};

pub struct HttpError(pub AppError);

impl From<AppError> for HttpError {
    fn from(value: AppError) -> Self {
        Self(value)
    }
}

impl IntoResponse for HttpError {
    fn into_response(self) -> Response {
        let status =
            StatusCode::from_u16(self.0.status_code()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        let body = Json(ApiErrorResponse {
            code: self.0.code(),
            error: self.0.to_string(),
            status: status.as_u16(),
            request_id: None,
        });
        (status, body).into_response()
    }
}
