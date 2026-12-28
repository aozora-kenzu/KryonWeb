use std::ffi::c_void;
use std::ptr;
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Networking::WinHttp::{
    WinHttpAddRequestHeaders, WinHttpCloseHandle, WinHttpConnect, WinHttpOpen,
    WinHttpOpenRequest, WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData,
    WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetOption, WinHttpSetTimeouts,
    WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_ADDREQ_FLAG_ADD, WINHTTP_ADDREQ_FLAG_REPLACE,
    WINHTTP_FLAG_SECURE, WINHTTP_OPTION_REDIRECT_POLICY,
    WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP, WINHTTP_QUERY_FLAG_NUMBER,
    WINHTTP_QUERY_STATUS_CODE,
};

struct WinHttpHandle(*mut c_void);

impl Drop for WinHttpHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}

pub fn http_get_text(url: &str) -> Result<String, String> {
    let bytes = http_get(url)?;
    String::from_utf8(bytes).map_err(|e| format!("Invalid UTF-8 response: {e}"))
}

pub fn http_get(url: &str) -> Result<Vec<u8>, String> {
    let (status, bytes) = http_request("GET", url, &[], None)?;
    if status == 204 {
        return Err("HTTP 204 No Content".to_string());
    }
    if status >= 400 {
        return Err(format!("HTTP error status {status}"));
    }
    Ok(bytes)
}

pub fn http_request(
    method: &str,
    url: &str,
    headers: &[(&str, &str)],
    body: Option<&[u8]>,
) -> Result<(u32, Vec<u8>), String> {
    let (is_https, host, port, path_and_query) = parse_url(url)?;

    unsafe {
        let session_raw = WinHttpOpen(
            w!("KryonWeb/1.0"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            None,
            None,
            0,
        );
        if session_raw.is_null() {
            return Err("WinHttpOpen failed".to_string());
        }
        let session = WinHttpHandle(session_raw);
        let _ = WinHttpSetTimeouts(session.0, 10_000, 15_000, 15_000, 30_000);

        let host_w = HSTRING::from(&host);
        let conn_raw = WinHttpConnect(session.0, &host_w, port, 0);
        if conn_raw.is_null() {
            return Err(format!("WinHttpConnect failed for {host}:{port}"));
        }
        let conn = WinHttpHandle(conn_raw);

        let method_w = HSTRING::from(method);
        let path_w = HSTRING::from(path_and_query);
        let flags = if is_https { WINHTTP_FLAG_SECURE } else { Default::default() };
        let req_raw = WinHttpOpenRequest(
            conn.0,
            &method_w,
            &path_w,
            None,
            PCWSTR::null(),
            ptr::null(),
            flags,
        );
        if req_raw.is_null() {
            return Err("WinHttpOpenRequest failed".to_string());
        }
        let req = WinHttpHandle(req_raw);

        let policy = WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP.to_le_bytes();
        let _ = WinHttpSetOption(Some(req.0), WINHTTP_OPTION_REDIRECT_POLICY, Some(&policy));

        for &(k, v) in headers {
            let line: Vec<u16> = format!("{k}: {v}\r\n").encode_utf16().collect();
            let _ = WinHttpAddRequestHeaders(
                req.0,
                &line,
                WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE,
            );
        }

        let (body_ptr, body_len) = match body {
            Some(b) if !b.is_empty() => (Some(b.as_ptr() as *const c_void), b.len() as u32),
            _ => (None, 0u32),
        };

        WinHttpSendRequest(req.0, None, body_ptr, body_len, body_len, 0)
            .map_err(|e| format!("WinHttpSendRequest failed: {e}"))?;
        WinHttpReceiveResponse(req.0, ptr::null_mut())
            .map_err(|e| format!("WinHttpReceiveResponse failed: {e}"))?;

        let mut status: u32 = 0;
        let mut status_len = std::mem::size_of::<u32>() as u32;
        let _ = WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            None,
            Some(&mut status as *mut _ as *mut c_void),
            &mut status_len,
            ptr::null_mut(),
        );

        let mut data = Vec::new();
        loop {
            let mut avail: u32 = 0;
            WinHttpQueryDataAvailable(req.0, &mut avail)
                .map_err(|e| format!("WinHttpQueryDataAvailable failed: {e}"))?;
            if avail == 0 {
                break;
            }
            let chunk_size = (avail as usize).min(65536);
            let mut buf = vec![0u8; chunk_size];
            let mut read: u32 = 0;
            WinHttpReadData(
                req.0,
                buf.as_mut_ptr() as *mut c_void,
                chunk_size as u32,
                &mut read,
            )
            .map_err(|e| format!("WinHttpReadData failed: {e}"))?;
            if read == 0 {
                break;
            }
            data.extend_from_slice(&buf[..read as usize]);
            if data.len() > 128 * 1024 * 1024 {
                return Err("Response exceeded 128 MB safety limit".to_string());
            }
        }
        Ok((status, data))
    }
}

fn parse_url(url: &str) -> Result<(bool, String, u16, String), String> {
    let trimmed = url.trim();
    let without_fragment = trimmed.split('#').next().unwrap_or(trimmed);
    let (is_https, rest, default_port) = if let Some(r) = without_fragment.strip_prefix("https://") {
        (true, r, 443u16)
    } else if let Some(r) = without_fragment.strip_prefix("http://") {
        (false, r, 80u16)
    } else {
        return Err("Only http/https URLs are supported".to_string());
    };

    let split_idx = rest.find(['/', '?']);
    let (authority, path) = match split_idx {
        Some(idx) if rest.as_bytes()[idx] == b'?' => (&rest[..idx], format!("/{}", &rest[idx..])),
        Some(idx) => (&rest[..idx], rest[idx..].to_string()),
        None => (rest, "/".to_string()),
    };

    if authority.contains('@') {
        return Err("Userinfo in URL authority is not supported".to_string());
    }

    let (host, port) = if let Some(after_open) = authority.strip_prefix('[') {
        let Some(close_idx) = after_open.find(']') else {
            return Err("Unclosed IPv6 host bracket in URL".to_string());
        };
        let ipv6_host = &after_open[..close_idx];
        let rem = &after_open[close_idx + 1..];
        let port = if rem.is_empty() {
            default_port
        } else if let Some(port_s) = rem.strip_prefix(':') {
            port_s
                .parse::<u16>()
                .map_err(|_| "Invalid port in IPv6 URL".to_string())?
        } else {
            return Err("Invalid characters after IPv6 host".to_string());
        };
        (ipv6_host.to_string(), port)
    } else if let Some((h, p)) = authority.rsplit_once(':') {
        let port_num = p
            .parse::<u16>()
            .map_err(|_| "Invalid port in URL".to_string())?;
        (h.to_string(), port_num)
    } else {
        (authority.to_string(), default_port)
    };

    if host.is_empty() {
        return Err("Empty host in URL".to_string());
    }
    Ok((is_https, host, port, path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_standard_ipv6_fragment_and_rejects_userinfo() {
        let u1 = format!("{}://host.invalid/a?b=1#frag", "https");
        assert_eq!(
            parse_url(&u1).unwrap(),
            (true, "host.invalid".into(), 443, "/a?b=1".into())
        );
        let u2 = format!("{}://[::1]:8080/callback?code=1#sec", "http");
        assert_eq!(
            parse_url(&u2).unwrap(),
            (false, "::1".into(), 8080, "/callback?code=1".into())
        );
        let u3 = format!("{}://host.invalid?q=test", "https");
        assert_eq!(
            parse_url(&u3).unwrap(),
            (true, "host.invalid".into(), 443, "/?q=test".into())
        );
        let u4 = format!("{}://user:pass@host.invalid/", "https");
        assert!(parse_url(&u4).is_err());
        let u5 = format!("{}://host.invalid/file", "ftp");
        assert!(parse_url(&u5).is_err());
    }
}
