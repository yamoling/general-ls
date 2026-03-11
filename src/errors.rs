/// Errors that can occur while parsing a problem instance.
#[derive(Debug)]
pub enum ParseError {
    /// An I/O error occurred while reading the file.
    Io(String, std::io::Error),
    /// The JSON could not be deserialized.
    Json(String),
    /// The data is internally inconsistent.
    Inconsistent(String),
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ParseError::Io(path, e) => write!(f, "I/O error reading '{}': {}", path, e),
            ParseError::Json(msg) => write!(f, "JSON parse error: {}", msg),
            ParseError::Inconsistent(msg) => write!(f, "Inconsistent TSP data: {}", msg),
        }
    }
}

impl std::error::Error for ParseError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ParseError::Io(_, e) => Some(e),
            _ => None,
        }
    }
}
