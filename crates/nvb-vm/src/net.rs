//! NVB.Net: HTTP/HTTPS client, TCP, UDP and DNS.
use crate::value::*;
use std::cell::RefCell;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream, ToSocketAddrs, UdpSocket};
use std::rc::Rc;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct HttpResp {
    pub status: i64,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl HttpResp {
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).to_string()
    }
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }
}

#[derive(Debug)]
pub struct TcpConn {
    pub reader: Option<BufReader<TcpStream>>,
}

fn net_err<T>(msg: impl Into<String>) -> Result<T, RtErr> {
    rt("NetworkException", msg)
}

fn native(n: NativeObj) -> Value {
    Value::Native(Rc::new(RefCell::new(n)))
}

fn parse_url(u: &str) -> Result<(bool, String, u16, String), RtErr> {
    let (tls, rest) = if let Some(r) = u.strip_prefix("https://") {
        (true, r)
    } else if let Some(r) = u.strip_prefix("http://") {
        (false, r)
    } else {
        return net_err(format!("unsupported URL '{}': it must start with http:// or https://", u));
    };
    let (auth, path) = match rest.find('/') {
        Some(i) => (&rest[..i], rest[i..].to_string()),
        None => (rest, "/".to_string()),
    };
    let (host, port) = match auth.rsplit_once(':') {
        Some((h, p)) => (h.to_string(), p.parse::<u16>().map_err(|_| RtErr { kind: "NetworkException", message: format!("invalid port in '{}'", u) })?),
        None => (auth.to_string(), if tls { 443 } else { 80 }),
    };
    if host.is_empty() {
        return net_err(format!("missing host in '{}'", u));
    }
    Ok((tls, host, port, path))
}

fn connect(host: &str, port: u16) -> Result<TcpStream, RtErr> {
    let addr = (host, port).to_socket_addrs().map_err(|e| RtErr { kind: "NetworkException", message: format!("cannot resolve '{}': {}", host, e) })?.next();
    let Some(addr) = addr else { return net_err(format!("cannot resolve '{}'", host)) };
    let s = TcpStream::connect_timeout(&addr, Duration::from_secs(15)).map_err(|e| RtErr { kind: "NetworkException", message: format!("cannot connect to {}:{}: {}", host, port, e) })?;
    let _ = s.set_read_timeout(Some(Duration::from_secs(30)));
    let _ = s.set_write_timeout(Some(Duration::from_secs(30)));
    Ok(s)
}

fn exchange<S: Read + Write>(s: &mut S, req: &[u8]) -> Result<Vec<u8>, RtErr> {
    s.write_all(req).map_err(|e| RtErr { kind: "NetworkException", message: format!("send failed: {}", e) })?;
    let _ = s.flush();
    let mut buf = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        match s.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                buf.extend_from_slice(&chunk[..n]);
                if response_complete(&buf) {
                    break;
                }
            }
            Err(e) => {
                // TLS peers often close without close_notify once the body is complete
                if buf.is_empty() {
                    return net_err(format!("receive failed: {}", e));
                }
                break;
            }
        }
    }
    Ok(buf)
}

/// True once the buffered response is complete (Content-Length reached or the chunked terminator seen).
fn response_complete(buf: &[u8]) -> bool {
    let Some(split) = buf.windows(4).position(|w| w == b"\r\n\r\n") else { return false };
    let head = String::from_utf8_lossy(&buf[..split]).to_lowercase();
    let body = &buf[split + 4..];
    if head.contains("transfer-encoding: chunked") {
        return body.ends_with(b"0\r\n\r\n");
    }
    if let Some(l) = head.lines().find_map(|l| l.strip_prefix("content-length:")) {
        if let Ok(n) = l.trim().parse::<usize>() {
            return body.len() >= n;
        }
    }
    false
}

fn dechunk(body: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < body.len() {
        let Some(nl) = body[i..].windows(2).position(|w| w == b"\r\n") else { break };
        let size_str = String::from_utf8_lossy(&body[i..i + nl]);
        let size = usize::from_str_radix(size_str.split(';').next().unwrap_or("0").trim(), 16).unwrap_or(0);
        i += nl + 2;
        if size == 0 || i + size > body.len() {
            if size != 0 {
                out.extend_from_slice(&body[i..]);
            }
            break;
        }
        out.extend_from_slice(&body[i..i + size]);
        i += size + 2;
    }
    out
}

pub fn parse_response(raw: &[u8]) -> Result<HttpResp, RtErr> {
    let Some(split) = raw.windows(4).position(|w| w == b"\r\n\r\n") else { return net_err("malformed HTTP response") };
    let head = String::from_utf8_lossy(&raw[..split]).to_string();
    let mut lines = head.lines();
    let status_line = lines.next().unwrap_or("");
    let status = status_line.split_whitespace().nth(1).and_then(|s| s.parse::<i64>().ok());
    let Some(status) = status else { return net_err(format!("malformed HTTP status line '{}'", status_line)) };
    let headers: Vec<(String, String)> = lines.filter_map(|l| l.split_once(':').map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))).collect();
    let mut body = raw[split + 4..].to_vec();
    if headers.iter().any(|(k, v)| k.eq_ignore_ascii_case("transfer-encoding") && v.to_lowercase().contains("chunked")) {
        body = dechunk(&body);
    }
    Ok(HttpResp { status, headers, body })
}

pub fn http_request(method: &str, url: &str, body: Option<(&str, &str)>, extra: &[(String, String)], redirects: u32) -> Result<HttpResp, RtErr> {
    let (tls, host, port, path) = parse_url(url)?;
    let mut req = format!("{} {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: nvb\r\nAccept: */*\r\nConnection: close\r\n", method, path, host);
    for (k, v) in extra {
        req.push_str(&format!("{}: {}\r\n", k, v));
    }
    let payload: Vec<u8> = match body {
        Some((b, ct)) => {
            req.push_str(&format!("Content-Type: {}\r\nContent-Length: {}\r\n", ct, b.len()));
            b.as_bytes().to_vec()
        }
        None => {
            if method != "GET" {
                req.push_str("Content-Length: 0\r\n");
            }
            vec![]
        }
    };
    req.push_str("\r\n");
    let mut bytes = req.into_bytes();
    bytes.extend_from_slice(&payload);
    let tcp = connect(&host, port)?;
    let raw = if tls {
        let mut roots = rustls::RootCertStore::empty();
        roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        let config = rustls::ClientConfig::builder().with_root_certificates(roots).with_no_client_auth();
        let name = rustls::pki_types::ServerName::try_from(host.clone()).map_err(|_| RtErr { kind: "NetworkException", message: format!("invalid host name '{}'", host) })?;
        let conn = rustls::ClientConnection::new(std::sync::Arc::new(config), name).map_err(|e| RtErr { kind: "NetworkException", message: format!("TLS error: {}", e) })?;
        let mut stream = rustls::StreamOwned::new(conn, tcp);
        exchange(&mut stream, &bytes)?
    } else {
        let mut tcp = tcp;
        exchange(&mut tcp, &bytes)?
    };
    let resp = parse_response(&raw)?;
    if matches!(resp.status, 301 | 302 | 303 | 307 | 308) && redirects < 5 {
        if let Some(loc) = resp.header("location") {
            let next = if loc.starts_with("http://") || loc.starts_with("https://") {
                loc.to_string()
            } else {
                format!("{}://{}:{}{}", if tls { "https" } else { "http" }, host, port, if loc.starts_with('/') { loc.to_string() } else { format!("/{}", loc) })
            };
            let (m, b) = if resp.status == 303 { ("GET", None) } else { (method, body) };
            return http_request(m, &next, b, extra, redirects + 1);
        }
    }
    Ok(resp)
}

pub fn call_static(name: &str, a: &[Value]) -> Result<Value, RtErr> {
    let s = |i: usize| a[i].display();
    Ok(match name {
        "Http.Get" => native(NativeObj::Http(http_request("GET", &s(0), None, &[], 0)?)),
        "Http.GetString" => {
            let r = http_request("GET", &s(0), None, &[], 0)?;
            if !(200..300).contains(&r.status) {
                return net_err(format!("HTTP {} for {}", r.status, s(0)));
            }
            Value::str(r.text())
        }
        "Http.Post" | "Http.Put" => {
            let ct = a.get(2).map(|v| v.display()).unwrap_or_else(|| "text/plain; charset=utf-8".into());
            let m = if name == "Http.Post" { "POST" } else { "PUT" };
            native(NativeObj::Http(http_request(m, &s(0), Some((&s(1), &ct)), &[], 0)?))
        }
        "Http.Delete" => native(NativeObj::Http(http_request("DELETE", &s(0), None, &[], 0)?)),
        "Dns.Resolve" => {
            let host = s(0);
            match (host.as_str(), 0u16).to_socket_addrs() {
                Ok(mut it) => match it.next() {
                    Some(a) => Value::str(a.ip().to_string()),
                    None => return net_err(format!("no address found for '{}'", host)),
                },
                Err(e) => return net_err(format!("cannot resolve '{}': {}", host, e)),
            }
        }
        "Tcp.Connect" => {
            let c = connect(&s(0), a[1].as_i64().unwrap_or(0) as u16)?;
            native(NativeObj::Tcp(TcpConn { reader: Some(BufReader::new(c)) }))
        }
        "Tcp.Listen" => match TcpListener::bind(("0.0.0.0", a[0].as_i64().unwrap_or(0) as u16)) {
            Ok(l) => native(NativeObj::TcpServer(l)),
            Err(e) => return net_err(format!("cannot listen on port {}: {}", a[0].display(), e)),
        },
        "Udp.Bind" => match UdpSocket::bind(("0.0.0.0", a[0].as_i64().unwrap_or(0) as u16)) {
            Ok(u) => native(NativeObj::Udp(u)),
            Err(e) => return net_err(format!("cannot bind UDP port {}: {}", a[0].display(), e)),
        },
        _ => return rt("InvalidOperationException", format!("unknown built-in '{}'", name)),
    })
}

pub fn http_prop(r: &HttpResp, name: &str) -> Result<Value, RtErr> {
    Ok(match name {
        "statuscode" => Value::Int(r.status as i32),
        "text" => Value::str(r.text()),
        "ok" => Value::Bool((200..300).contains(&r.status)),
        _ => return rt("InvalidOperationException", format!("HttpResponse has no property '{}'", name)),
    })
}

pub fn http_method(r: &HttpResp, name: &str, a: &[Value]) -> Result<Value, RtErr> {
    Ok(match name {
        "header" => match r.header(&a[0].display()) {
            Some(v) => Value::str(v),
            None => Value::Nothing,
        },
        "json" => match crate::json::parse(&r.text()) {
            Ok(j) => native(NativeObj::Json(crate::json::jref(j))),
            Err(e) => return rt("FormatException", format!("invalid JSON in the response: {}", e)),
        },
        "withheader" | "withcookie" | "withstatus" => {
            let mut n = r.clone();
            match name {
                "withheader" => n.headers.push((a[0].display(), a[1].display())),
                "withcookie" => n.headers.push(("Set-Cookie".into(), format!("{}={}; Path=/; HttpOnly", a[0].display(), a[1].display()))),
                _ => n.status = a[0].as_i64().unwrap_or(200),
            }
            native(NativeObj::Http(n))
        }
        _ => return rt("InvalidOperationException", format!("HttpResponse has no method '{}'", name)),
    })
}

pub fn tcp_method(c: &mut TcpConn, name: &str, a: &[Value]) -> Result<Value, RtErr> {
    let Some(r) = c.reader.as_mut() else { return net_err("the connection is closed") };
    Ok(match name {
        "send" => {
            r.get_mut().write_all(a[0].display().as_bytes()).map_err(|e| RtErr { kind: "NetworkException", message: format!("send failed: {}", e) })?;
            Value::Nothing
        }
        "receiveline" => {
            let mut line = String::new();
            match r.read_line(&mut line) {
                Ok(0) => Value::Nothing,
                Ok(_) => Value::str(line.trim_end_matches(['\r', '\n'])),
                Err(e) => return net_err(format!("receive failed: {}", e)),
            }
        }
        "receive" => {
            let n = a[0].as_i64().unwrap_or(0).max(0) as usize;
            let mut buf = vec![0u8; n];
            match r.read(&mut buf) {
                Ok(k) => Value::str(String::from_utf8_lossy(&buf[..k])),
                Err(e) => return net_err(format!("receive failed: {}", e)),
            }
        }
        "close" => {
            c.reader = None;
            Value::Nothing
        }
        _ => return rt("InvalidOperationException", format!("TcpClient has no method '{}'", name)),
    })
}

pub fn tcp_server_method(l: &TcpListener, name: &str) -> Result<Value, RtErr> {
    Ok(match name {
        "accept" => match l.accept() {
            Ok((s, _)) => {
                let _ = s.set_read_timeout(Some(Duration::from_secs(30)));
                native(NativeObj::Tcp(TcpConn { reader: Some(BufReader::new(s)) }))
            }
            Err(e) => return net_err(format!("accept failed: {}", e)),
        },
        "close" => Value::Nothing,
        _ => return rt("InvalidOperationException", format!("TcpServer has no method '{}'", name)),
    })
}

pub fn udp_method(u: &UdpSocket, name: &str, a: &[Value]) -> Result<Value, RtErr> {
    Ok(match name {
        "sendto" => {
            let addr = (a[0].display(), a[1].as_i64().unwrap_or(0) as u16);
            match u.send_to(a[2].display().as_bytes(), addr) {
                Ok(_) => Value::Nothing,
                Err(e) => return net_err(format!("send failed: {}", e)),
            }
        }
        "receive" => {
            let ms = a.first().and_then(|v| v.as_i64()).unwrap_or(0);
            let _ = u.set_read_timeout(if ms > 0 { Some(Duration::from_millis(ms as u64)) } else { None });
            let mut buf = vec![0u8; 65535];
            match u.recv_from(&mut buf) {
                Ok((n, _)) => Value::str(String::from_utf8_lossy(&buf[..n])),
                Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => Value::Nothing,
                Err(e) => return net_err(format!("receive failed: {}", e)),
            }
        }
        "close" => Value::Nothing,
        _ => return rt("InvalidOperationException", format!("UdpSocket has no method '{}'", name)),
    })
}
