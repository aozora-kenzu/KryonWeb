//! Clean-room RFC 8484 DNS-over-HTTPS (DoH) wire-format encoder, decoder, and TTL cache.
//! Used for KryonWeb's own internal HTTPS requests when a DoH provider is enabled.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

pub const TYPE_A: u16 = 1;
pub const TYPE_AAAA: u16 = 28;
const CLASS_IN: u16 = 1;
const MIN_CACHE_TTL_SECS: u64 = 30;
const MAX_CACHE_TTL_SECS: u64 = 3600;
const MAX_CACHE_ENTRIES: usize = 512;

#[derive(Debug, Clone)]
struct CacheEntry {
    addrs: Vec<IpAddr>,
    expires: Instant,
}

static DNS_CACHE: OnceLock<Mutex<HashMap<String, CacheEntry>>> = OnceLock::new();

fn cache() -> &'static Mutex<HashMap<String, CacheEntry>> {
    DNS_CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Returns true for localhost, LAN hostnames, or private/loopback IPs that should bypass DoH.
pub fn is_local_or_private_host(host: &str) -> bool {
    let h = host.trim().trim_end_matches('.').to_ascii_lowercase();
    if h.is_empty() || h == "localhost" || h.ends_with(".localhost") || h.ends_with(".local") || h.ends_with(".lan") {
        return true;
    }
    if let Ok(ip) = h.parse::<IpAddr>() {
        return match ip {
            IpAddr::V4(v4) => {
                v4.is_loopback() || v4.is_private() || v4.is_link_local() || v4.is_unspecified() || v4.is_broadcast()
            }
            IpAddr::V6(v6) => v6.is_loopback() || v6.is_unspecified(),
        };
    }
    !h.contains('.')
}

/// Builds a standard RFC 8484 DNS query packet (transaction ID 0, recursion desired).
pub fn build_dns_query(host: &str, qtype: u16) -> Option<Vec<u8>> {
    let clean = host.trim().trim_end_matches('.');
    if clean.is_empty() || clean.len() > 253 {
        return None;
    }
    let mut pkt = Vec::with_capacity(clean.len() + 18);
    // Header: ID=0, RD=1 (0x0100), QDCOUNT=1, ANCOUNT=0, NSCOUNT=0, ARCOUNT=0
    pkt.extend_from_slice(&[0x00, 0x00, 0x01, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]);
    for label in clean.split('.') {
        if label.is_empty() || label.len() > 63 || !label.is_ascii() {
            return None;
        }
        pkt.push(label.len() as u8);
        pkt.extend_from_slice(label.as_bytes());
    }
    pkt.push(0x00); // root label terminator
    pkt.extend_from_slice(&qtype.to_be_bytes());
    pkt.extend_from_slice(&CLASS_IN.to_be_bytes());
    Some(pkt)
}

/// Skips a DNS domain name starting at `offset`, guarding against compression pointer loops.
fn skip_dns_name(buf: &[u8], mut offset: usize) -> Option<usize> {
    let mut jumps = 0u8;
    let mut jumped_end = None;
    loop {
        let len = *buf.get(offset)?;
        if len == 0 {
            return Some(jumped_end.unwrap_or(offset + 1));
        }
        if (len & 0xC0) == 0xC0 {
            let next = *buf.get(offset + 1)?;
            let target = (((len & 0x3F) as usize) << 8) | (next as usize);
            if target >= buf.len() || jumps >= 16 {
                return None;
            }
            if jumped_end.is_none() {
                jumped_end = Some(offset + 2);
            }
            offset = target;
            jumps += 1;
        } else if (len & 0xC0) != 0 {
            return None;
        } else {
            offset = offset.checked_add(1 + len as usize)?;
            if offset > buf.len() {
                return None;
            }
        }
    }
}

/// Parses A and AAAA answer records from a DNS wire-format response.
/// Returns `(addresses, min_ttl_seconds)`.
pub fn parse_dns_response(buf: &[u8]) -> Option<(Vec<IpAddr>, u32)> {
    if buf.len() < 12 {
        return None;
    }
    let flags = u16::from_be_bytes([buf[2], buf[3]]);
    // Must be a response (QR=1) with no error (RCODE=0)
    if (flags & 0x8000) == 0 || (flags & 0x000F) != 0 {
        return None;
    }
    let qdcount = u16::from_be_bytes([buf[4], buf[5]]) as usize;
    let ancount = u16::from_be_bytes([buf[6], buf[7]]) as usize;
    let mut offset = 12usize;

    for _ in 0..qdcount {
        offset = skip_dns_name(buf, offset)?;
        offset = offset.checked_add(4)?; // QTYPE + QCLASS
        if offset > buf.len() {
            return None;
        }
    }

    let mut addrs = Vec::new();
    let mut min_ttl = u32::MAX;
    for _ in 0..ancount {
        offset = skip_dns_name(buf, offset)?;
        if offset + 10 > buf.len() {
            return None;
        }
        let rtype = u16::from_be_bytes([buf[offset], buf[offset + 1]]);
        let rclass = u16::from_be_bytes([buf[offset + 2], buf[offset + 3]]);
        let ttl = u32::from_be_bytes([buf[offset + 4], buf[offset + 5], buf[offset + 6], buf[offset + 7]]);
        let rdlen = u16::from_be_bytes([buf[offset + 8], buf[offset + 9]]) as usize;
        offset += 10;
        if offset + rdlen > buf.len() {
            return None;
        }
        let rdata = &buf[offset..offset + rdlen];
        offset += rdlen;

        if rclass != CLASS_IN {
            continue;
        }
        match (rtype, rdata.len()) {
            (TYPE_A, 4) => {
                addrs.push(IpAddr::V4(Ipv4Addr::new(rdata[0], rdata[1], rdata[2], rdata[3])));
                min_ttl = min_ttl.min(ttl);
            }
            (TYPE_AAAA, 16) => {
                let octets: [u8; 16] = rdata.try_into().ok()?;
                addrs.push(IpAddr::V6(Ipv6Addr::from(octets)));
                min_ttl = min_ttl.min(ttl);
            }
            _ => {}
        }
    }

    let effective_ttl = if min_ttl == u32::MAX { 0 } else { min_ttl };
    Some((addrs, effective_ttl))
}

/// Resolves a hostname using an RFC 8484 DoH endpoint with in-memory TTL caching.
#[allow(dead_code)]
pub fn resolve_doh(endpoint: &str, host: &str) -> Result<Vec<IpAddr>, String> {
    if is_local_or_private_host(host) {
        return Err("Host is local or private".to_string());
    }
    let key = format!("{}|{}", endpoint.trim(), host.trim().to_ascii_lowercase());
    let now = Instant::now();
    if let Ok(guard) = cache().lock() {
        if let Some(entry) = guard.get(&key) {
            if entry.expires > now {
                return Ok(entry.addrs.clone());
            }
        }
    }

    let mut resolved = Vec::new();
    let mut ttl_secs = MIN_CACHE_TTL_SECS;
    for qtype in [TYPE_A, TYPE_AAAA] {
        let Some(query) = build_dns_query(host, qtype) else {
            return Err("Invalid hostname for DoH query".to_string());
        };
        let (status, body) = crate::http::http_request(
            "POST",
            endpoint,
            &[
                ("Accept", "application/dns-message"),
                ("Content-Type", "application/dns-message"),
            ],
            Some(&query),
        )?;
        if status != 200 {
            continue;
        }
        if let Some((addrs, ttl)) = parse_dns_response(&body) {
            if ttl > 0 {
                ttl_secs = (ttl as u64).clamp(MIN_CACHE_TTL_SECS, MAX_CACHE_TTL_SECS);
            }
            resolved.extend(addrs);
        }
    }

    if resolved.is_empty() {
        return Err(format!("DoH returned no A/AAAA records for {host}"));
    }

    if let Ok(mut guard) = cache().lock() {
        if guard.len() >= MAX_CACHE_ENTRIES {
            guard.retain(|_, v| v.expires > now);
            if guard.len() >= MAX_CACHE_ENTRIES {
                guard.clear();
            }
        }
        guard.insert(
            key,
            CacheEntry {
                addrs: resolved.clone(),
                expires: now + Duration::from_secs(ttl_secs),
            },
        );
    }
    Ok(resolved)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_valid_dns_query_packet() {
        let pkt = build_dns_query("example.com", TYPE_A).expect("query");
        assert_eq!(&pkt[0..6], &[0x00, 0x00, 0x01, 0x00, 0x00, 0x01]);
        assert_eq!(&pkt[12..25], b"\x07example\x03com\x00");
        assert_eq!(&pkt[25..29], &[0x00, 0x01, 0x00, 0x01]);
        assert!(build_dns_query("", TYPE_A).is_none());
        assert!(build_dns_query("bad..host", TYPE_A).is_none());
    }

    #[test]
    fn parses_a_and_aaaa_responses_with_compression() {
        let mut resp = build_dns_query("example.com", TYPE_A).unwrap();
        // Mark QR=1, ANCOUNT=2
        resp[2] = 0x81;
        resp[3] = 0x80;
        resp[7] = 0x02;
        // Answer 1: compressed pointer to offset 12, A record, TTL=120, 93.184.216.34
        resp.extend_from_slice(&[0xC0, 0x0C, 0x00, 0x01, 0x00, 0x01]);
        resp.extend_from_slice(&120u32.to_be_bytes());
        resp.extend_from_slice(&4u16.to_be_bytes());
        resp.extend_from_slice(&[93, 184, 216, 34]);
        // Answer 2: compressed pointer to offset 12, AAAA record, TTL=60, ::1
        resp.extend_from_slice(&[0xC0, 0x0C, 0x00, 0x1C, 0x00, 0x01]);
        resp.extend_from_slice(&60u32.to_be_bytes());
        resp.extend_from_slice(&16u16.to_be_bytes());
        resp.extend_from_slice(&Ipv6Addr::LOCALHOST.octets());

        let (addrs, ttl) = parse_dns_response(&resp).expect("parsed");
        assert_eq!(ttl, 60);
        assert_eq!(addrs.len(), 2);
        assert_eq!(addrs[0], IpAddr::V4(Ipv4Addr::new(93, 184, 216, 34)));
        assert_eq!(addrs[1], IpAddr::V6(Ipv6Addr::LOCALHOST));
    }

    #[test]
    fn detects_local_and_private_hosts() {
        assert!(is_local_or_private_host("localhost"));
        assert!(is_local_or_private_host("router.local"));
        assert!(is_local_or_private_host("127.0.0.1"));
        assert!(is_local_or_private_host("192.168.1.1"));
        assert!(is_local_or_private_host("intranet"));
        assert!(!is_local_or_private_host("example.com"));
        assert!(!is_local_or_private_host("93.184.216.34"));
    }

    #[test]
    fn rejects_compression_pointer_loops() {
        // Minimal response with answer name pointing to itself (offset 12 -> 0xC00C)
        let pkt = vec![
            0x00, 0x00, 0x81, 0x80, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00,
            0xC0, 0x0C,
        ];
        assert!(parse_dns_response(&pkt).is_none());
    }
}
