use serde::Serialize;

#[derive(Debug, thiserror::Error)]
pub enum BridgeLabError {
    #[error("Parse error: {0}")]
    ParseError(String),

    #[error("File error: {0}")]
    FileError(String),

    #[error("Message not found: {0}")]
    MessageNotFound(String),

    /// A write refused because its destination is the file the text being
    /// written was read from, under whatever name (see
    /// `utils::same_file`): written there, the file would lose what the
    /// text leaves out, while the window still shows it whole. The
    /// frontend tells it by this text (`isOverTabFile`).
    #[error("Not written over the file the text was read from: {0}")]
    OverSourceFile(String),

    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),
}

impl Serialize for BridgeLabError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}
