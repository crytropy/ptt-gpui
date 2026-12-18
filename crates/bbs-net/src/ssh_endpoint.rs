const PTT_HOST: &str = "ptt.cc";
const PTT_UTF8_USER: &str = "bbsu";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SshEndpoint {
    host: String,
    port: u16,
    user: String,
}

impl SshEndpoint {
    pub const DEFAULT_PORT: u16 = 22;

    pub fn ptt() -> Self {
        Self::new(PTT_HOST, Self::DEFAULT_PORT, PTT_UTF8_USER)
    }

    pub fn new(host: &str, port: u16, user: &str) -> Self {
        Self {
            host: host.to_ascii_lowercase(),
            port,
            user: user.to_owned(),
        }
    }

    pub fn host(&self) -> &str {
        &self.host
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn user(&self) -> &str {
        &self.user
    }
}
