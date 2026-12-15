use thiserror::Error;

#[derive(Debug, Error)]
pub enum OctoError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("zip error: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("invalid apk: {0}")]
    InvalidApk(String),
    #[error("unsupported architecture: {0}")]
    UnsupportedArch(String),
    #[error("not enough memory: need {need} bytes, have {have} bytes")]
    NotEnoughMemory { need: u64, have: u64 },
}

pub type Result<T> = std::result::Result<T, OctoError>;
