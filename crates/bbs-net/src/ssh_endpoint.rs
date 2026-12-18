const PTT_HOST: &str = "ptt.cc";
const SSH_PORT: u16 = 22;
const PTT_UTF8_USER: &str = "bbsu";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SshEndpoint {
    host: String,
    port: u16,
    user: String,
}

impl SshEndpoint {
    pub fn ptt() -> Self {
        Self::new(PTT_HOST, SSH_PORT, PTT_UTF8_USER)
    }

    pub fn new(host: &str, port: u16, user: &str) -> Self {
        Self {
            host: host.to_owned(),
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
