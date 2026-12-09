use std::fmt;

/// Source byte span in the original input string.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }
}

/// Severity of a diagnostic emitted during parsing or layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticLevel {
    /// Supported feature rendered with a known approximation.
    Approximate,
    /// Unsupported feature or attribute that was skipped or degraded.
    Unsupported,
}

/// Structured diagnostic for callers that need fallback or auditability.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub level: DiagnosticLevel,
    pub message: String,
    pub span: Option<Span>,
}

impl Diagnostic {
    pub fn approximate(message: impl Into<String>, span: Option<Span>) -> Self {
        Self {
            level: DiagnosticLevel::Approximate,
            message: message.into(),
            span,
        }
    }

    pub fn unsupported(message: impl Into<String>, span: Option<Span>) -> Self {
        Self {
            level: DiagnosticLevel::Unsupported,
            message: message.into(),
            span,
        }
    }
}

/// Errors returned by MathRax parsing, font loading, or layout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    InvalidFont(String),
    MissingMathTable,
    ParseError { message: String, span: Option<Span> },
    ResourceLimitExceeded(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::InvalidFont(msg) => write!(f, "invalid font: {msg}"),
            Error::MissingMathTable => write!(f, "font does not contain an OpenType MATH table"),
            Error::ParseError { message, span } => {
                if let Some(span) = span {
                    write!(f, "parse error at {}..{}: {message}", span.start, span.end)
                } else {
                    write!(f, "parse error: {message}")
                }
            }
            Error::ResourceLimitExceeded(msg) => write!(f, "resource limit exceeded: {msg}"),
        }
    }
}

impl std::error::Error for Error {}
