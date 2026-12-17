use bbs_net::Endpoint;
use serde::{Deserialize, Serialize};

const SCHEME: &str = "wss://";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ConnectionKind {
    #[default]
    Websocket,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Encoding {
    #[default]
    #[serde(rename = "big5-uao")]
    Big5Uao,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddressError {
    NotEncrypted,
    NoHost,
    HasLogin,
}

impl AddressError {
    pub fn message(self) -> &'static str {
        match self {
            Self::NotEncrypted => "位址要用 wss:// 開頭",
            Self::NoHost => "位址裡沒有主機名稱，或主機名稱有空白",
            Self::HasLogin => "位址裡不能放帳號和密碼",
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

    pub fn websocket(address: &str) -> Result<Self, AddressError> {
        let address = address.trim();
        check(host_and_port(address)?)?;
        Ok(Self(Fields {
            address: address.to_owned(),
            ..Fields::default()
        }))
    }

    pub fn address(&self) -> &str {
        &self.0.address
    }

    pub fn endpoint(&self) -> Endpoint {
        let ptt = Endpoint::ptt();
        let host = host_and_port(self.address()).expect("the address was checked");
        let origin = if host_and_port(ptt.url()).is_ok_and(|ptt| ptt.eq_ignore_ascii_case(host)) {
            ptt.origin().to_owned()
        } else {
            format!("https://{host}")
        };
        Endpoint::secure(self.address(), &origin).expect("the address was checked")
    }
}

fn host_and_port(address: &str) -> Result<&str, AddressError> {
    let rest = address
        .split_at_checked(SCHEME.len())
        .filter(|(scheme, _)| scheme.eq_ignore_ascii_case(SCHEME))
        .map(|(_, rest)| rest)
        .ok_or(AddressError::NotEncrypted)?;
    Ok(rest.split(['/', '?', '#']).next().unwrap_or_default())
}

fn check(host_and_port: &str) -> Result<(), AddressError> {
    if host_and_port.contains('@') {
        return Err(AddressError::HasLogin);
    }
    let has_no_host = host_and_port.is_empty() || host_and_port.starts_with(':');
    let is_not_a_host = |character: char| character.is_whitespace() || character.is_control();
    if has_no_host || host_and_port.contains(is_not_a_host) {
        return Err(AddressError::NoHost);
    }
    Ok(())
}

impl TryFrom<Fields> for Site {
    type Error = &'static str;

    fn try_from(fields: Fields) -> Result<Self, Self::Error> {
        match fields.connection {
            ConnectionKind::Websocket => Self::websocket(&fields.address)
                .map(|site| {
                    Self(Fields {
                        encoding: fields.encoding,
                        ..site.0
                    })
                })
                .map_err(AddressError::message),
        }
    }
}

impl From<Site> for Fields {
    fn from(site: Site) -> Self {
        site.0
    }
}
