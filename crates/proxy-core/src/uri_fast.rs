/// A deliberately strict parser for the canonical, ASCII-safe proxy URI shape
/// emitted by subscription providers. Anything outside this shape returns
/// `None` so callers fall back to the full `url::Url` parser.
#[derive(Debug, Clone, Copy)]
pub(crate) struct SimpleUri<'a> {
    pub scheme: &'a str,
    pub username: &'a str,
    pub password: Option<&'a str>,
    pub host: &'a str,
    pub port: u16,
    pub query: &'a str,
    pub fragment: Option<&'a str>,
}

pub(crate) fn parse_simple_uri(raw: &str) -> Option<SimpleUri<'_>> {
    let scheme_end = raw.find("://")?;
    let scheme = &raw[..scheme_end];
    if !matches!(scheme, "vless" | "hysteria2" | "hy2") {
        return None;
    }
    let rest = &raw[scheme_end + 3..];

    let (before_fragment, fragment) = match rest.find('#') {
        Some(index) => {
            let fragment = &rest[index + 1..];
            if !is_valid_fragment(fragment) {
                return None;
            }
            (&rest[..index], Some(fragment))
        }
        None => (rest, None),
    };

    let (before_query, query) = match before_fragment.find('?') {
        Some(index) => {
            let query = &before_fragment[index + 1..];
            if !is_valid_query(query) {
                return None;
            }
            (&before_fragment[..index], query)
        }
        None => (before_fragment, ""),
    };

    let (authority, path) = match before_query.find('/') {
        Some(index) => (&before_query[..index], Some(&before_query[index..])),
        None => (before_query, None),
    };
    if let Some(path) = path {
        if !is_valid_path(path) {
            return None;
        }
    }

    let at = authority.find('@')?;
    if authority[at + 1..].contains('@') {
        return None;
    }
    let userinfo = &authority[..at];
    if userinfo.is_empty() || !is_valid_userinfo(userinfo) {
        return None;
    }
    let (username, password) = match userinfo.find(':') {
        Some(index) => (&userinfo[..index], Some(&userinfo[index + 1..])),
        None => (userinfo, None),
    };

    let host_port = &authority[at + 1..];
    let colon = host_port.find(':')?;
    let host = &host_port[..colon];
    let port_text = &host_port[colon + 1..];
    if host.is_empty() || port_text.is_empty() || !is_simple_host(host) {
        return None;
    }
    if !port_text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    if port_text.len() > 1 && port_text.starts_with('0') {
        return None;
    }
    let port = port_text.parse::<u16>().ok()?;

    Some(SimpleUri {
        scheme,
        username,
        password,
        host,
        port,
        query,
        fragment,
    })
}

fn is_simple_host(host: &str) -> bool {
    let bytes = host.as_bytes();
    if bytes.is_empty() || bytes.len() > 253 {
        return false;
    }
    if bytes
        .iter()
        .all(|byte| byte.is_ascii_digit() || *byte == b'.')
    {
        return is_canonical_ipv4(host);
    }
    let mut has_alpha = false;
    for label in host.split('.') {
        let label_bytes = label.as_bytes();
        if label_bytes.is_empty() || label_bytes.len() > 63 {
            return false;
        }
        if label_bytes[0] == b'-' || label_bytes[label_bytes.len() - 1] == b'-' {
            return false;
        }
        for byte in label_bytes {
            if byte.is_ascii_lowercase() {
                has_alpha = true;
            } else if !byte.is_ascii_digit() && *byte != b'-' {
                return false;
            }
        }
    }
    has_alpha
}

fn is_canonical_ipv4(host: &str) -> bool {
    let mut count = 0;
    for part in host.split('.') {
        count += 1;
        if part.is_empty() || part.len() > 3 || !part.bytes().all(|byte| byte.is_ascii_digit()) {
            return false;
        }
        if part.len() > 1 && part.starts_with('0') {
            return false;
        }
        if part.parse::<u16>().map_or(true, |value| value > 255) {
            return false;
        }
    }
    count == 4
}

fn is_valid_userinfo(value: &str) -> bool {
    let bytes = value.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        let byte = bytes[index];
        match byte {
            b'A'..=b'Z'
            | b'a'..=b'z'
            | b'0'..=b'9'
            | b'-'
            | b'.'
            | b'_'
            | b'~'
            | b'!'
            | b'$'
            | b'&'
            | b'\''
            | b'('
            | b')'
            | b'*'
            | b'+'
            | b','
            | b';'
            | b'='
            | b':' => index += 1,
            b'%' => {
                if !valid_percent_triplet(bytes, index) {
                    return false;
                }
                index += 3;
            }
            _ => return false,
        }
    }
    true
}

fn is_valid_path(value: &str) -> bool {
    let bytes = value.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        let byte = bytes[index];
        match byte {
            b'A'..=b'Z'
            | b'a'..=b'z'
            | b'0'..=b'9'
            | b'-'
            | b'.'
            | b'_'
            | b'~'
            | b'!'
            | b'$'
            | b'&'
            | b'\''
            | b'('
            | b')'
            | b'*'
            | b'+'
            | b','
            | b';'
            | b'='
            | b':'
            | b'@'
            | b'/' => index += 1,
            b'%' => {
                if !valid_percent_triplet(bytes, index) {
                    return false;
                }
                index += 3;
            }
            _ => return false,
        }
    }
    true
}

fn is_valid_query(value: &str) -> bool {
    let bytes = value.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        let byte = bytes[index];
        match byte {
            b'A'..=b'Z'
            | b'a'..=b'z'
            | b'0'..=b'9'
            | b'-'
            | b'.'
            | b'_'
            | b'~'
            | b'!'
            | b'$'
            | b'&'
            | b'\''
            | b'('
            | b')'
            | b'*'
            | b'+'
            | b','
            | b';'
            | b'='
            | b':'
            | b'@'
            | b'/'
            | b'?' => index += 1,
            b'%' => {
                if !valid_percent_triplet(bytes, index) {
                    return false;
                }
                index += 3;
            }
            _ => return false,
        }
    }
    true
}

fn is_valid_fragment(value: &str) -> bool {
    let bytes = value.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        let byte = bytes[index];
        match byte {
            b'A'..=b'Z'
            | b'a'..=b'z'
            | b'0'..=b'9'
            | b'-'
            | b'.'
            | b'_'
            | b'~'
            | b'!'
            | b'$'
            | b'&'
            | b'\''
            | b'('
            | b')'
            | b'*'
            | b'+'
            | b','
            | b';'
            | b'='
            | b':'
            | b'@'
            | b'/'
            | b'?' => index += 1,
            b'%' => {
                if !valid_percent_triplet(bytes, index) {
                    return false;
                }
                index += 3;
            }
            0x80..=0xff => index += 1,
            _ => return false,
        }
    }
    true
}

fn valid_percent_triplet(bytes: &[u8], index: usize) -> bool {
    index + 2 < bytes.len()
        && bytes[index] == b'%'
        && bytes[index + 1].is_ascii_hexdigit()
        && bytes[index + 2].is_ascii_hexdigit()
}
