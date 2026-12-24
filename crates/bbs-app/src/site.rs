use std::ops::Not;

use bbs_net::{Endpoint, SshEndpoint, Target};
use serde::{Deserialize, Serialize};

const LONGEST_PASSWORD_NAME: usize = 512;
pub(crate) const SCHEME: &str = "wss://";
const SSH_SCHEME: &str = "ssh://";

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
    BadPort,
    HasLogin,
    TooLong,
}

impl SiteError {
    pub fn message(self) -> &'static str {
        match self {
            Self::NotEncrypted => "WebSocket 的位址要用 wss:// 開頭",
            Self::NotSsh => "SSH 的位址要用 ssh:// 開頭",
            Self::NoAccount => "SSH 的位址要寫帳號，例如 ssh://bbsu@ptt.cc",
            Self::NoHost => "位址裡沒有主機名稱，或主機名稱有空白。IPv6 要放在 [ ] 裡",
            Self::BadPort => "埠號要是 1 到 65535 的數字",
            Self::HasLogin => "位址裡不能放帳號和密碼",
            Self::TooLong => "位址太長",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoginError {
    AccountNotTypeable,
    NoAccount,
}

impl LoginError {
    pub fn message(self) -> &'static str {
        match self {
            Self::AccountNotTypeable => "BBS 帳號只能用半形的英文字母、數字和符號，不能有空格",
            Self::NoAccount => "要自動登入就要填 BBS 帳號",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Fields", into = "Fields")]
pub struct Site {
    fields: Fields,
    host: String,
    target: Target,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Fields {
    connection: ConnectionKind,
    address: String,
    encoding: Encoding,
    #[serde(skip_serializing_if = "String::is_empty")]
    bbs_account: String,
    #[serde(skip_serializing_if = "Not::not")]
    auto_login: bool,
}

impl Default for Fields {
    fn default() -> Self {
        Self {
            connection: ConnectionKind::default(),
            address: Endpoint::ptt().url().to_owned(),
            encoding: Encoding::default(),
            bbs_account: String::new(),
            auto_login: false,
        }
    }
}

impl Site {
    pub fn ptt() -> Self {
        let fields = Fields::default();
        Self::new(fields.connection, fields.encoding, &fields.address)
            .expect("PTT's address is valid")
    }

    pub fn ptt_ssh() -> Self {
        let ptt = SshEndpoint::ptt();
        let address = format!("{SSH_SCHEME}{}@{}", ptt.user(), ptt.host());
        Self::new(ConnectionKind::Ssh, Encoding::Utf8, &address)
            .expect("PTT's SSH address is valid")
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
        let (host, target) = match connection {
            ConnectionKind::Websocket => {
                let host = host_and_port(address)?;
                check(host)?;
                let endpoint = websocket_endpoint(address, host)?;
                (host.to_owned(), Target::WebSocket(endpoint))
            }
            ConnectionKind::Ssh => {
                let endpoint = ssh_endpoint(address)?;
                (endpoint.host().to_owned(), Target::Ssh(endpoint))
            }
        };
        let site = Self {
            fields: Fields {
                connection,
                address: address.to_owned(),
                encoding,
                bbs_account: String::new(),
                auto_login: false,
            },
            host,
            target,
        };
        if site.password_name().len() > LONGEST_PASSWORD_NAME {
            return Err(SiteError::TooLong);
        }
        Ok(site)
    }

    pub fn with_login(mut self, account: &str, logs_in: bool) -> Result<Self, LoginError> {
        if !can_be_an_account(account) {
            return Err(LoginError::AccountNotTypeable);
        }
        if logs_in && account.is_empty() {
            return Err(LoginError::NoAccount);
        }
        self.fields.bbs_account = account.to_owned();
        self.fields.auto_login = logs_in;
        Ok(self)
    }

    pub fn account(&self) -> &str {
        &self.fields.bbs_account
    }

    pub fn logs_in(&self) -> bool {
        self.fields.auto_login
    }

    pub fn stop_logging_in(&mut self) {
        self.fields.auto_login = false;
    }

    pub fn is_the_same_connection_as(&self, other: &Self) -> bool {
        let connection = |site: &Self| (site.connection(), site.encoding());
        connection(self) == connection(other) && self.address() == other.address()
    }

    pub fn connection(&self) -> ConnectionKind {
        self.fields.connection
    }

    pub fn encoding(&self) -> Encoding {
        self.fields.encoding
    }

    pub fn host(&self) -> &str {
        &self.host
    }

    pub fn password_name(&self) -> String {
        self.address().to_lowercase()
    }

    pub fn address(&self) -> &str {
        &self.fields.address
    }

    pub fn target(&self) -> Target {
        self.target.clone()
    }
}

fn can_be_an_account(text: &str) -> bool {
    text.chars().all(|character| character.is_ascii_graphic())
}

fn websocket_endpoint(address: &str, host: &str) -> Result<Endpoint, SiteError> {
    let ptt = Endpoint::ptt();
    let origin = if host_and_port(ptt.url()).is_ok_and(|ptt| ptt.eq_ignore_ascii_case(host)) {
        ptt.origin().to_owned()
    } else {
        format!("https://{host}")
    };
    Endpoint::secure(address, &origin).map_err(|_| SiteError::NotEncrypted)
}

fn after<'a>(scheme: &str, address: &'a str) -> Option<&'a str> {
    let (start, rest) = address.split_at_checked(scheme.len())?;
    start.eq_ignore_ascii_case(scheme).then_some(rest)
}

pub(crate) fn without_a_scheme_before_another(address: &str) -> &str {
    after(SCHEME, address.trim())
        .map(str::trim_start)
        .filter(|rest| after(SCHEME, rest).is_some() || after(SSH_SCHEME, rest).is_some())
        .unwrap_or(address)
}

fn host_and_port(address: &str) -> Result<&str, SiteError> {
    let rest = after(SCHEME, address).ok_or(SiteError::NotEncrypted)?;
    Ok(rest.split(['/', '?', '#']).next().unwrap_or_default())
}

fn ssh_endpoint(address: &str) -> Result<SshEndpoint, SiteError> {
    let rest = after(SSH_SCHEME, address).ok_or(SiteError::NotSsh)?;
    let (account, host_and_port) = rest.split_once('@').ok_or(SiteError::NoAccount)?;
    if account.contains(':') {
        return Err(SiteError::HasLogin);
    }
    if account.is_empty() || account.contains(is_not_a_host) {
        return Err(SiteError::NoAccount);
    }
    let (host, port) = split_port(host_and_port)?;
    let is_not_a_name = |character: char| is_not_a_host(character) || "/?#@".contains(character);
    if host.contains(is_not_a_name) {
        return Err(SiteError::NoHost);
    }
    let port = port.unwrap_or(SshEndpoint::DEFAULT_PORT);
    Ok(SshEndpoint::new(host, port, account))
}

fn split_port(host_and_port: &str) -> Result<(&str, Option<u16>), SiteError> {
    let (host, port) = match host_and_port.strip_prefix('[') {
        Some(rest) => rest.split_once(']').ok_or(SiteError::NoHost)?,
        None => {
            let end = host_and_port.rfind(':').unwrap_or(host_and_port.len());
            let (host, port) = host_and_port.split_at(end);
            if host.contains(':') {
                return Err(SiteError::NoHost);
            }
            (host, port)
        }
    };
    if host.is_empty() || host.contains(['[', ']']) {
        return Err(SiteError::NoHost);
    }
    if port.is_empty() {
        return Ok((host, None));
    }
    let port = port
        .strip_prefix(':')
        .filter(|port| port.bytes().all(|byte| byte.is_ascii_digit()))
        .and_then(|port| port.parse().ok())
        .filter(|port| *port > 0)
        .ok_or(SiteError::BadPort)?;
    Ok((host, Some(port)))
}

fn is_not_a_host(character: char) -> bool {
    character.is_whitespace() || character.is_control()
}

fn check(host_and_port: &str) -> Result<(), SiteError> {
    if host_and_port.contains('@') {
        return Err(SiteError::HasLogin);
    }
    if host_and_port.contains(is_not_a_host) {
        return Err(SiteError::NoHost);
    }
    split_port(host_and_port)?;
    Ok(())
}

impl TryFrom<Fields> for Site {
    type Error = &'static str;

    fn try_from(fields: Fields) -> Result<Self, Self::Error> {
        let site = Self::new(fields.connection, fields.encoding, &fields.address)
            .map_err(SiteError::message)?;
        let has_an_account = !fields.bbs_account.is_empty();
        Ok(site
            .clone()
            .with_login(&fields.bbs_account, fields.auto_login && has_an_account)
            .unwrap_or(site))
    }
}

impl From<Site> for Fields {
    fn from(site: Site) -> Self {
        site.fields
    }
}
