//! NVB.Web: a small HTTP/1.1 server with routing, middleware, static files, cookies and sessions.
use crate::net::HttpResp;
use crate::value::*;
use crate::vm::Vm;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

#[derive(Debug)]
pub struct Route {
    method: String,
    segs: Vec<String>,
    handler: Value,
}

#[derive(Debug)]
pub struct ServerState {
    pub port: u16,
    listener: TcpListener,
    routes: RefCell<Vec<Route>>,
    middleware: RefCell<Vec<Value>>,
    statics: RefCell<Vec<(String, PathBuf)>>,
    sessions: RefCell<HashMap<String, Rc<RefCell<Dict>>>>,
    stop: Cell<bool>,
    counter: Cell<u64>,
}

#[derive(Debug)]
pub struct Request {
    pub method: String,
    pub path: String,
    query: Vec<(String, String)>,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
    params: Vec<(String, String)>,
    cookies: Vec<(String, String)>,
    server: Rc<ServerState>,
    session: RefCell<Option<(String, Rc<RefCell<Dict>>)>>,
    new_session: Cell<bool>,
}

fn native(n: NativeObj) -> Value {
    Value::Native(Rc::new(RefCell::new(n)))
}

fn url_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() + 0 && i + 2 <= b.len() - 1 => {
                if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                    out.push(v);
                    i += 2;
                } else {
                    out.push(b'%');
                }
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn text_resp(status: i64, ct: &str, body: &str) -> HttpResp {
    HttpResp { status, headers: vec![("Content-Type".into(), ct.into())], body: body.as_bytes().to_vec() }
}

pub fn call_static(name: &str, a: &[Value]) -> Result<Value, RtErr> {
    Ok(match name {
        "WebServer.Create" => {
            let port = a[0].as_i64().unwrap_or(0) as u16;
            let listener = TcpListener::bind(("0.0.0.0", port)).map_err(|e| RtErr { kind: "NetworkException", message: format!("cannot listen on port {}: {}", port, e) })?;
            let port = listener.local_addr().map(|a| a.port()).unwrap_or(port);
            native(NativeObj::Server(Rc::new(ServerState {
                port,
                listener,
                routes: RefCell::new(vec![]),
                middleware: RefCell::new(vec![]),
                statics: RefCell::new(vec![]),
                sessions: RefCell::new(HashMap::new()),
                stop: Cell::new(false),
                counter: Cell::new(0),
            })))
        }
        "Web.Json" => {
            let j = crate::json::from_value(&a[0], 0)?;
            let body = crate::json::to_string(&j.borrow(), false);
            native(NativeObj::Http(text_resp(200, "application/json; charset=utf-8", &body)))
        }
        "Web.Text" => native(NativeObj::Http(text_resp(a.get(1).and_then(|v| v.as_i64()).unwrap_or(200), "text/plain; charset=utf-8", &a[0].display()))),
        "Web.Html" => native(NativeObj::Http(text_resp(200, "text/html; charset=utf-8", &a[0].display()))),
        "Web.Redirect" => native(NativeObj::Http(HttpResp { status: 302, headers: vec![("Location".into(), a[0].display())], body: vec![] })),
        "Web.Status" => native(NativeObj::Http(text_resp(a[0].as_i64().unwrap_or(500), "text/plain; charset=utf-8", &a[1].display()))),
        _ => return rt("InvalidOperationException", format!("unknown built-in '{}'", name)),
    })
}

pub fn server_prop(s: &ServerState, name: &str) -> Result<Value, RtErr> {
    match name {
        "port" => Ok(Value::Int(s.port as i32)),
        _ => rt("InvalidOperationException", format!("WebServer has no property '{}'", name)),
    }
}

/// Methods of WebServer; those that run handlers need the VM.
pub fn server_method(vm: &mut Vm, s: &Rc<ServerState>, name: &str, a: &[Value]) -> Result<Value, RtErr> {
    match name {
        "get" | "post" | "put" | "delete" => {
            let path = a[0].display();
            let segs = path.trim_matches('/').split('/').filter(|x| !x.is_empty()).map(|x| x.to_string()).collect();
            s.routes.borrow_mut().push(Route { method: name.to_uppercase(), segs, handler: a[1].clone() });
            Ok(Value::Nothing)
        }
        "use" => {
            s.middleware.borrow_mut().push(a[0].clone());
            Ok(Value::Nothing)
        }
        "staticfiles" => {
            s.statics.borrow_mut().push((format!("/{}", a[0].display().trim_matches('/')), PathBuf::from(a[1].display())));
            Ok(Value::Nothing)
        }
        "handlerequests" => {
            for _ in 0..a[0].as_i64().unwrap_or(1).max(0) {
                serve_one(vm, s)?;
            }
            Ok(Value::Nothing)
        }
        "start" => {
            while !s.stop.get() {
                serve_one(vm, s)?;
            }
            Ok(Value::Nothing)
        }
        "stop" => {
            s.stop.set(true);
            Ok(Value::Nothing)
        }
        _ => rt("InvalidOperationException", format!("WebServer has no method '{}'", name)),
    }
}

pub fn request_prop(r: &Rc<Request>, name: &str) -> Result<Value, RtErr> {
    Ok(match name {
        "method" => Value::str(&r.method),
        "path" => Value::str(&r.path),
        "body" => Value::str(String::from_utf8_lossy(&r.body)),
        "session" => {
            let mut cur = r.session.borrow_mut();
            if cur.is_none() {
                let sid = r.cookies.iter().find(|(k, _)| k == "nvb_sid").map(|(_, v)| v.clone());
                let mut sessions = r.server.sessions.borrow_mut();
                let (id, dict) = match sid.and_then(|id| sessions.get(&id).cloned().map(|d| (id, d))) {
                    Some(x) => x,
                    None => {
                        let n = r.server.counter.get() + 1;
                        r.server.counter.set(n);
                        let seed = crate::datetime::utc_now() as u64 ^ (n.wrapping_mul(0x9E37_79B9_7F4A_7C15));
                        let mut h: u64 = 0xcbf29ce484222325;
                        for b in seed.to_le_bytes().iter().chain(r.path.as_bytes()) {
                            h ^= *b as u64;
                            h = h.wrapping_mul(0x100000001b3);
                        }
                        let id = format!("{:016x}{:08x}", h, n);
                        let d = Rc::new(RefCell::new(Dict::default()));
                        sessions.insert(id.clone(), d.clone());
                        r.new_session.set(true);
                        (id, d)
                    }
                };
                *cur = Some((id, dict));
            }
            Value::Dict(cur.as_ref().unwrap().1.clone())
        }
        _ => return rt("InvalidOperationException", format!("HttpRequest has no property '{}'", name)),
    })
}

pub fn request_method(r: &Rc<Request>, name: &str, a: &[Value]) -> Result<Value, RtErr> {
    let find = |list: &Vec<(String, String)>, ci: bool| -> Value {
        let k = a[0].display();
        match list.iter().find(|(n, _)| if ci { n.eq_ignore_ascii_case(&k) } else { *n == k }) {
            Some((_, v)) => Value::str(v),
            None => Value::Nothing,
        }
    };
    Ok(match name {
        "query" => find(&r.query, false),
        "header" => find(&r.headers, true),
        "param" => find(&r.params, false),
        "cookie" => find(&r.cookies, false),
        "json" => match crate::json::parse(&String::from_utf8_lossy(&r.body)) {
            Ok(j) => native(NativeObj::Json(crate::json::jref(j))),
            Err(e) => return rt("FormatException", format!("invalid JSON in the request body: {}", e)),
        },
        _ => return rt("InvalidOperationException", format!("HttpRequest has no method '{}'", name)),
    })
}

fn reason(status: i64) -> &'static str {
    match status {
        200 => "OK",
        201 => "Created",
        204 => "No Content",
        301 => "Moved Permanently",
        302 => "Found",
        304 => "Not Modified",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        500 => "Internal Server Error",
        _ => "OK",
    }
}

fn mime(path: &std::path::Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase().as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" => "application/javascript; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "txt" => "text/plain; charset=utf-8",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        _ => "application/octet-stream",
    }
}

fn write_response(stream: &mut TcpStream, r: &HttpResp) {
    let mut head = format!("HTTP/1.1 {} {}\r\nContent-Length: {}\r\nConnection: close\r\n", r.status, reason(r.status), r.body.len());
    for (k, v) in &r.headers {
        head.push_str(&format!("{}: {}\r\n", k, v));
    }
    head.push_str("\r\n");
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(&r.body);
    let _ = stream.flush();
}

fn to_response(v: &Value) -> Result<HttpResp, RtErr> {
    Ok(match v {
        Value::Nothing => HttpResp { status: 204, headers: vec![], body: vec![] },
        Value::Str(s) => {
            let ct = if s.trim_start().starts_with('<') { "text/html; charset=utf-8" } else { "text/plain; charset=utf-8" };
            text_resp(200, ct, s)
        }
        Value::Native(n) => match &*n.borrow() {
            NativeObj::Http(r) => r.clone(),
            NativeObj::Json(j) => text_resp(200, "application/json; charset=utf-8", &crate::json::to_string(&j.borrow(), false)),
            _ => return rt("InvalidCastException", "a handler returned a value that is not a response"),
        },
        Value::List(_) | Value::Array(_) | Value::Dict(_) => {
            let j = crate::json::from_value(v, 0)?;
            let body = crate::json::to_string(&j.borrow(), false);
            text_resp(200, "application/json; charset=utf-8", &body)
        }
        other => text_resp(200, "text/plain; charset=utf-8", &other.display()),
    })
}

fn read_request(stream: &TcpStream) -> Result<(String, String, Vec<(String, String)>, Vec<(String, String)>, Vec<u8>), String> {
    let mut reader = BufReader::new(stream.try_clone().map_err(|e| e.to_string())?);
    let mut line = String::new();
    reader.read_line(&mut line).map_err(|e| e.to_string())?;
    let mut parts = line.split_whitespace();
    let (Some(method), Some(target)) = (parts.next(), parts.next()) else { return Err("malformed request line".into()) };
    let mut headers = Vec::new();
    loop {
        let mut h = String::new();
        let n = reader.read_line(&mut h).map_err(|e| e.to_string())?;
        if n == 0 || h.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            headers.push((k.trim().to_string(), v.trim().to_string()));
        }
        if headers.len() > 100 {
            return Err("too many headers".into());
        }
    }
    let len = headers.iter().find(|(k, _)| k.eq_ignore_ascii_case("content-length")).and_then(|(_, v)| v.parse::<usize>().ok()).unwrap_or(0);
    if len > 10 * 1024 * 1024 {
        return Err("request body too large".into());
    }
    let mut body = vec![0u8; len];
    reader.read_exact(&mut body).map_err(|e| e.to_string())?;
    let (path, qs) = match target.split_once('?') {
        Some((p, q)) => (p.to_string(), q.to_string()),
        None => (target.to_string(), String::new()),
    };
    let query = qs.split('&').filter(|x| !x.is_empty()).map(|kv| match kv.split_once('=') {
        Some((k, v)) => (url_decode(k), url_decode(v)),
        None => (url_decode(kv), String::new()),
    }).collect();
    Ok((method.to_uppercase(), url_decode(&path), headers, query, body))
}

pub fn serve_one(vm: &mut Vm, srv: &Rc<ServerState>) -> Result<(), RtErr> {
    let (mut stream, _) = srv.listener.accept().map_err(|e| RtErr { kind: "NetworkException", message: format!("accept failed: {}", e) })?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let (method, path, headers, query, body) = match read_request(&stream) {
        Ok(r) => r,
        Err(e) => {
            write_response(&mut stream, &text_resp(400, "text/plain; charset=utf-8", &format!("Bad Request: {}", e)));
            return Ok(());
        }
    };
    let cookies: Vec<(String, String)> = headers
        .iter()
        .filter(|(k, _)| k.eq_ignore_ascii_case("cookie"))
        .flat_map(|(_, v)| v.split(';').filter_map(|c| c.split_once('=').map(|(a, b)| (a.trim().to_string(), b.trim().to_string()))).collect::<Vec<_>>())
        .collect();
    // route lookup
    let segs: Vec<&str> = path.trim_matches('/').split('/').filter(|x| !x.is_empty()).collect();
    let mut found: Option<(Value, Vec<(String, String)>)> = None;
    let mut path_known = false;
    for r in srv.routes.borrow().iter() {
        if r.segs.len() != segs.len() {
            continue;
        }
        let mut params = Vec::new();
        let ok = r.segs.iter().zip(&segs).all(|(p, s)| {
            if let Some(name) = p.strip_prefix(':') {
                params.push((name.to_string(), url_decode(s)));
                true
            } else {
                p == s
            }
        });
        if ok {
            path_known = true;
            if r.method == method {
                found = Some((r.handler.clone(), params));
                break;
            }
        }
    }
    let params = found.as_ref().map(|f| f.1.clone()).unwrap_or_default();
    let req = Rc::new(Request { method: method.clone(), path: path.clone(), query, headers, body, params, cookies, server: srv.clone(), session: RefCell::new(None), new_session: Cell::new(false) });
    let req_val = native(NativeObj::Request(req.clone()));
    let mut result: Option<Result<HttpResp, RtErr>> = None;
    // middleware
    let mws: Vec<Value> = srv.middleware.borrow().clone();
    for mw in mws {
        match vm.call_value_sync(&mw, vec![req_val.clone()]) {
            Ok(Value::Nothing) => {}
            Ok(v) => {
                result = Some(to_response(&v));
                break;
            }
            Err(e) => {
                result = Some(Err(e));
                break;
            }
        }
    }
    if result.is_none() && method == "GET" {
        for (prefix, dir) in srv.statics.borrow().iter() {
            if path == *prefix || path.starts_with(&format!("{}/", prefix.trim_end_matches('/'))) {
                let rel = path[prefix.len()..].trim_start_matches('/');
                if rel.split('/').any(|p| p == ".." || p.contains('\\')) {
                    result = Some(Ok(text_resp(403, "text/plain; charset=utf-8", "Forbidden")));
                } else {
                    let mut p = dir.join(rel);
                    if p.is_dir() {
                        p = p.join("index.html");
                    }
                    if let Ok(bytes) = std::fs::read(&p) {
                        result = Some(Ok(HttpResp { status: 200, headers: vec![("Content-Type".into(), mime(&p).into())], body: bytes }));
                    }
                }
                break;
            }
        }
    }
    if result.is_none() {
        result = Some(match found {
            Some((h, _)) => vm.call_value_sync(&h, vec![req_val]).and_then(|v| to_response(&v)),
            None if path_known => Ok(text_resp(405, "text/plain; charset=utf-8", "Method Not Allowed")),
            None => Ok(text_resp(404, "text/plain; charset=utf-8", "Not Found")),
        });
    }
    let mut resp = match result.unwrap() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("web: handler failed: {}: {}", e.kind, e.message);
            text_resp(500, "text/plain; charset=utf-8", &format!("Internal Server Error: {}", e.message))
        }
    };
    if req.new_session.get() {
        if let Some((id, _)) = req.session.borrow().as_ref() {
            resp.headers.push(("Set-Cookie".into(), format!("nvb_sid={}; Path=/; HttpOnly", id)));
        }
    }
    write_response(&mut stream, &resp);
    Ok(())
}
