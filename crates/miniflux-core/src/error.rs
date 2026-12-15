use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("HTTP request failed: {0}")]
    Http(String),

    #[error("Miniflux API error ({status}): {message}")]
    Api { status: u16, message: String },

    #[error("database error: {0}")]
    Db(#[from] sqlx::Error),

    #[error("migration error: {0}")]
    Migrate(#[from] sqlx::migrate::MigrateError),

    #[error("invalid configuration: {0}")]
    Config(String),

    #[error("invalid request: {0}")]
    Validation(String),
}

impl From<reqwest::Error> for CoreError {
    fn from(error: reqwest::Error) -> Self {
        Self::Http(format_reqwest_error(&error))
    }
}

fn format_reqwest_error(error: &reqwest::Error) -> String {
    let mut message = error.to_string();
    let mut source = std::error::Error::source(error);
    while let Some(cause) = source {
        let cause_message = cause.to_string();
        if !message.contains(&cause_message) {
            message.push_str(": ");
            message.push_str(&cause_message);
        }
        source = cause.source();
    }
    message
}

pub type Result<T> = std::result::Result<T, CoreError>;
