//! Error types for the Rule of Two transport.

#[derive(Debug, thiserror::Error)]
pub enum NetError {
    #[error("failed to bind the iroh endpoint: {0}")]
    Bind(String),
    #[error("failed to connect: {0}")]
    Connect(String),
    #[error("connection closed or errored: {0}")]
    Connection(String),
    #[error("stream error: {0}")]
    Stream(String),
    #[error("i/o error: {0}")]
    Io(#[from] std::io::Error),
    #[error("frame error: {0}")]
    Frame(#[from] maul_proto::FrameError),
    #[error("frame payload is not valid JSON: {0}")]
    InvalidJson(#[from] serde_json::Error),
    #[error("the endpoint is closed")]
    EndpointClosed,
}
