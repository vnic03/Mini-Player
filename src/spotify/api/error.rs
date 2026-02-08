use anyhow::anyhow;

pub const NO_DEVICE_MSG: &str =
    "No Spotify Connect device available. Open Spotify on a device and start playback once.";

#[derive(Debug)]
pub enum ApiError {
    Unauthorized,
    Forbidden(String),
    NotFound,
    NoDeviceAvailable,
    Other(anyhow::Error),
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ApiError::NoDeviceAvailable => write!(f, "{NO_DEVICE_MSG}"),
            ApiError::Forbidden(msg) => write!(f, "{msg}"),
            ApiError::Unauthorized => write!(f, "Unauthorized"),
            ApiError::NotFound => write!(f, "Not found"),
            ApiError::Other(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for ApiError {}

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
