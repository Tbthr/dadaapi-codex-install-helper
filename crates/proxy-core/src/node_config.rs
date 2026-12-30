use crate::{ProxyNode, ProxyProtocol};
use percent_encoding::percent_decode_str;
use std::fmt;
use thiserror::Error;
use url::Url;
use uuid::Uuid;

#[derive(Clone)]
pub struct SecretValue(String);

impl SecretValue {
    #[must_use]
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for SecretValue {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("SecretValue([REDACTED])")
    }
}

#[derive(Clone)]
pub struct SecretUuid([u8; 16]);

impl SecretUuid {
    #[must_use]
    pub fn as_bytes(&self) -> &[u8; 16] {
        &self.0
    }
}

impl fmt::Debug for SecretUuid {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("SecretUuid([REDACTED])")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VlessSecurity {
    None,
    Tls,
    Reality,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VlessTransport {
    Tcp,
    WebSocket { path: String, host: Option<String> },
    Grpc { service_name: String },
}

#[derive(Debug, Clone)]
pub struct VlessNodeConfig {
    pub server: String,
    pub port: u16,
    pub user_id: SecretUuid,
    pub security: VlessSecurity,
    pub transport: VlessTransport,
    pub server_name: Option<String>,
    pub flow: Option<String>,
    pub client_fingerprint: Option<String>,
    pub reality_public_key: Option<SecretValue>,
    pub reality_short_id: Option<SecretValue>,
    pub reality_spider_x: Option<String>,
    pub allow_insecure: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hysteria2Obfuscation {
    Salamander,
}

#[derive(Debug, Clone)]
pub struct Hysteria2NodeConfig {
    pub server: String,
    pub port: u16,
    pub authentication: SecretValue,
    pub server_name: String,
    pub allow_insecure: bool,
    pub obfuscation: Option<Hysteria2Obfuscation>,
    pub obfuscation_password: Option<SecretValue>,
    pub port_hopping: Option<String>,
    pub certificate_fingerprint: Option<String>,
}

#[derive(Debug, Clone)]
pub enum NodeConnectionConfig {
    Vless(VlessNodeConfig),
    Hysteria2(Hysteria2NodeConfig),
}

#[derive(Debug, Error)]
pub enum NodeConfigError {
    #[error("节点连接配置无效")]
    Invalid,
    #[error("节点连接方式暂不支持")]
    UnsupportedTransport,
    #[error("节点安全配置暂不支持")]
    UnsupportedSecurity,
    #[error("Reality 节点缺少必要参数")]
    IncompleteReality,
    #[error("Hysteria2 混淆配置无效")]
    InvalidHysteria2Obfuscation,
}

pub fn parse_node_connection_config(
    node: &ProxyNode,
) -> Result<NodeConnectionConfig, NodeConfigError> {
    if let Some(result) = try_parse_simple_node_config(node) {
        return result;
    }
    parse_node_connection_config_slow(node)
}

fn try_parse_simple_node_config(
    node: &ProxyNode,
) -> Option<Result<NodeConnectionConfig, NodeConfigError>> {
    let uri = crate::uri_fast::parse_simple_uri(node.uri.expose())?;
    let protocol_matches = match node.protocol {
        ProxyProtocol::Vless => uri.scheme == "vless",
        ProxyProtocol::Hysteria2 => matches!(uri.scheme, "hysteria2" | "hy2"),
    };
    if !protocol_matches || uri.host != node.server || uri.port != node.port {
        return Some(Err(NodeConfigError::Invalid));
    }
    Some(match node.protocol {
        ProxyProtocol::Vless => parse_vless_config_fast(&uri).map(NodeConnectionConfig::Vless),
        ProxyProtocol::Hysteria2 => {
            parse_hysteria2_config_fast(&uri).map(NodeConnectionConfig::Hysteria2)
        }
    })
}

#[derive(Clone, Copy)]
enum QueryKey {
    Security,
    Transport,
    Path,
    Host,
    ServiceName,
    ServiceNameSnake,
    Sni,
    ServerNameCamel,
    Pbk,
    Flow,
    Fp,
    Sid,
    Spx,
    Insecure,
    AllowInsecure,
    Obfs,
    ObfsPassword,
    ObfsPasswordCamel,
    Mport,
    Ports,
    PinSha256,
    PinSha256Snake,
}

const QUERY_KEY_COUNT: usize = 22;

impl QueryKey {
    fn from_name(name: &str) -> Option<Self> {
        match name.len() {
            2 if name.eq_ignore_ascii_case("fp") => Some(Self::Fp),
            3 if name.eq_ignore_ascii_case("sni") => Some(Self::Sni),
            3 if name.eq_ignore_ascii_case("pbk") => Some(Self::Pbk),
            3 if name.eq_ignore_ascii_case("sid") => Some(Self::Sid),
            3 if name.eq_ignore_ascii_case("spx") => Some(Self::Spx),
            4 if name.eq_ignore_ascii_case("type") => Some(Self::Transport),
            4 if name.eq_ignore_ascii_case("path") => Some(Self::Path),
            4 if name.eq_ignore_ascii_case("host") => Some(Self::Host),
            4 if name.eq_ignore_ascii_case("flow") => Some(Self::Flow),
            4 if name.eq_ignore_ascii_case("obfs") => Some(Self::Obfs),
            5 if name.eq_ignore_ascii_case("mport") => Some(Self::Mport),
            5 if name.eq_ignore_ascii_case("ports") => Some(Self::Ports),
            8 if name.eq_ignore_ascii_case("security") => Some(Self::Security),
            8 if name.eq_ignore_ascii_case("insecure") => Some(Self::Insecure),
            9 if name.eq_ignore_ascii_case("pinSHA256") => Some(Self::PinSha256),
            10 if name.eq_ignore_ascii_case("serverName") => Some(Self::ServerNameCamel),
            10 if name.eq_ignore_ascii_case("pin_sha256") => Some(Self::PinSha256Snake),
            11 if name.eq_ignore_ascii_case("serviceName") => Some(Self::ServiceName),
            12 if name.eq_ignore_ascii_case("service_name") => Some(Self::ServiceNameSnake),
            12 if name.eq_ignore_ascii_case("obfsPassword") => Some(Self::ObfsPasswordCamel),
            13 if name.eq_ignore_ascii_case("obfs-password") => Some(Self::ObfsPassword),
            13 if name.eq_ignore_ascii_case("allowInsecure") => Some(Self::AllowInsecure),
            _ => None,
        }
    }

    fn index(self) -> usize {
        self as usize
    }
}

struct QueryValues<'a> {
    slots: [Option<std::borrow::Cow<'a, str>>; QUERY_KEY_COUNT],
}

impl<'a> QueryValues<'a> {
    fn parse(query: &'a str) -> Self {
        let mut values = Self {
            slots: std::array::from_fn(|_| None),
        };
        for (name, value) in url::form_urlencoded::parse(query.as_bytes()) {
            let Some(key) = QueryKey::from_name(name.as_ref()) else {
                continue;
            };
            let slot = &mut values.slots[key.index()];
            if slot.is_none() {
                *slot = Some(value);
            }
        }
        values
    }

    fn get(&self, key: QueryKey) -> Option<&str> {
        self.slots[key.index()].as_deref()
    }

    fn take(&mut self, key: QueryKey) -> Option<String> {
        self.slots[key.index()]
            .take()
            .map(std::borrow::Cow::into_owned)
    }
}

fn parse_vless_config_fast(
    uri: &crate::uri_fast::SimpleUri<'_>,
) -> Result<VlessNodeConfig, NodeConfigError> {
    let server = uri.host.to_owned();
    let port = uri.port;
    let user_id = Uuid::parse_str(uri.username).map_err(|_| NodeConfigError::Invalid)?;
    let mut query = QueryValues::parse(uri.query);
    let security = match query.get(QueryKey::Security) {
        None => VlessSecurity::None,
        Some(value) if value.is_empty() || value.eq_ignore_ascii_case("none") => {
            VlessSecurity::None
        }
        Some(value) if value.eq_ignore_ascii_case("tls") => VlessSecurity::Tls,
        Some(value) if value.eq_ignore_ascii_case("reality") => VlessSecurity::Reality,
        Some(_) => return Err(NodeConfigError::UnsupportedSecurity),
    };
    let transport_code = match query.get(QueryKey::Transport) {
        None => 0_u8,
        Some(value) if value.eq_ignore_ascii_case("tcp") || value.eq_ignore_ascii_case("raw") => 0,
        Some(value)
            if value.eq_ignore_ascii_case("ws") || value.eq_ignore_ascii_case("websocket") =>
        {
            1
        }
        Some(value) if value.eq_ignore_ascii_case("grpc") => 2,
        Some(_) => return Err(NodeConfigError::UnsupportedTransport),
    };
    let transport = match transport_code {
        0 => VlessTransport::Tcp,
        1 => VlessTransport::WebSocket {
            path: query.take(QueryKey::Path).unwrap_or_else(|| "/".to_owned()),
            host: query.take(QueryKey::Host),
        },
        _ => VlessTransport::Grpc {
            service_name: query
                .take(QueryKey::ServiceName)
                .or_else(|| query.take(QueryKey::ServiceNameSnake))
                .unwrap_or_default(),
        },
    };
    let server_name = query
        .take(QueryKey::Sni)
        .or_else(|| query.take(QueryKey::ServerNameCamel));
    let reality_public_key = query.take(QueryKey::Pbk).map(SecretValue);
    if security == VlessSecurity::Reality
        && (reality_public_key.is_none() || server_name.as_deref().unwrap_or_default().is_empty())
    {
        return Err(NodeConfigError::IncompleteReality);
    }
    let flow = query.take(QueryKey::Flow).filter(|value| !value.is_empty());
    let client_fingerprint = query.take(QueryKey::Fp).filter(|value| !value.is_empty());
    let reality_short_id = query
        .take(QueryKey::Sid)
        .filter(|value| !value.is_empty())
        .map(SecretValue);
    let reality_spider_x = query.take(QueryKey::Spx).filter(|value| !value.is_empty());
    let allow_insecure = query.get(QueryKey::Insecure).is_some_and(query_truthy)
        || query.get(QueryKey::AllowInsecure).is_some_and(query_truthy);
    Ok(VlessNodeConfig {
        server,
        port,
        user_id: SecretUuid(*user_id.as_bytes()),
        security,
        transport,
        server_name,
        flow,
        client_fingerprint,
        reality_public_key,
        reality_short_id,
        reality_spider_x,
        allow_insecure,
    })
}

fn parse_hysteria2_config_fast(
    uri: &crate::uri_fast::SimpleUri<'_>,
) -> Result<Hysteria2NodeConfig, NodeConfigError> {
    let server = uri.host.to_owned();
    let port = uri.port;
    let mut authentication = decode_component(uri.username)?;
    if let Some(password) = uri.password {
        let password = decode_component(password)?;
        authentication.push(':');
        authentication.push_str(&password);
    }
    if authentication.is_empty() {
        return Err(NodeConfigError::Invalid);
    }
    let mut query = QueryValues::parse(uri.query);
    let obfuscation = match query.get(QueryKey::Obfs) {
        None => None,
        Some(value) if value.is_empty() || value.eq_ignore_ascii_case("none") => None,
        Some(value) if value.eq_ignore_ascii_case("salamander") => {
            Some(Hysteria2Obfuscation::Salamander)
        }
        Some(_) => return Err(NodeConfigError::InvalidHysteria2Obfuscation),
    };
    let obfuscation_password = query
        .take(QueryKey::ObfsPassword)
        .or_else(|| query.take(QueryKey::ObfsPasswordCamel))
        .filter(|value| !value.is_empty())
        .map(SecretValue);
    if obfuscation.is_some() && obfuscation_password.is_none() {
        return Err(NodeConfigError::InvalidHysteria2Obfuscation);
    }
    let server_name = query.take(QueryKey::Sni).unwrap_or_else(|| server.clone());
    let allow_insecure = query.get(QueryKey::Insecure).is_some_and(query_truthy)
        || query.get(QueryKey::AllowInsecure).is_some_and(query_truthy);
    let port_hopping = query
        .take(QueryKey::Mport)
        .or_else(|| query.take(QueryKey::Ports))
        .filter(|value| !value.is_empty());
    let certificate_fingerprint = query
        .take(QueryKey::PinSha256)
        .or_else(|| query.take(QueryKey::PinSha256Snake))
        .filter(|value| !value.is_empty());
    Ok(Hysteria2NodeConfig {
        server,
        port,
        authentication: SecretValue(authentication),
        server_name,
        allow_insecure,
        obfuscation,
        obfuscation_password,
        port_hopping,
        certificate_fingerprint,
    })
}

fn query_truthy(value: &str) -> bool {
    value == "1" || value.eq_ignore_ascii_case("true") || value.eq_ignore_ascii_case("yes")
}

fn parse_node_connection_config_slow(
    node: &ProxyNode,
) -> Result<NodeConnectionConfig, NodeConfigError> {
    let url = Url::parse(node.uri.expose()).map_err(|_| NodeConfigError::Invalid)?;
    if url.host_str() != Some(node.server.as_str()) || url.port() != Some(node.port) {
        return Err(NodeConfigError::Invalid);
    }
    match node.protocol {
        ProxyProtocol::Vless if url.scheme().eq_ignore_ascii_case("vless") => {
            parse_vless_config(&url).map(NodeConnectionConfig::Vless)
        }
        ProxyProtocol::Hysteria2
            if matches!(
                url.scheme().to_ascii_lowercase().as_str(),
                "hysteria2" | "hy2"
            ) =>
        {
            parse_hysteria2_config(&url).map(NodeConnectionConfig::Hysteria2)
        }
        _ => Err(NodeConfigError::Invalid),
    }
}

fn parse_vless_config(url: &Url) -> Result<VlessNodeConfig, NodeConfigError> {
    let server = url.host_str().ok_or(NodeConfigError::Invalid)?.to_owned();
    let port = url.port().ok_or(NodeConfigError::Invalid)?;
    let user_id = Uuid::parse_str(url.username()).map_err(|_| NodeConfigError::Invalid)?;
    let security = match query_value(url, "security")
        .unwrap_or_else(|| "none".to_owned())
        .to_ascii_lowercase()
        .as_str()
    {
        "none" | "" => VlessSecurity::None,
        "tls" => VlessSecurity::Tls,
        "reality" => VlessSecurity::Reality,
        _ => return Err(NodeConfigError::UnsupportedSecurity),
    };
    let transport_name = query_value(url, "type")
        .unwrap_or_else(|| "tcp".to_owned())
        .to_ascii_lowercase();
    let transport = match transport_name.as_str() {
        "tcp" | "raw" => VlessTransport::Tcp,
        "ws" | "websocket" => VlessTransport::WebSocket {
            path: query_value(url, "path").unwrap_or_else(|| "/".to_owned()),
            host: query_value(url, "host"),
        },
        "grpc" => VlessTransport::Grpc {
            service_name: query_value(url, "serviceName")
                .or_else(|| query_value(url, "service_name"))
                .unwrap_or_default(),
        },
        _ => return Err(NodeConfigError::UnsupportedTransport),
    };
    let server_name = query_value(url, "sni").or_else(|| query_value(url, "serverName"));
    let reality_public_key = query_value(url, "pbk").map(SecretValue);
    if security == VlessSecurity::Reality
        && (reality_public_key.is_none() || server_name.as_deref().unwrap_or_default().is_empty())
    {
        return Err(NodeConfigError::IncompleteReality);
    }
    Ok(VlessNodeConfig {
        server,
        port,
        user_id: SecretUuid(*user_id.as_bytes()),
        security,
        transport,
        server_name,
        flow: query_value(url, "flow").filter(|value| !value.is_empty()),
        client_fingerprint: query_value(url, "fp").filter(|value| !value.is_empty()),
        reality_public_key,
        reality_short_id: query_value(url, "sid")
            .filter(|value| !value.is_empty())
            .map(SecretValue),
        reality_spider_x: query_value(url, "spx").filter(|value| !value.is_empty()),
        allow_insecure: insecure_enabled(url),
    })
}

fn parse_hysteria2_config(url: &Url) -> Result<Hysteria2NodeConfig, NodeConfigError> {
    let server = url.host_str().ok_or(NodeConfigError::Invalid)?.to_owned();
    let port = url.port().ok_or(NodeConfigError::Invalid)?;
    let mut authentication = decode_component(url.username())?;
    if let Some(password) = url.password() {
        authentication.push(':');
        authentication.push_str(&decode_component(password)?);
    }
    if authentication.is_empty() {
        return Err(NodeConfigError::Invalid);
    }
    let obfuscation = match query_value(url, "obfs")
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "" | "none" => None,
        "salamander" => Some(Hysteria2Obfuscation::Salamander),
        _ => return Err(NodeConfigError::InvalidHysteria2Obfuscation),
    };
    let obfuscation_password = query_value(url, "obfs-password")
        .or_else(|| query_value(url, "obfsPassword"))
        .filter(|value| !value.is_empty())
        .map(SecretValue);
    if obfuscation.is_some() && obfuscation_password.is_none() {
        return Err(NodeConfigError::InvalidHysteria2Obfuscation);
    }
    Ok(Hysteria2NodeConfig {
        server: server.clone(),
        port,
        authentication: SecretValue(authentication),
        server_name: query_value(url, "sni").unwrap_or(server),
        allow_insecure: insecure_enabled(url),
        obfuscation,
        obfuscation_password,
        port_hopping: query_value(url, "mport")
            .or_else(|| query_value(url, "ports"))
            .filter(|value| !value.is_empty()),
        certificate_fingerprint: query_value(url, "pinSHA256")
            .or_else(|| query_value(url, "pin_sha256"))
            .filter(|value| !value.is_empty()),
    })
}

fn query_value(url: &Url, key: &str) -> Option<String> {
    url.query_pairs()
        .find(|(name, _)| name.eq_ignore_ascii_case(key))
        .map(|(_, value)| value.into_owned())
}

fn insecure_enabled(url: &Url) -> bool {
    ["insecure", "allowInsecure"]
        .into_iter()
        .filter_map(|key| query_value(url, key))
        .any(|value| matches!(value.to_ascii_lowercase().as_str(), "1" | "true" | "yes"))
}

fn decode_component(value: &str) -> Result<String, NodeConfigError> {
    percent_decode_str(value)
        .decode_utf8()
        .map(|value| value.into_owned())
        .map_err(|_| NodeConfigError::Invalid)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{NodeRegion, SecretNodeUri};

    #[test]
    fn parses_reality_vless_without_exposing_credentials() {
        let node = node(
            ProxyProtocol::Vless,
            "vless://00000000-0000-0000-0000-000000000001@example.com:443?security=reality&type=tcp&sni=www.example.com&fp=chrome&pbk=secret-public-key&sid=0123456789abcdef&flow=xtls-rprx-vision",
        );
        let config = parse_node_connection_config(&node).expect("VLESS config");
        let NodeConnectionConfig::Vless(config) = config else {
            panic!("expected VLESS config");
        };

        assert_eq!(config.security, VlessSecurity::Reality);
        assert_eq!(config.transport, VlessTransport::Tcp);
        assert_eq!(config.server_name.as_deref(), Some("www.example.com"));
        let debug = format!("{config:?}");
        assert!(!debug.contains("00000000-0000-0000-0000-000000000001"));
        assert!(!debug.contains("secret-public-key"));
    }

    #[test]
    fn parses_hysteria2_salamander_and_redacts_authentication() {
        let node = node(
            ProxyProtocol::Hysteria2,
            "hysteria2://secret-password@example.net:8443?sni=edge.example.net&obfs=salamander&obfs-password=secret-obfs&mport=20000-30000",
        );
        let config = parse_node_connection_config(&node).expect("Hysteria2 config");
        let NodeConnectionConfig::Hysteria2(config) = config else {
            panic!("expected Hysteria2 config");
        };

        assert_eq!(config.obfuscation, Some(Hysteria2Obfuscation::Salamander));
        assert_eq!(config.port_hopping.as_deref(), Some("20000-30000"));
        let debug = format!("{config:?}");
        assert!(!debug.contains("secret-password"));
        assert!(!debug.contains("secret-obfs"));
    }

    #[test]
    fn rejects_unknown_vless_transport() {
        let node = node(
            ProxyProtocol::Vless,
            "vless://00000000-0000-0000-0000-000000000001@example.com:443?type=kcp",
        );

        assert!(matches!(
            parse_node_connection_config(&node),
            Err(NodeConfigError::UnsupportedTransport)
        ));
    }

    fn node(protocol: ProxyProtocol, uri: &str) -> ProxyNode {
        let parsed = Url::parse(uri).expect("node URL");
        ProxyNode {
            index: 1,
            name: "US test".to_owned(),
            protocol,
            region: NodeRegion::UnitedStates,
            server: parsed.host_str().expect("host").to_owned(),
            port: parsed.port().expect("port"),
            uri: SecretNodeUri(uri.to_owned()),
        }
    }
    fn config_signature(result: &Result<NodeConnectionConfig, NodeConfigError>) -> String {
        match result {
            Ok(NodeConnectionConfig::Vless(config)) => format!(
                "vless|{}|{}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}",
                config.server,
                config.port,
                config.user_id.as_bytes(),
                config.security,
                config.transport,
                config.server_name,
                config.flow,
                config.client_fingerprint,
                config.reality_public_key.as_ref().map(SecretValue::expose),
                config.reality_short_id.as_ref().map(SecretValue::expose),
                config.reality_spider_x,
                config.allow_insecure,
                // Prefix marker keeps the signature stable if fields are added.
                "end",
            ),
            Ok(NodeConnectionConfig::Hysteria2(config)) => format!(
                "hysteria2|{}|{}|{}|{}|{}|{:?}|{:?}|{:?}|{:?}",
                config.server,
                config.port,
                config.authentication.expose(),
                config.server_name,
                config.allow_insecure,
                config.obfuscation,
                config
                    .obfuscation_password
                    .as_ref()
                    .map(SecretValue::expose),
                config.port_hopping,
                config.certificate_fingerprint,
            ),
            Err(error) => format!("err|{error:?}"),
        }
    }

    #[test]
    fn fast_node_config_matches_reference_without_panicking() {
        let cases: &[(ProxyProtocol, &str)] = &[
            (
                ProxyProtocol::Vless,
                "vless://00000000-0000-0000-0000-000000000001@example.com:443?security=tls&type=ws&path=%2Fws&host=edge.example.com&sni=edge.example.com&fp=chrome#US",
            ),
            (
                ProxyProtocol::Vless,
                "vless://00000000-0000-0000-0000-000000000002@example.com:443?security=reality&type=tcp&sni=www.example.com&fp=chrome&pbk=secret-public-key&sid=abcd&spx=%2F&flow=xtls-rprx-vision#US",
            ),
            (
                ProxyProtocol::Vless,
                "vless://00000000-0000-0000-0000-000000000003@example.com:443?security=reality&sni=www.example.com#missing-pbk",
            ),
            (
                ProxyProtocol::Vless,
                "vless://00000000-0000-0000-0000-000000000004@example.com:443?security=reality&pbk=key#missing-sni",
            ),
            (
                ProxyProtocol::Vless,
                "vless://00000000-0000-0000-0000-000000000005@example.com:443?security=REALITY&sni=&pbk=key#empty-sni",
            ),
            (
                ProxyProtocol::Vless,
                "vless://00000000-0000-0000-0000-000000000006@example.com:443?type=grpc&serviceName=svc&security=none#grpc",
            ),
            (
                ProxyProtocol::Vless,
                "vless://00000000-0000-0000-0000-000000000007@example.com:443?type=grpc&service_name=svc2#grpc-snake",
            ),
            (
                ProxyProtocol::Vless,
                "vless://00000000-0000-0000-0000-000000000008@example.com:443?type=grpc&serviceName=first&service_name=second#grpc-dup",
            ),
            (
                ProxyProtocol::Vless,
                "vless://00000000-0000-0000-0000-000000000009@example.com:443?type=ws&path=%2Fa&host=h1&sni=s1&serverName=s2#ws",
            ),
            (
                ProxyProtocol::Vless,
                "vless://00000000-0000-0000-0000-000000000010@example.com:443?type=websocket&type=grpc&path=%2F&insecure=TRUE&allowInsecure=yes#dup-type",
            ),
            (
                ProxyProtocol::Vless,
                "vless://00000000-0000-0000-0000-000000000011@example.com:443?security=TLS&type=RAW&fp=&flow=&sid=&spx=&host=&path=#empty-optionals",
            ),
            (
                ProxyProtocol::Vless,
                "vless://00000000-0000-0000-0000-000000000012@example.com:443?security=bogus#bad-security",
            ),
            (
                ProxyProtocol::Vless,
                "vless://00000000-0000-0000-0000-000000000013@example.com:443?type=kcp#bad-transport",
            ),
            (
                ProxyProtocol::Vless,
                "vless://not-a-uuid@example.com:443#bad-uuid",
            ),
            (
                ProxyProtocol::Vless,
                "VLESS://00000000-0000-0000-0000-000000000014@example.com:443#upper-scheme",
            ),
            (
                ProxyProtocol::Vless,
                "vless://00000000-0000-0000-0000-000000000015@EXAMPLE.COM:443#upper-host",
            ),
            (
                ProxyProtocol::Vless,
                "vless://00000000-0000-0000-0000-000000000016@1.2.3.4:443#ipv4",
            ),
            (
                ProxyProtocol::Vless,
                "vless://00000000-0000-0000-0000-000000000017@[2001:db8::1]:443#ipv6",
            ),
            (
                ProxyProtocol::Vless,
                "vless://00000000-0000-0000-0000-000000000018@example.com:0443#leading-zero",
            ),
            (
                ProxyProtocol::Vless,
                "vless://00000000-0000-0000-0000-000000000019@example.com:443?sni=first&SNI=second&security=tls#case-key",
            ),
            (
                ProxyProtocol::Vless,
                "vless://00000000-0000-0000-0000-000000000020@example.com:443?pbk=a+b&sid=%41%42&path=%2F%20x#encoding",
            ),
            (
                ProxyProtocol::Vless,
                "vless://00000000-0000-0000-0000-000000000021@example.com:443?security=tls&path=%FF#bad-percent",
            ),
            (
                ProxyProtocol::Vless,
                "vless://00000000-0000-0000-0000-000000000022@example.com:443?security=tls&serverName=server.example&allowInsecure=1#allow",
            ),
            (
                ProxyProtocol::Vless,
                "vless://00000000-0000-0000-0000-000000000023@example.com:443?security=tls&insecure=0&allowInsecure=TRUE#allow-2",
            ),
            (
                ProxyProtocol::Vless,
                "vless://00000000-0000-0000-0000-000000000024@example.com:443?security=tls&insecure=Yes#allow-3",
            ),
            (
                ProxyProtocol::Hysteria2,
                "hysteria2://secret@example.net:8443?sni=edge.example.net&obfs=salamander&obfs-password=secret-obfs&mport=20000-30000#NL",
            ),
            (
                ProxyProtocol::Hysteria2,
                "hy2://user:pass@1.2.3.4:443?insecure=1#Node",
            ),
            (
                ProxyProtocol::Hysteria2,
                "hysteria2://user%3Aname:p%40ss@example.org:443?obfsPassword=first&obfs-password=second&ports=1000-2000&pinSHA256=abc&pin_sha256=def#enc",
            ),
            (
                ProxyProtocol::Hysteria2,
                "hysteria2://@example.org:443#empty-auth",
            ),
            (
                ProxyProtocol::Hysteria2,
                "hysteria2://secret@example.org:443?obfs=salamander#missing-obfs-password",
            ),
            (
                ProxyProtocol::Hysteria2,
                "hysteria2://secret@example.org:443?obfs=none&obfs-password=ignored#none-obfs",
            ),
            (
                ProxyProtocol::Hysteria2,
                "hysteria2://a:b:c@example.com:443#multi-colon",
            ),
            (
                ProxyProtocol::Hysteria2,
                "hysteria2://secret@example.org:443?obfs=bogus#bad-obfs",
            ),
            (
                ProxyProtocol::Hysteria2,
                "hysteria2://secret@example.org:443?obfsPassword=case&sni=&insecure=TRUE#case",
            ),
            (
                ProxyProtocol::Hysteria2,
                "hysteria2://secret@example.org:443?sni=first&serverName=second#sni-case",
            ),
            (
                ProxyProtocol::Hysteria2,
                "hysteria2://secret@example.org:443?ports=&pin_sha256=&mport=&obfs-password=#empty",
            ),
            (
                ProxyProtocol::Hysteria2,
                "hysteria2://secret@example.org:443?mport=1-2&ports=3-4&pinSHA256=a&pin_sha256=b#precedence",
            ),
            (
                ProxyProtocol::Hysteria2,
                "HYSTERIA2://secret@example.org:443#upper-scheme",
            ),
            (
                ProxyProtocol::Hysteria2,
                "hysteria2://secret@example.org:443?security=tls&type=ws&sni=s#irrelevant",
            ),
        ];

        for (protocol, uri) in cases {
            let parsed = Url::parse(uri).expect("fixture URL");
            let node = ProxyNode {
                index: 1,
                name: "US test".to_owned(),
                protocol: *protocol,
                region: NodeRegion::UnitedStates,
                server: parsed.host_str().unwrap_or_default().to_owned(),
                port: parsed.port().unwrap_or_default(),
                uri: SecretNodeUri((*uri).to_owned()),
            };
            let fast = parse_node_connection_config(&node);
            let slow = parse_node_connection_config_slow(&node);
            assert_eq!(
                config_signature(&fast),
                config_signature(&slow),
                "mismatch for {uri}"
            );
        }

        // Host/port/scheme mismatch and malformed URI cases.
        let fixture =
            Url::parse("vless://00000000-0000-0000-0000-000000000001@example.com:443?sni=a#US")
                .expect("fixture");
        let mismatches = [
            ProxyNode {
                index: 1,
                name: "US".to_owned(),
                protocol: ProxyProtocol::Vless,
                region: NodeRegion::UnitedStates,
                server: "other.example.com".to_owned(),
                port: 443,
                uri: SecretNodeUri(fixture.as_str().to_owned()),
            },
            ProxyNode {
                index: 1,
                name: "US".to_owned(),
                protocol: ProxyProtocol::Vless,
                region: NodeRegion::UnitedStates,
                server: fixture.host_str().unwrap_or_default().to_owned(),
                port: 8443,
                uri: SecretNodeUri(fixture.as_str().to_owned()),
            },
            ProxyNode {
                index: 1,
                name: "US".to_owned(),
                protocol: ProxyProtocol::Hysteria2,
                region: NodeRegion::UnitedStates,
                server: fixture.host_str().unwrap_or_default().to_owned(),
                port: 443,
                uri: SecretNodeUri(fixture.as_str().to_owned()),
            },
            ProxyNode {
                index: 1,
                name: "US".to_owned(),
                protocol: ProxyProtocol::Vless,
                region: NodeRegion::UnitedStates,
                server: "example.com".to_owned(),
                port: 443,
                uri: SecretNodeUri("not a uri".to_owned()),
            },
            ProxyNode {
                index: 1,
                name: "US".to_owned(),
                protocol: ProxyProtocol::Vless,
                region: NodeRegion::UnitedStates,
                server: "example.com".to_owned(),
                port: 443,
                uri: SecretNodeUri(
                    "vless://00000000-0000-0000-0000-000000000001@user@example.com:443#US"
                        .to_owned(),
                ),
            },
        ];
        for node in &mismatches {
            let fast = parse_node_connection_config(node);
            let slow = parse_node_connection_config_slow(node);
            assert_eq!(
                config_signature(&fast),
                config_signature(&slow),
                "mismatch for {}",
                node.uri.expose()
            );
        }

        // Randomised query combinations over both protocols.
        let protocols = [ProxyProtocol::Vless, ProxyProtocol::Hysteria2];
        let queries = [
            "",
            "?security=tls",
            "?security=reality&sni=a&pbk=b",
            "?security=none&type=ws&path=%2F&host=h",
            "?type=grpc&service_name=s",
            "?type=websocket&path=/p",
            "?security=tls&sni=&serverName=camel",
            "?security=tls&sni=first&Sni=second",
            "?type=ws&path=%2Fa+b&host=%E4%B8%AD",
            "?type=bogus",
            "?security=bogus",
            "?insecure=true&allowInsecure=1",
            "?insecure=TRUE",
            "?insecure=0&allowInsecure=yes",
            "?obfs=salamander&obfs-password=p",
            "?obfs=salamander",
            "?obfs=none&obfs-password=x",
            "?obfs=unknown",
            "?obfsPassword=p&obfs-password=q",
            "?mport=1000-2000&ports=3000-4000",
            "?pinSHA256=a&pin_sha256=b",
            "?sni=%20&pbk=%2F&sid=a+b&spx=%2F",
            "?%FF=%FF&sni=ok",
            "?security=tls&sni=a&sni=b",
            "?pbk=key&security=reality",
            "?SERVERNAME=camel&SNI=upper",
            "?security=tls&type=ws&path=%2F%3F&host=%2F",
        ];
        let uris = [
            "vless://00000000-0000-0000-0000-000000000001@example.com:443",
            "hysteria2://secret@example.com:443",
            "hy2://u:p@example.com:443",
            "hysteria2://u%40:p%3A@example.com:443",
        ];
        let mut seed = 0x55aa_55aa_1234_5678_u64;
        for index in 0..400 {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let uri_base = uris[(seed >> 33) as usize % uris.len()];
            let protocol = protocols[(seed >> 41) as usize % protocols.len()];
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let query = queries[(seed >> 33) as usize % queries.len()];
            let fragment = if index % 3 == 0 {
                format!("#node-{index}")
            } else {
                String::new()
            };
            let uri = format!("{uri_base}{query}{fragment}");
            let parsed = Url::parse(&uri).expect("random fixture URL");
            let node = ProxyNode {
                index: 1,
                name: "US".to_owned(),
                protocol,
                region: NodeRegion::UnitedStates,
                server: parsed.host_str().unwrap_or_default().to_owned(),
                port: parsed.port().unwrap_or_default(),
                uri: SecretNodeUri(uri.clone()),
            };
            let fast = parse_node_connection_config(&node);
            let slow = parse_node_connection_config_slow(&node);
            assert_eq!(
                config_signature(&fast),
                config_signature(&slow),
                "mismatch for {uri}"
            );
        }
    }
}
