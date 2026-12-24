use std::fmt;

const ENCRYPTED: &str = "wss://";
const PTT_URL: &str = "wss://ws.ptt.cc/bbs";
const PTT_ORIGIN: &str = "https://term.ptt.cc";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    url: String,
    origin: String,
}

impl Endpoint {
    pub fn ptt() -> Self {
        Self {
            url: PTT_URL.to_owned(),
            origin: PTT_ORIGIN.to_owned(),
        }
    }

    pub fn secure(url: &str, origin: &str) -> Result<Self, EndpointError> {
        let (_, after_scheme) = url
            .split_at_checked(ENCRYPTED.len())
            .filter(|(scheme, _)| scheme.eq_ignore_ascii_case(ENCRYPTED))
            .ok_or(EndpointError::NotEncrypted)?;
        Ok(Self {
            url: format!("{ENCRYPTED}{after_scheme}"),
            origin: origin.to_owned(),
        })
    }

    #[cfg(feature = "test-support")]
    pub fn insecure_for_tests(url: &str, origin: &str) -> Self {
        Self {
            url: url.to_owned(),
            origin: origin.to_owned(),
        }
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    pub fn origin(&self) -> &str {
        &self.origin
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EndpointError {
    NotEncrypted,
}

impl fmt::Display for EndpointError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotEncrypted => write!(f, "only encrypted wss:// sites are allowed"),
        }
    }
}

impl std::error::Error for EndpointError {}
