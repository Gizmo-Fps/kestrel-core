use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// Validates that a URL is strictly external HTTPS and blocks SSRF targets
/// (localhost, loopback, private RFC1918 networks, link-local / cloud metadata IPs).
pub fn validate_external_https_url(raw: &str) -> Result<(), String> {
    let trimmed = raw.trim();
    let Some(rest) = trimmed.strip_prefix("https://") else {
        return Err("only https:// URLs are allowed".into());
    };

    // Extract authority (strip path, query, fragment, userinfo)
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host_port = authority.rsplit('@').next().unwrap_or("");
    if host_port.is_empty() {
        return Err("URL is missing a host".into());
    }

    // Handle bracketed IPv6 `[::1]:443` vs `host:port`
    let host = if host_port.starts_with('[') {
        host_port
            .strip_prefix('[')
            .and_then(|s| s.split(']').next())
            .unwrap_or("")
    } else {
        host_port.split(':').next().unwrap_or("")
    };

    let lower = host.to_lowercase();
    if lower.is_empty()
        || lower == "localhost"
        || lower.ends_with(".localhost")
        || lower.ends_with(".local")
        || lower.ends_with(".internal")
    {
        return Err("internal or localhost hosts are forbidden (SSRF protection)".into());
    }

    if let Ok(ip) = lower.parse::<IpAddr>() {
        if is_forbidden_ip(ip) {
            return Err("private, loopback, or metadata IP addresses are forbidden (SSRF protection)".into());
        }
    }

    Ok(())
}

fn is_forbidden_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_forbidden_v4(v4),
        IpAddr::V6(v6) => is_forbidden_v6(v6),
    }
}

fn is_forbidden_v4(ip: Ipv4Addr) -> bool {
    let [a, b, _, _] = ip.octets();
    ip.is_loopback()          // 127.0.0.0/8
        || ip.is_private()    // 10/8, 172.16/12, 192.168/16
        || ip.is_link_local() // 169.254.0.0/16 (AWS/GCP/Azure metadata)
        || ip.is_broadcast()
        || ip.is_unspecified() // 0.0.0.0
        || a == 0              // 0.0.0.0/8
        || (a == 100 && (64..=127).contains(&b)) // CGNAT 100.64.0.0/10
}

fn is_forbidden_v6(ip: Ipv6Addr) -> bool {
    let seg0 = ip.segments()[0];
    ip.is_loopback()
        || ip.is_unspecified()
        || (seg0 & 0xfe00) == 0xfc00 // Unique local fc00::/7
        || (seg0 & 0xffc0) == 0xfe80 // Link-local fe80::/10
}

/// Ensures an identifier/slug (e.g. Modrinth project_id) contains only safe URL characters.
pub fn validate_safe_slug(slug: &str) -> Result<&str, String> {
    let s = slug.trim();
    if s.is_empty() || s.len() > 128 {
        return Err("invalid identifier length".into());
    }
    if !s
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err("identifier contains forbidden characters".into());
    }
    Ok(s)
}

/// Strips directory separators and traversal sequences from a remote filename.
pub fn sanitize_filename(name: &str) -> Result<String, String> {
    let base = name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("")
        .trim();
    if base.is_empty() || base == "." || base == ".." || base.contains("..") {
        return Err("invalid filename".into());
    }
    Ok(base.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_ssrf_targets() {
        assert!(validate_external_https_url("http://example.com/file.jar").is_err());
        assert!(validate_external_https_url("https://localhost/admin").is_err());
        assert!(validate_external_https_url("https://127.0.0.1:8443/api").is_err());
        assert!(validate_external_https_url("https://169.254.169.254/latest/meta-data").is_err());
        assert!(validate_external_https_url("https://10.0.0.5/internal").is_err());
        assert!(validate_external_https_url("https://192.168.1.10/secret").is_err());
        assert!(validate_external_https_url("https://[::1]/secret").is_err());
        assert!(validate_external_https_url("https://cdn.modrinth.com/data/abc/plugin.jar").is_ok());
        assert!(validate_external_https_url("https://discord.com/api/webhooks/123/abc").is_ok());
    }

    #[test]
    fn validates_slugs_and_filenames() {
        assert!(validate_safe_slug("essentialsx-2_0").is_ok());
        assert!(validate_safe_slug("../admin").is_err());
        assert!(validate_safe_slug("foo/bar").is_err());
        assert_eq!(sanitize_filename("../../evil/plugin.jar").unwrap(), "plugin.jar");
        assert!(sanitize_filename("..").is_err());
    }
}
