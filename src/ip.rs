// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) 2026 SigmaOS Contributors

//! Real `ip(8)` backend for network interface management.
//!
//! Wraps `ip -br link`, `ip -br addr`, `ip route`, and `ip link/addr`
//! mutations. Binary path is env-overridable via `SIGMAOS_IP`.

use std::io;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

/// Path to the `ip` binary (env-overridable for tests).
pub fn ip_bin() -> PathBuf {
    std::env::var("SIGMAOS_IP")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("ip"))
}

/// Run `ip` with args; returns stdout on success.
pub fn ip(args: &[&str]) -> io::Result<String> {
    let out = Command::new(ip_bin())
        .args(args)
        .stdin(Stdio::null())
        .output()?;
    if !out.status.success() {
        return Err(io::Error::other(format!(
            "ip {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// One link from `ip -br link`.
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    /// Interface name.
    pub name: String,
    /// Operational state word (UP, DOWN, UNKNOWN, ...).
    pub state: String,
    /// MAC address if shown.
    pub mac: Option<String>,
    /// Flag set inside &lt;&gt;.
    pub flags: Vec<String>,
}

/// Parse `ip -br link` output:
/// `wlp0s20f3  UP  e0:2e:0b:42:00:4f <BROADCAST,MULTICAST,UP,LOWER_UP>`
pub fn parse_br_links(text: &str) -> Vec<Link> {
    let mut links = Vec::new();
    for line in text.lines() {
        let line = line.trim_end();
        if line.is_empty() {
            continue;
        }
        // Columns: NAME STATE [MAC] [<FLAGS>...] — name never contains spaces.
        let mut it = line.split_whitespace();
        let Some(name) = it.next() else { continue };
        let Some(state) = it.next() else { continue };
        let rest: Vec<&str> = it.collect();
        let mut mac = None;
        let mut flags = Vec::new();
        for tok in rest {
            if let Some(inner) = tok.strip_prefix('<').and_then(|s| s.strip_suffix('>')) {
                flags = inner.split(',').map(|s| s.to_string()).collect();
            } else if mac.is_none() && tok.contains(':') {
                mac = Some(tok.to_string());
            }
        }
        links.push(Link {
            name: name.to_string(),
            state: state.to_string(),
            mac,
            flags,
        });
    }
    links
}

/// One address entry from `ip -br addr`:
/// `wlp0s20f3  UP  192.168.1.222/24 fe80::.../64`
#[derive(Debug, Clone, PartialEq)]
pub struct AddrEntry {
    /// Interface name.
    pub iface: String,
    /// Address/prefix tokens (e.g. `192.168.1.222/24`).
    pub addrs: Vec<String>,
}

/// Parse `ip -br addr` output.
pub fn parse_br_addrs(text: &str) -> Vec<AddrEntry> {
    let mut out = Vec::new();
    for line in text.lines() {
        let mut it = line.split_whitespace();
        let (Some(iface), Some(_state)) = (it.next(), it.next()) else {
            continue;
        };
        let addrs: Vec<String> = it.map(|s| s.to_string()).collect();
        if addrs.is_empty() {
            continue;
        }
        out.push(AddrEntry {
            iface: iface.to_string(),
            addrs,
        });
    }
    out
}

/// One route from `ip route`:
/// `default via 192.168.1.1 dev wlp0s20f3 proto dhcp src 192.168.1.222 metric 600`
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Route {
    /// Destination prefix (`default` or CIDR).
    pub dest: String,
    /// Gateway address if `via` present.
    pub via: Option<String>,
    /// Egress interface.
    pub dev: Option<String>,
    /// Protocol (kernel, static, dhcp, ...).
    pub proto: Option<String>,
    /// Source address if pinned.
    pub src: Option<String>,
    /// Metric if present.
    pub metric: Option<u32>,
}

/// Parse `ip route` output.
pub fn parse_routes(text: &str) -> Vec<Route> {
    let mut routes = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let toks: Vec<&str> = line.split_whitespace().collect();
        if toks.is_empty() {
            continue;
        }
        let mut r = Route {
            dest: toks[0].to_string(),
            ..Default::default()
        };
        let mut i = 1;
        while i < toks.len() {
            match toks[i] {
                "via" if i + 1 < toks.len() => {
                    r.via = Some(toks[i + 1].to_string());
                    i += 2;
                }
                "dev" if i + 1 < toks.len() => {
                    r.dev = Some(toks[i + 1].to_string());
                    i += 2;
                }
                "proto" if i + 1 < toks.len() => {
                    r.proto = Some(toks[i + 1].to_string());
                    i += 2;
                }
                "src" if i + 1 < toks.len() => {
                    r.src = Some(toks[i + 1].to_string());
                    i += 2;
                }
                "metric" if i + 1 < toks.len() => {
                    r.metric = toks[i + 1].parse().ok();
                    i += 2;
                }
                _ => i += 1,
            }
        }
        routes.push(r);
    }
    routes
}

/// List links (`ip -br link`).
pub fn list_links() -> io::Result<Vec<Link>> {
    Ok(parse_br_links(&ip(&["-br", "link", "show"])?))
}

/// List addresses (`ip -br addr`).
pub fn list_addrs() -> io::Result<Vec<AddrEntry>> {
    Ok(parse_br_addrs(&ip(&["-br", "addr", "show"])?))
}

/// List routes (`ip route`).
pub fn list_routes() -> io::Result<Vec<Route>> {
    Ok(parse_routes(&ip(&["route", "show"])?))
}

/// `ip link set <name> up|down`.
pub fn link_set(name: &str, up: bool) -> io::Result<()> {
    validate_ifname(name)?;
    ip(&["link", "set", "dev", name, if up { "up" } else { "down" }]).map(|_| ())
}

/// `ip addr add <cidr> dev <name>`.
pub fn addr_add(name: &str, cidr: &str) -> io::Result<()> {
    validate_ifname(name)?;
    validate_cidr(cidr)?;
    ip(&["addr", "add", cidr, "dev", name]).map(|_| ())
}

/// `ip addr del <cidr> dev <name>`.
pub fn addr_del(name: &str, cidr: &str) -> io::Result<()> {
    validate_ifname(name)?;
    validate_cidr(cidr)?;
    ip(&["addr", "del", cidr, "dev", name]).map(|_| ())
}

/// `ip link set <name> address <mac>` — set MAC (needs link down usually).
pub fn link_set_mac(name: &str, mac: &str) -> io::Result<()> {
    validate_ifname(name)?;
    if mac.split(':').count() != 6 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("bad MAC address: {mac}"),
        ));
    }
    ip(&["link", "set", "dev", name, "address", mac]).map(|_| ())
}

/// Interface names: no whitespace/slashes, reasonable length.
fn validate_ifname(name: &str) -> io::Result<()> {
    if name.is_empty()
        || name.len() > 15
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | ':' | '@'))
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("invalid interface name: {name:?}"),
        ));
    }
    Ok(())
}

/// Validate an IPv4/IPv6 CIDR token loosely (`addr/prefix` or bare addr).
fn validate_cidr(cidr: &str) -> io::Result<()> {
    let (addr, prefix) = match cidr.split_once('/') {
        Some((a, p)) => (a, Some(p)),
        None => (cidr, None),
    };
    let looks_ip = addr.parse::<std::net::IpAddr>().is_ok()
        || addr.contains(':') && addr.split(':').all(|s| s.len() <= 4);
    if !looks_ip {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("invalid address: {cidr:?}"),
        ));
    }
    if let Some(p) = prefix {
        let max = if addr.parse::<std::net::Ipv4Addr>().is_ok() {
            32
        } else {
            128
        };
        match p.parse::<u8>() {
            Ok(v) if v <= max => {}
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!("invalid prefix length: {cidr:?}"),
                ));
            }
        }
    }
    Ok(())
}

/// Bounded `ip` invocation used by long-running callers (never hangs in
/// practice, but keep a ceiling anyway).
#[allow(dead_code)]
fn ip_bounded(args: &[&str], timeout: Duration) -> io::Result<String> {
    use std::process::Stdio;
    use std::time::Instant;
    let mut child = Command::new(ip_bin())
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait()? {
            Some(status) => {
                if !status.success() {
                    return Err(io::Error::other(format!("ip {} failed", args.join(" "))));
                }
                let mut out = String::new();
                use std::io::Read;
                if let Some(mut so) = child.stdout.take() {
                    so.read_to_string(&mut out)?;
                }
                return Ok(out);
            }
            None if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(20)),
            None => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    format!("ip {} timed out", args.join(" ")),
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_links_real_shape() {
        let text = "lo               UNKNOWN        00:00:00:00:00:00 <LOOPBACK,UP,LOWER_UP> \n\
                    enp43s0          DOWN           40:c2:ba:27:d6:9e <NO-CARRIER,BROADCAST,MULTICAST,UP> \n\
                    wlp0s20f3        UP             e0:2e:0b:42:00:4f <BROADCAST,MULTICAST,UP,LOWER_UP> \n";
        let links = parse_br_links(text);
        assert_eq!(links.len(), 3);
        assert_eq!(links[0].name, "lo");
        assert_eq!(links[0].state, "UNKNOWN");
        assert_eq!(links[0].mac.as_deref(), Some("00:00:00:00:00:00"));
        assert!(links[0].flags.contains(&"LOOPBACK".to_string()));
        assert_eq!(links[2].state, "UP");
    }

    #[test]
    fn parse_addrs() {
        let text = "lo               UNKNOWN        127.0.0.1/8 ::1/128 \n\
                    wlp0s20f3        UP             192.168.1.222/24 fe80::2fa:b70f:4f6b:857b/64 \n\
                    enp43s0          DOWN           \n";
        let addrs = parse_br_addrs(text);
        assert_eq!(addrs.len(), 2);
        assert_eq!(addrs[0].iface, "lo");
        assert_eq!(addrs[0].addrs, vec!["127.0.0.1/8", "::1/128"]);
        assert_eq!(addrs[1].addrs.len(), 2);
    }

    #[test]
    fn parse_routes_real_shape() {
        let text = "default via 192.168.1.1 dev wlp0s20f3 proto dhcp src 192.168.1.222 metric 600 \n\
                    172.17.0.0/16 dev docker0 proto kernel scope link src 172.17.0.1 linkdown \n\
                    192.168.1.0/24 dev wlp0s20f3 proto kernel scope link src 192.168.1.222 metric 600 \n";
        let routes = parse_routes(text);
        assert_eq!(routes.len(), 3);
        assert_eq!(routes[0].dest, "default");
        assert_eq!(routes[0].via.as_deref(), Some("192.168.1.1"));
        assert_eq!(routes[0].dev.as_deref(), Some("wlp0s20f3"));
        assert_eq!(routes[0].proto.as_deref(), Some("dhcp"));
        assert_eq!(routes[0].metric, Some(600));
        assert_eq!(routes[1].via, None);
        assert_eq!(routes[1].dest, "172.17.0.0/16");
    }

    #[test]
    fn validate_names() {
        assert!(validate_ifname("wlp0s20f3").is_ok());
        assert!(validate_ifname("br-abc123").is_ok());
        assert!(validate_ifname("").is_err());
        assert!(validate_ifname("bad name").is_err());
        assert!(validate_ifname("a/b").is_err());
        assert!(validate_cidr("192.168.1.5/24").is_ok());
        assert!(validate_cidr("fd00::1/64").is_ok());
        assert!(validate_cidr("10.0.0.1").is_ok());
        assert!(validate_cidr("not-an-ip").is_err());
        assert!(validate_cidr("10.0.0.1/33").is_err());
    }
}
