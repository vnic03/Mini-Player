use anyhow::anyhow;

#[derive(Debug)]
pub enum ApiError {
    Unauthorized,
    Forbidden(String),
    NotFound,
    Other(anyhow::Error),
}

pub(crate) fn map_reqwest_err(e: reqwest::Error) -> ApiError {
    ApiError::Other(anyhow!(e))
}

pub(crate) fn check_error_code(status: u16) -> Result<(), ApiError> {
    match status {
        401 => Err(ApiError::Unauthorized),
        403 => Err(ApiError::Forbidden(
            "403 Forbidden (Scopes/Device prüfen)".to_string(),
        )),
        404 => Err(ApiError::NotFound),
        _ => Ok(()),
    }
}
