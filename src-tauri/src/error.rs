use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("Something went wrong saving your data: {0}")]
    Db(String),
    #[error("Couldn't read or write a file: {0}")]
    Io(String),
    #[error("{0} wasn't found")]
    NotFound(String),
    #[error("{0}")]
    Invalid(String),
    #[error("{message}")]
    Engine { kind: &'static str, message: String },
}

impl From<crate::engines::EngineError> for AppError {
    fn from(err: crate::engines::EngineError) -> Self {
        AppError::Engine { kind: err.kind(), message: err.message() }
    }
}

impl From<rusqlite::Error> for AppError {
    fn from(err: rusqlite::Error) -> Self {
        AppError::Db(err.to_string())
    }
}

impl From<std::io::Error> for AppError {
    fn from(err: std::io::Error) -> Self {
        AppError::Io(err.to_string())
    }
}

impl serde::Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeStruct;
        let kind = match self {
            AppError::Db(_) => "db",
            AppError::Io(_) => "io",
            AppError::NotFound(_) => "notfound",
            AppError::Invalid(_) => "invalid",
            AppError::Engine { kind, .. } => kind,
        };
        let mut s = serializer.serialize_struct("AppError", 2)?;
        s.serialize_field("kind", kind)?;
        s.serialize_field("message", &self.to_string())?;
        s.end()
    }
}

pub type AppResult<T> = Result<T, AppError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serialize_not_found_error() {
        let err = AppError::NotFound("Chapter 3".into());
        let json = serde_json::to_string(&err).expect("serialization failed");
        assert_eq!(json, r#"{"kind":"notfound","message":"Chapter 3 wasn't found"}"#);
    }

    #[test]
    fn from_io_error_produces_io_variant() {
        let io_err = std::io::Error::new(std::io::ErrorKind::NotFound, "file missing");
        let app_err: AppError = io_err.into();
        match app_err {
            AppError::Io(msg) => assert!(msg.contains("file missing")),
            other => panic!("expected Io variant, got {:?}", other),
        }
    }
}
