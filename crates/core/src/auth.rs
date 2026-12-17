//! Accounts: valid offline names, offline UUIDs (same as Java) and Microsoft sign-in (OAuth2 + PKCE over a localhost port).
use crate::net;
use crate::util::Res;
use md5::{Digest, Md5};
use serde_json::{json, Value};
use sha2::Sha256;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};


/// 3–16 letters, digits or _; invalid characters are removed and names shorter than 3 characters are padded.
pub fn valid_username(name: &str) -> String {
    let mut s: String = name.trim().chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').take(16).collect();
    if s.len() < 3 { s = format!("{s}Player").chars().take(16).collect(); }
    s
}

pub fn is_valid_username(name: &str) -> bool {
    (3..=16).contains(&name.len()) && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Offline UUID = version 3 UUID of "OfflinePlayer:<name>" (same as Java's UUID.nameUUIDFromBytes and the vanilla launcher).
pub fn offline_uuid(name: &str) -> String {
    let mut h: [u8; 16] = Md5::digest(format!("OfflinePlayer:{name}").as_bytes()).into();
    h[6] = (h[6] & 0x0f) | 0x30;
    h[8] = (h[8] & 0x3f) | 0x80;
    let x = hex::encode(h);
    format!("{}-{}-{}-{}-{}", &x[0..8], &x[8..12], &x[12..16], &x[16..20], &x[20..32])
}

// ---------------------------------------------------------------- Microsoft
const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

pub fn base64url(data: &[u8]) -> String {
    let mut o = String::new();
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        o.push(B64[(n >> 18) as usize & 63] as char);
        o.push(B64[(n >> 12) as usize & 63] as char);
        if c.len() > 1 { o.push(B64[(n >> 6) as usize & 63] as char); }
        if c.len() > 2 { o.push(B64[n as usize & 63] as char); }
    }
    o
}

pub fn pkce_challenge(verifier: &str) -> String { base64url(&Sha256::digest(verifier.as_bytes())) }

fn rand_hex(n: usize) -> String { let mut b = vec![0u8; n]; let _ = getrandom::getrandom(&mut b); hex::encode(b) }

pub struct LoginSession { pub url: String, pub state: String, pub verifier: String, pub redirect: String, listener: TcpListener }

#[derive(Clone, Debug)]
pub struct McSession { pub name: String, pub uuid: String, pub access_token: String, pub refresh_token: String }

const SCOPE: &str = "XboxLive.signin offline_access";

pub fn start_login(client_id: &str) -> Res<LoginSession> {
    if client_id.trim().is_empty() { return Err("NeedClientId".into()); }
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| format!("Could not open a localhost port: {e}"))?;
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let redirect = format!("http://localhost:{port}");
    let (state, verifier) = (rand_hex(16), rand_hex(32));
    let url = format!("{}/authorize?client_id={}&response_type=code&redirect_uri={}&scope={}&state={}&code_challenge={}&code_challenge_method=S256&prompt=select_account",
        crate::endpoints::ms_authority_url(), net::url_encode(client_id.trim()), net::url_encode(&redirect), net::url_encode(SCOPE), state, pkce_challenge(&verifier));
    Ok(LoginSession { url, state, verifier, redirect, listener })
}

fn query_param(q: &str, key: &str) -> Option<String> {
    q.split('&').find_map(|kv| kv.split_once('=').filter(|(k, _)| *k == key).map(|(_, v)| net::url_decode(v)))
}

/// Waits for the browser to redirect back to localhost and returns the `code`. `page` = (success title, error title, hint).
pub fn wait_for_code(s: &LoginSession, cancel: &AtomicBool, timeout_secs: u64, page: (&str, &str, &str)) -> Res<String> {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(timeout_secs);
    let port = s.listener.local_addr().map_err(|e| e.to_string())?.port();
    while std::time::Instant::now() < end {
        if cancel.load(Ordering::Relaxed) { return Err("cancelled".into()); }
        match s.listener.accept() {
            Ok((mut st, _)) => {
                let _ = st.set_nonblocking(false);
                let _ = st.set_read_timeout(Some(std::time::Duration::from_secs(3)));
                let mut buf = vec![0u8; 8192];
                let n = st.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).into_owned();
                let line = req.lines().next().unwrap_or("");
                let host_ok = req.lines().any(|l| { let l = l.to_lowercase(); l.starts_with("host:") && (l.contains(&format!("localhost:{port}")) || l.contains(&format!("127.0.0.1:{port}"))) });
                let target = line.split_whitespace().nth(1).unwrap_or("");
                let q = target.split_once('?').map(|x| x.1).unwrap_or("");
                let respond = |st: &mut std::net::TcpStream, code: &str, title: &str, body: &str| {
                    let esc = |t: &str| t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
                    let html = format!("<!doctype html><meta charset=utf-8><title>Arch Client</title><body style='margin:0;height:100vh;display:grid;place-items:center;background:#14171d;color:#e6e8ed;font:16px system-ui,sans-serif'><div style='text-align:center'><h2 style='font-weight:600;margin:0 0 8px'>{}</h2><p style='color:#8c94a3;margin:0'>{}</p></div></body>", esc(title), esc(body));
                    let _ = write!(st, "HTTP/1.1 {code}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\n\r\n{html}", html.len());
                };
                if !host_ok || (query_param(q, "code").is_none() && query_param(q, "error").is_none()) { respond(&mut st, "404 Not Found", "404", ""); continue; }
                if query_param(q, "state").as_deref() != Some(s.state.as_str()) { respond(&mut st, "400 Bad Request", page.1, "state"); return Err("StateMismatch".into()); }
                if let Some(code) = query_param(q, "code") { respond(&mut st, "200 OK", page.0, page.2); return Ok(code); }
                let e = query_param(q, "error_description").or_else(|| query_param(q, "error")).unwrap_or_default();
                respond(&mut st, "200 OK", page.1, page.2);
                return Err(format!("Microsoft: {e}"));
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(std::time::Duration::from_millis(120)),
            Err(e) => return Err(e.to_string()),
        }
    }
    Err("LoginTimeout".into())
}

fn token_error(e: String) -> String {
    let l = e.to_lowercase();
    if l.contains("invalid_grant") || l.contains("interaction_required") { "InvalidRefreshToken".into() }
    else if l.contains("unauthorized_client") || l.contains("invalid_client") || l.contains("aadsts700016") { format!("AzureAppNotPermitted: {e}") }
    else { e }
}

pub fn complete_login(client_id: &str, code: &str, s: &LoginSession) -> Res<McSession> {
    let t = net::post_form(&format!("{}/token", crate::endpoints::ms_authority_url()), &[
        ("client_id", client_id.trim()), ("code", code), ("grant_type", "authorization_code"), ("redirect_uri", &s.redirect),
        ("code_verifier", &s.verifier), ("scope", SCOPE)]).map_err(token_error)?;
    minecraft_from_ms(&t)
}

pub fn refresh(client_id: &str, refresh_token: &str) -> Res<McSession> {
    let t = net::post_form(&format!("{}/token", crate::endpoints::ms_authority_url()), &[
        ("client_id", client_id.trim()), ("refresh_token", refresh_token), ("grant_type", "refresh_token"), ("scope", SCOPE)]).map_err(token_error)?;
    minecraft_from_ms(&t)
}

fn minecraft_from_ms(t: &Value) -> Res<McSession> {
    let ms_access = t.get("access_token").and_then(|v| v.as_str()).ok_or("Microsoft returned no access_token")?;
    let ms_refresh = t.get("refresh_token").and_then(|v| v.as_str()).unwrap_or("").to_string();
    // Xbox Live
    let xbl = net::post_json(&format!("{}/user/authenticate", crate::endpoints::xbl_url()),
        &json!({"Properties": {"AuthMethod": "RPS", "SiteName": "user.auth.xboxlive.com", "RpsTicket": format!("d={ms_access}")}, "RelyingParty": "http://auth.xboxlive.com", "TokenType": "JWT"}), None)?;
    let xbl_token = xbl.get("Token").and_then(|v| v.as_str()).ok_or("XBL response has no Token")?;
    let uhs = xbl.get("DisplayClaims").and_then(|d| d.get("xui")).and_then(|x| x.get(0)).and_then(|x| x.get("uhs")).and_then(|v| v.as_str()).ok_or("XBL response has no uhs")?;
    // XSTS
    let xsts = net::post_json(&format!("{}/xsts/authorize", crate::endpoints::xsts_url()),
        &json!({"Properties": {"SandboxId": "RETAIL", "UserTokens": [xbl_token]}, "RelyingParty": "rp://api.minecraftservices.com/", "TokenType": "JWT"}), None)
        .map_err(|e| if e.contains("2148916233") { "NoXboxAccount".to_string() } else if e.contains("2148916238") { "ChildAccount".to_string() } else { e })?;
    let xsts_token = xsts.get("Token").and_then(|v| v.as_str()).ok_or("XSTS response has no Token")?;
    // Minecraft services
    let base = crate::endpoints::minecraft_services_url();
    let mc = net::post_json(&format!("{base}/authentication/login_with_xbox"), &json!({"identityToken": format!("XBL3.0 x={uhs};{xsts_token}")}), None)
        .map_err(|e| if e.contains("403") { format!("AzureAppNotPermitted: {e}") } else { e })?;
    let mc_token = mc.get("access_token").and_then(|v| v.as_str()).ok_or("Minecraft services returned no access_token")?.to_string();
    let prof = net::get_json_bearer(&format!("{base}/minecraft/profile"), &mc_token).map_err(|e| if e.contains("404") { "AccountNotOwnMinecraft".to_string() } else { e })?;
    let name = prof.get("name").and_then(|v| v.as_str()).ok_or("Could not read the player name")?.to_string();
    let id = prof.get("id").and_then(|v| v.as_str()).ok_or("Could not read the UUID")?.to_string();
    Ok(McSession { name, uuid: id, access_token: mc_token, refresh_token: ms_refresh })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn offline_uuid_matches_java() {
        // Java: UUID.nameUUIDFromBytes("OfflinePlayer:Notch".getBytes()) = b50ad385-829d-3141-a216-7e7d7539ba7f
        assert_eq!(offline_uuid("Notch"), "b50ad385-829d-3141-a216-7e7d7539ba7f");
    }
    #[test]
    fn username_rules() {
        assert_eq!(valid_username("ab"), "abPlayer");
        assert_eq!(valid_username("a b!c@d"), "abcd");
        assert!(is_valid_username("eat_thelol") && !is_valid_username("a b"));
    }
    #[test]
    fn pkce_rfc7636_vector() {
        assert_eq!(pkce_challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
    }
    #[test]
    fn callback_server_roundtrip() {
        let s = start_login("client-xyz").unwrap();
        assert!(s.url.contains("code_challenge_method=S256") && s.url.contains("client_id=client-xyz"));
        let port: u16 = s.redirect.rsplit(':').next().unwrap().parse().unwrap();
        let state = s.state.clone();
        let h = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(200));
            // 1) a stray request (favicon) must be ignored
            let mut a = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
            write!(a, "GET /favicon.ico HTTP/1.1\r\nHost: localhost:{port}\r\n\r\n").unwrap();
            let mut r = String::new(); let _ = a.read_to_string(&mut r); assert!(r.contains("404"));
            // 2) the real callback
            let mut b = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
            write!(b, "GET /?code=ABC%2B123&state={state} HTTP/1.1\r\nHost: localhost:{port}\r\n\r\n").unwrap();
            let mut r = String::new(); let _ = b.read_to_string(&mut r); assert!(r.contains("200 OK"));
        });
        let code = wait_for_code(&s, &AtomicBool::new(false), 10, ("OK", "Error", "Close tab")).unwrap();
        assert_eq!(code, "ABC+123");
        h.join().unwrap();
    }
    #[test]
    fn callback_rejects_wrong_state() {
        let s = start_login("c").unwrap();
        let port: u16 = s.redirect.rsplit(':').next().unwrap().parse().unwrap();
        let h = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(150));
            let mut b = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
            write!(b, "GET /?code=X&state=evil HTTP/1.1\r\nHost: localhost:{port}\r\n\r\n").unwrap();
            let mut r = String::new(); let _ = b.read_to_string(&mut r);
        });
        assert_eq!(wait_for_code(&s, &AtomicBool::new(false), 10, ("a", "b", "c")).unwrap_err(), "StateMismatch");
        h.join().unwrap();
    }
}
