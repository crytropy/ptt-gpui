use bbs_net::{Endpoint, SshEndpoint, Target};
use serde::{Deserialize, Serialize};

const LONGEST_PASSWORD_NAME: usize = 512;
pub(crate) const SCHEME: &str = "wss://";
const SSH_SCHEME: &str = "ssh://";
const SSH_PORT: u16 = 22;
const PTT_OVER_SSH: &str = "ssh://bbsu@ptt.cc";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ConnectionKind {
    #[default]
    Websocket,
    Ssh,
}

impl ConnectionKind {
    pub const ALL: [Self; 2] = [Self::Websocket, Self::Ssh];

    pub fn name(self) -> &'static str {
        match self {
            Self::Websocket => "WebSocket",
            Self::Ssh => "SSH",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Encoding {
    #[default]
    #[serde(rename = "big5-uao")]
    Big5Uao,
    #[serde(rename = "utf-8")]
    Utf8,
}

impl Encoding {
    pub const ALL: [Self; 2] = [Self::Big5Uao, Self::Utf8];

    pub fn name(self) -> &'static str {
        match self {
            Self::Big5Uao => "Big5-UAO",
            Self::Utf8 => "UTF-8",
        }
    }
}

impl From<Encoding> for bbs_codec::Encoding {
    fn from(encoding: Encoding) -> Self {
        match encoding {
            Encoding::Big5Uao => Self::Big5Uao,
            Encoding::Utf8 => Self::Utf8,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiteError {
    NotEncrypted,
    NotSsh,
    NoAccount,
    NoHost,
    HasLogin,
    TooLong,
}

impl SiteError {
    pub fn message(self) -> &'static str {
        match self {
            Self::NotEncrypted => "WebSocket 的位址要用 wss:// 開頭",
            Self::NotSsh => "SSH 的位址要用 ssh:// 開頭",
            Self::NoAccount => "SSH 的位址要寫帳號，例如 ssh://bbsu@ptt.cc",
            Self::NoHost => "位址裡沒有主機名稱，或主機名稱有空白",
            Self::HasLogin => "位址裡不能放帳號和密碼",
            Self::TooLong => "位址太長",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Fields", into = "Fields")]
pub struct Site(Fields);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Fields {
    connection: ConnectionKind,
    address: String,
    encoding: Encoding,
}

impl Default for Fields {
    fn default() -> Self {
        Self {
            connection: ConnectionKind::default(),
            address: Endpoint::ptt().url().to_owned(),
            encoding: Encoding::default(),
        }
    }
}

impl Site {
    pub fn ptt() -> Self {
        Self(Fields::default())
    }

    pub fn ptt_ssh() -> Self {
        Self(Fields {
            connection: ConnectionKind::Ssh,
            address: PTT_OVER_SSH.to_owned(),
            encoding: Encoding::Utf8,
        })
    }

    pub fn websocket(address: &str) -> Result<Self, SiteError> {
        Self::new(ConnectionKind::Websocket, Encoding::Big5Uao, address)
    }

    pub fn new(
        connection: ConnectionKind,
        encoding: Encoding,
        address: &str,
    ) -> Result<Self, SiteError> {
        let address = address.trim();
        match connection {
            ConnectionKind::Websocket => check(host_and_port(address)?)?,
            ConnectionKind::Ssh => {
                ssh_parts(address)?;
            }
        }
        let site = Self(Fields {
            connection,
            address: address.to_owned(),
            encoding,
        });
        if site.password_name().len() > LONGEST_PASSWORD_NAME {
            return Err(SiteError::TooLong);
        }
        Ok(site)
    }

    pub fn connection(&self) -> ConnectionKind {
        self.0.connection
    }

    pub fn encoding(&self) -> Encoding {
        self.0.encoding
    }

    pub fn host(&self) -> &str {
        match self.connection() {
            ConnectionKind::Websocket => host_and_port(self.address()),
            ConnectionKind::Ssh => ssh_parts(self.address()).map(|parts| parts.host),
        }
        .expect("the address was checked")
    }

    pub fn password_name(&self) -> String {
        self.address().to_lowercase()
    }

    pub fn address(&self) -> &str {
        &self.0.address
    }

    pub fn target(&self) -> Target {
        match self.connection() {
            ConnectionKind::Websocket => Target::WebSocket(self.websocket_endpoint()),
            ConnectionKind::Ssh => {
                let parts = ssh_parts(self.address()).expect("the address was checked");
                let host = parts.host.trim_start_matches('[').trim_end_matches(']');
                Target::Ssh(SshEndpoint::new(host, parts.port, parts.account))
            }
        }
    }

    fn websocket_endpoint(&self) -> Endpoint {
        let ptt = Endpoint::ptt();
        let host = self.host();
        let origin = if host_and_port(ptt.url()).is_ok_and(|ptt| ptt.eq_ignore_ascii_case(host)) {
            ptt.origin().to_owned()
        } else {
            format!("https://{host}")
        };
        Endpoint::secure(self.address(), &origin).expect("the address was checked")
    }
}

fn host_and_port(address: &str) -> Result<&str, SiteError> {
    let rest = address
        .split_at_checked(SCHEME.len())
        .filter(|(scheme, _)| scheme.eq_ignore_ascii_case(SCHEME))
        .map(|(_, rest)| rest)
        .ok_or(SiteError::NotEncrypted)?;
    Ok(rest.split(['/', '?', '#']).next().unwrap_or_default())
}

struct SshParts<'a> {
    account: &'a str,
    host: &'a str,
    port: u16,
}

fn ssh_parts(address: &str) -> Result<SshParts<'_>, SiteError> {
    let rest = address
        .split_at_checked(SSH_SCHEME.len())
        .filter(|(scheme, _)| scheme.eq_ignore_ascii_case(SSH_SCHEME))
        .map(|(_, rest)| rest)
        .ok_or(SiteError::NotSsh)?;
    let (account, host_and_port) = rest.split_once('@').ok_or(SiteError::NoAccount)?;
    if account.contains(':') {
        return Err(SiteError::HasLogin);
    }
    if account.is_empty() || account.contains(is_not_a_host) {
        return Err(SiteError::NoAccount);
    }
    let (host, port) = match host_and_port
        .rsplit_once(':')
        .filter(|_| !host_and_port.ends_with(']'))
    {
        Some((host, port)) => (
            host,
            port.parse()
                .ok()
                .filter(|port| *port > 0)
                .ok_or(SiteError::NoHost)?,
        ),
        None => (host_and_port, SSH_PORT),
    };
    let is_not_a_name = |character: char| is_not_a_host(character) || "/?#@".contains(character);
    if host.is_empty() || host.contains(is_not_a_name) {
        return Err(SiteError::NoHost);
    }
    Ok(SshParts {
        account,
        host,
        port,
    })
}

fn is_not_a_host(character: char) -> bool {
    character.is_whitespace() || character.is_control()
}

fn check(host_and_port: &str) -> Result<(), SiteError> {
    if host_and_port.contains('@') {
        return Err(SiteError::HasLogin);
    }
    let has_no_host = host_and_port.is_empty() || host_and_port.starts_with(':');
    if has_no_host || host_and_port.contains(is_not_a_host) {
        return Err(SiteError::NoHost);
    }
    Ok(())
}

impl TryFrom<Fields> for Site {
    type Error = &'static str;

    fn try_from(fields: Fields) -> Result<Self, Self::Error> {
        Self::new(fields.connection, fields.encoding, &fields.address).map_err(SiteError::message)
    }
}

impl From<Site> for Fields {
    fn from(site: Site) -> Self {
        site.0
    }
}
