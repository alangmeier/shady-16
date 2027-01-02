//! Which address a request comes from, also behind a reverse proxy.

use std::net::{IpAddr, SocketAddr};

use anyhow::{anyhow, Result};
use axum::http::HeaderMap;
use ipnet::IpNet;
use serde::Deserialize;

const FORWARDED_FOR: &str = "x-forwarded-for";

/// The reverse proxies whose `X-Forwarded-For` header is believed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(try_from = "Vec<String>")]
pub struct TrustedProxies(Vec<IpNet>);

impl TryFrom<Vec<String>> for TrustedProxies {
    type Error = anyhow::Error;

    /// Each entry is an IP address or a CIDR range.
    fn try_from(entries: Vec<String>) -> Result<Self> {
        let parse = |entry: &String| {
            let address = entry.parse().map(|ip: IpAddr| ip.to_canonical().into());
            address.or_else(|_| entry.parse()).map_err(|_| {
                anyhow!(
                    "trusted proxy {entry:?} is not an IP address or a range like 172.30.0.0/24"
                )
            })
        };
        entries.iter().map(parse).collect::<Result<_>>().map(Self)
    }
}

impl TrustedProxies {
    /// The address of the client, given the one that connected to us (`peer`).
    ///
    /// Each proxy appends the address it was contacted from to `X-Forwarded-For`, so the header is
    /// read from the right, and only as far as trusted proxies wrote it. Anything further left
    /// may be made up by the client.
    pub fn client_address(&self, peer: IpAddr, headers: &HeaderMap) -> IpAddr {
        let lines = headers.get_all(FORWARDED_FOR).iter();
        // Lossy, so that a client can't spoil the line its proxy appends to.
        let lines: Vec<_> = lines
            .map(|line| String::from_utf8_lossy(line.as_bytes()))
            .collect();
        let list = lines.join(",");
        let mut entries = list.rsplit(',').map_while(parse_entry);
        let mut client = peer.to_canonical();
        while self.contains(client) {
            match entries.next() {
                Some(previous) => client = previous,
                None => break,
            }
        }
        client
    }

    fn contains(&self, address: IpAddr) -> bool {
        self.0.iter().any(|range| range.contains(&address))
    }
}

/// An entry of `X-Forwarded-For`. Some proxies add the port.
fn parse_entry(entry: &str) -> Option<IpAddr> {
    let entry = entry.trim();
    let address = entry.parse::<SocketAddr>().map(|a| a.ip());
    let address = address.or_else(|_| {
        let bracketed = entry.strip_prefix('[').and_then(|e| e.strip_suffix(']'));
        bracketed.unwrap_or(entry).parse::<IpAddr>()
    });
    address.ok().map(|a| a.to_canonical())
}

#[cfg(test)]
mod tests {
    use axum::http::HeaderValue;

    use super::*;

    /// The client address when 10.0.0.0/8 and fd00::1 are trusted.
    fn client(peer: &str, lines: &[&[u8]]) -> String {
        let trusted = vec!["10.0.0.0/8".to_string(), "fd00::1".to_string()];
        let trusted = TrustedProxies::try_from(trusted).unwrap();
        let mut headers = HeaderMap::new();
        for line in lines {
            headers.append(FORWARDED_FOR, HeaderValue::from_bytes(line).unwrap());
        }
        let peer = peer.parse().unwrap();
        trusted.client_address(peer, &headers).to_string()
    }

    #[test]
    fn only_trusted_proxies_may_name_the_client() {
        assert_eq!(client("203.0.113.9", &[b"1.2.3.4"]), "203.0.113.9");
        assert_eq!(client("::ffff:203.0.113.9", &[b"1.2.3.4"]), "203.0.113.9");
        for proxy in ["10.0.0.1", "::ffff:10.0.0.1", "fd00::1"] {
            assert_eq!(client(proxy, &[b"1.2.3.4"]), "1.2.3.4", "{proxy}");
        }
        assert_eq!(client("10.0.0.1", &[]), "10.0.0.1");
    }

    #[test]
    fn the_first_untrusted_address_from_the_right_is_the_client() {
        for (lines, expected) in [
            (&[b"6.6.6.6, 1.2.3.4".as_slice()] as &[&[u8]], "1.2.3.4"),
            (&[b"6.6.6.6, 1.2.3.4, 10.0.0.2,fd00::1"], "1.2.3.4"),
            (&[b"10.0.0.9, 1.2.3.4"], "1.2.3.4"),
            // Several header lines are one list.
            (&[b"6.6.6.6", b"1.2.3.4", b"10.0.0.2"], "1.2.3.4"),
            (&[b"1.2.3.4, 10.0.0.2", b"10.0.0.3"], "1.2.3.4"),
            // Only trusted addresses: the one furthest from us.
            (&[b"10.0.0.4, 10.0.0.3"], "10.0.0.4"),
        ] {
            assert_eq!(client("10.0.0.1", lines), expected, "{lines:?}");
        }
    }

    #[test]
    fn entries_may_have_a_port() {
        for (entry, expected) in [
            ("1.2.3.4:5", "1.2.3.4"),
            ("[2001:db8::1]:5", "2001:db8::1"),
            ("[2001:db8::1]", "2001:db8::1"),
            ("::ffff:1.2.3.4", "1.2.3.4"),
        ] {
            assert_eq!(client("10.0.0.1", &[entry.as_bytes()]), expected, "{entry}");
        }
    }

    #[test]
    fn garbage_ends_the_list() {
        for (line, expected) in [
            (b"1.2.3.4, unknown".as_slice(), "10.0.0.1"),
            (b"1.2.3.4, unknown, 10.0.0.2", "10.0.0.2"),
            (b"1.2.3.4,", "10.0.0.1"),
            (b"", "10.0.0.1"),
            // Sent by the client, so it must not hide what the proxy appended.
            (b"unknown, 1.2.3.4", "1.2.3.4"),
            (b"\xff\xfe, 1.2.3.4", "1.2.3.4"),
        ] {
            assert_eq!(client("10.0.0.1", &[line]), expected, "{line:?}");
        }
    }
}
