use bbs_net::Endpoint;
use serde::{Deserialize, Serialize};

const LONGEST_PASSWORD_NAME: usize = 512;
pub(crate) const SCHEME: &str = "wss://";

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

    pub fn is_built(self) -> bool {
        self == Self::Websocket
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

    pub fn is_built(self) -> bool {
        self == Self::Big5Uao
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
    NoHost,
    HasLogin,
    TooLong,
    NotBuiltYet,
}

impl SiteError {
    pub fn message(self) -> &'static str {
        match self {
            Self::NotEncrypted => "位址要用 wss:// 開頭",
            Self::NoHost => "位址裡沒有主機名稱，或主機名稱有空白",
            Self::HasLogin => "位址裡不能放帳號和密碼",
            Self::TooLong => "位址太長",
            Self::NotBuiltYet => "SSH 和 UTF-8 還沒做好，現在只能用 WebSocket 加 Big5-UAO",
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

    pub fn websocket(address: &str) -> Result<Self, SiteError> {
        Self::new(ConnectionKind::Websocket, Encoding::Big5Uao, address)
    }

    pub fn new(
        connection: ConnectionKind,
        encoding: Encoding,
        address: &str,
    ) -> Result<Self, SiteError> {
        if !connection.is_built() || !encoding.is_built() {
            return Err(SiteError::NotBuiltYet);
        }
        let address = address.trim();
        check(host_and_port(address)?)?;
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
        host_and_port(self.address()).expect("the address was checked")
    }

    pub fn password_name(&self) -> String {
        self.address().to_lowercase()
    }

    pub fn address(&self) -> &str {
        &self.0.address
    }

    pub fn endpoint(&self) -> Endpoint {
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

fn check(host_and_port: &str) -> Result<(), SiteError> {
    if host_and_port.contains('@') {
        return Err(SiteError::HasLogin);
    }
    let has_no_host = host_and_port.is_empty() || host_and_port.starts_with(':');
    let is_not_a_host = |character: char| character.is_whitespace() || character.is_control();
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
