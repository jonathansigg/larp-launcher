//! Google Drive backup ("Sicherung" page): sign in with a Google
//! account, then upload, list, download and prune the launcher's backups (the zips of
//! `backup`) in the user's own Drive, without the Google Drive app on the PC and without any
//! server of ours.
//!
//! - Sign-in: OAuth 2.0 for installed apps, authorization code with PKCE (S256) and a loopback
//!   redirect `http://127.0.0.1:<free port>/`. The system browser opens Google's page; a
//!   one-shot listener on that port takes exactly one GET with the matching `state` (5 minutes
//!   at most) and answers a small page. Scopes: `drive.file` (the app sees only the files it
//!   created) and `openid email` (to show which account is connected).
//! - The client id and secret are compiled in from `LARP_GOOGLE_CLIENT_ID` /
//!   `LARP_GOOGLE_CLIENT_SECRET` (a desktop client's secret is not confidential); a build
//!   without them shows the feature as unavailable.
//! - Only the refresh token is stored, in the Windows Credential Manager (target
//!   `larp-launcher/google-drive`), never in launcher.json and never logged; access tokens stay
//!   in memory. launcher.json keeps the account's email (for display), the folder id and the
//!   "after every run" choice (`DriveState`).
//! - Drive: a folder "larp Launcher Backups" made by the app (marked with an app property),
//!   backups named as the automatic ones (`backup::auto_name`) with app properties for the
//!   parts, automatic or manual and an optional label (`BackupProps`); the newest `keep` (5, 10,
//!   20, 50 or all) kept, older ones of ours without a label (our name pattern and app
//!   property, in that folder) go to the Drive trash, as does one the user deletes. Hosts: accounts.google.com (browser only), oauth2.googleapis.com and
//!   www.googleapis.com.
//!
//! Everything that talks HTTP goes through `Http`, so the tests run without a network.

use crate::i18n::{tr, trf};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
pub const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
pub const REVOKE_URL: &str = "https://oauth2.googleapis.com/revoke";
pub const DRIVE_API: &str = "https://www.googleapis.com/drive/v3";
pub const UPLOAD_API: &str = "https://www.googleapis.com/upload/drive/v3";
pub const USERINFO_URL: &str = "https://www.googleapis.com/oauth2/v3/userinfo";
/// The hosts the launcher sends requests to (the browser alone opens accounts.google.com).
const API_HOSTS: [&str; 2] = ["https://oauth2.googleapis.com/", "https://www.googleapis.com/"];
pub const SCOPES: &str = "openid email https://www.googleapis.com/auth/drive.file";
/// The Credential Manager entry holding the refresh token.
pub const CRED_TARGET: &str = "larp-launcher/google-drive";
pub const FOLDER_NAME: &str = "larp Launcher Backups";
pub const FOLDER_MIME: &str = "application/vnd.google-apps.folder";
/// The app property on our folder (`backups`) and on our backups (`backup`).
pub const APP_KEY: &str = "larpLauncher";
const APP_FOLDER: &str = "backups";
const APP_FILE: &str = "backup";
/// How long the sign-in waits for the browser.
pub const LOGIN_TIMEOUT: Duration = Duration::from_secs(5 * 60);
/// Up to this size a backup goes up in one multipart request, above it resumable.
const MULTIPART_MAX: u64 = 5 * 1024 * 1024;
/// The largest response body read into memory (lists, tokens, errors).
const MAX_BODY: u64 = 8 * 1024 * 1024;
/// The largest backup downloaded (`backup`'s own limit for a whole backup).
const MAX_DOWNLOAD: u64 = 2 * 1024 * 1024 * 1024;

// ---------------------------------------------------------------- client and state

/// The OAuth client compiled into this build.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Client {
    pub id: &'static str,
    pub secret: &'static str,
}

/// The client of `id` and `secret` when both are set and not blank.
fn client_from(id: Option<&'static str>, secret: Option<&'static str>) -> Option<Client> {
    let id = id.map(str::trim).filter(|s| !s.is_empty())?;
    let secret = secret.map(str::trim).filter(|s| !s.is_empty())?;
    Some(Client { id, secret })
}

/// The client from `LARP_GOOGLE_CLIENT_ID` / `LARP_GOOGLE_CLIENT_SECRET` at compile time; None
/// in a build without them (the feature is then unavailable).
pub fn client() -> Option<Client> {
    client_from(option_env!("LARP_GOOGLE_CLIENT_ID"), option_env!("LARP_GOOGLE_CLIENT_SECRET"))
}

/// What launcher.json keeps of the Drive backup (never a token).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(default)]
pub struct DriveState {
    /// The connected account, for display.
    pub email: Option<String>,
    /// Our backup folder in that Drive.
    pub folder_id: Option<String>,
    /// Back up to Drive after every run too.
    pub auto: bool,
    /// The parts that backup takes (the card's ticks).
    pub parts: crate::backup::Parts,
    /// How many backups without a label stay in Drive ("Behalten"); 0: all.
    pub keep: u32,
    /// The largest cache backup offered for Drive, in MiB (`cache_limit_or_default`).
    pub cache_limit_mb: u64,
}

impl Default for DriveState {
    fn default() -> Self {
        DriveState {
            email: None,
            folder_id: None,
            auto: false,
            parts: crate::backup::Parts { settings: true, saves: true },
            keep: DEFAULT_KEEP,
            cache_limit_mb: DEFAULT_CACHE_LIMIT_MB,
        }
    }
}

/// "Behalten": the choices (0 is "alle") and the default.
pub const KEEP_CHOICES: [u32; 5] = [5, 10, 20, 50, 0];
pub const DEFAULT_KEEP: u32 = 10;

/// `keep` when it is one of the choices, else the default.
pub fn keep_or_default(keep: u32) -> u32 {
    if KEEP_CHOICES.contains(&keep) {
        keep
    } else {
        DEFAULT_KEEP
    }
}

// ---------------------------------------------------------------- encoding

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// Base64url without padding (RFC 4648 §5).
pub fn base64url(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..=chunk.len() {
            out.push(B64[((n >> (18 - 6 * i)) & 63) as usize] as char);
        }
    }
    out
}

/// Decodes base64url (padding and the standard alphabet's `+/` accepted).
fn base64url_decode(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in s.trim_end_matches('=').bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'-' | b'+' => 62,
            b'_' | b'/' => 63,
            _ => return None,
        };
        acc = (acc << 6) | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

/// Percent-encodes everything but RFC 3986's unreserved characters.
pub fn pct(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Decodes `%XX` and `+` (a query value); None when it is no valid UTF-8 or a bad escape.
fn pct_decode(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' => {
                let hex = std::str::from_utf8(b.get(i + 1..i + 3)?).ok()?;
                out.push(u8::from_str_radix(hex, 16).ok()?);
                i += 3;
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8(out).ok()
}

/// Compares in time independent of where they differ.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

// ---------------------------------------------------------------- PKCE and the auth URL

fn random(n: usize) -> Result<Vec<u8>, String> {
    let mut buf = vec![0u8; n];
    getrandom::fill(&mut buf).map_err(|e| e.to_string())?;
    Ok(buf)
}

/// A PKCE code verifier: 32 random bytes, base64url (43 characters, RFC 7636 §4.1).
pub fn new_verifier() -> Result<String, String> {
    random(32).map(|b| base64url(&b))
}

/// A random `state` for the auth request.
pub fn new_state() -> Result<String, String> {
    random(16).map(|b| base64url(&b))
}

/// The S256 code challenge of `verifier`: base64url(sha256(verifier)).
pub fn pkce_challenge(verifier: &str) -> String {
    base64url(&Sha256::digest(verifier.as_bytes()))
}

/// The loopback redirect for `port`.
pub fn redirect_uri(port: u16) -> String {
    format!("http://127.0.0.1:{port}/")
}

/// Google's authorization URL: code flow, PKCE S256, offline access (a refresh token) and the
/// consent screen every time (so a refresh token comes back also on a second sign-in).
pub fn auth_url(client_id: &str, redirect: &str, challenge: &str, state: &str) -> String {
    let params = [
        ("client_id", client_id),
        ("redirect_uri", redirect),
        ("response_type", "code"),
        ("scope", SCOPES),
        ("code_challenge", challenge),
        ("code_challenge_method", "S256"),
        ("state", state),
        ("access_type", "offline"),
        ("prompt", "consent"),
    ];
    let q: Vec<String> = params.iter().map(|(k, v)| format!("{k}={}", pct(v))).collect();
    format!("{AUTH_URL}?{}", q.join("&"))
}

// ---------------------------------------------------------------- the loopback request

/// What a request to the loopback listener was.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Callback {
    /// Google's redirect with our state and a code.
    Code(String),
    /// Google's redirect with our state and an error (`access_denied`: the user said no).
    Denied(String),
    /// A redirect whose state is not ours: ignored.
    WrongState,
    /// Anything else (a favicon request, garbage): ignored.
    Ignored,
}

/// The value of `name` in the query `q` (decoded).
fn query_param(q: &str, name: &str) -> Option<String> {
    q.split('&').find_map(|kv| {
        let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
        (k == name).then(|| pct_decode(v)).flatten()
    })
}

/// Reads the request line of `request` (`GET /?state=…&code=… HTTP/1.1`) against `state`.
pub fn parse_callback(request: &str, state: &str) -> Callback {
    let Some(line) = request.lines().next() else { return Callback::Ignored };
    let mut parts = line.split(' ');
    let (Some("GET"), Some(target), Some(version)) = (parts.next(), parts.next(), parts.next()) else {
        return Callback::Ignored;
    };
    if !version.starts_with("HTTP/") || parts.next().is_some() {
        return Callback::Ignored;
    }
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    if path != "/" || query.is_empty() {
        return Callback::Ignored;
    }
    match query_param(query, "state") {
        Some(s) if same(&s, state) => {}
        Some(_) => return Callback::WrongState,
        None => return Callback::Ignored,
    }
    if let Some(e) = query_param(query, "error") {
        return Callback::Denied(e);
    }
    match query_param(query, "code").filter(|c| !c.is_empty()) {
        Some(c) => Callback::Code(c),
        None => Callback::Ignored,
    }
}

/// Why the sign-in in the browser did not give a code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoginError {
    Denied(String),
    Timeout,
    Cancelled,
    Io(String),
}

/// The small page the browser shows after the redirect.
pub fn page(lang: &str, ok: bool) -> String {
    let text = tr(lang, if ok { "msg.gdrive_page_ok" } else { "msg.gdrive_page_fail" });
    let body = format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>larp Launcher</title></head>\
         <body style=\"font-family:sans-serif;background:#16181d;color:#e8e8e8;display:flex;\
         align-items:center;justify-content:center;height:90vh\"><p style=\"font-size:18px\">{}</p></body></html>",
        text.replace('&', "&amp;").replace('<', "&lt;")
    );
    format!(
        "HTTP/1.1 {}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\n\r\n{body}",
        if ok { "200 OK" } else { "400 Bad Request" },
        body.len()
    )
}

fn respond(mut s: &TcpStream, text: &str) {
    let _ = s.write_all(text.as_bytes());
    let _ = s.flush();
}

/// Reads one request head (up to the blank line, 16 KiB at most, 5 seconds).
fn read_head(mut s: &TcpStream) -> String {
    let _ = s.set_nonblocking(false);
    let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
    let mut buf = Vec::new();
    let mut chunk = [0u8; 2048];
    while buf.len() < 16 * 1024 {
        match s.read(&mut chunk) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                buf.extend_from_slice(&chunk[..n]);
                if buf.windows(4).any(|w| w == b"\r\n\r\n") {
                    break;
                }
            }
        }
    }
    String::from_utf8_lossy(&buf).into_owned()
}

/// Waits on `listener` for Google's redirect with `state` until `deadline` or `cancel`: other
/// requests get a 404 and are ignored; the redirect gets the page and ends the wait.
pub fn wait_for_code(
    lang: &str,
    listener: &TcpListener,
    state: &str,
    deadline: Instant,
    cancel: &AtomicBool,
) -> Result<String, LoginError> {
    listener.set_nonblocking(true).map_err(|e| LoginError::Io(e.to_string()))?;
    loop {
        if cancel.load(Ordering::SeqCst) {
            return Err(LoginError::Cancelled);
        }
        if Instant::now() >= deadline {
            return Err(LoginError::Timeout);
        }
        match listener.accept() {
            Ok((stream, _)) => {
                let head = read_head(&stream);
                match parse_callback(&head, state) {
                    Callback::Code(c) => {
                        respond(&stream, &page(lang, true));
                        return Ok(c);
                    }
                    Callback::Denied(e) => {
                        respond(&stream, &page(lang, false));
                        return Err(LoginError::Denied(e));
                    }
                    Callback::WrongState | Callback::Ignored => {
                        respond(&stream, "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                    }
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(150)),
            Err(e) => return Err(LoginError::Io(e.to_string())),
        }
    }
}

// ---------------------------------------------------------------- tokens

#[derive(Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Tokens {
    pub access_token: String,
    #[serde(default = "default_expiry")]
    pub expires_in: u64,
    #[serde(default)]
    pub refresh_token: Option<String>,
    #[serde(default)]
    pub id_token: Option<String>,
    #[serde(default)]
    pub scope: Option<String>,
}

fn default_expiry() -> u64 {
    3600
}

/// Why the token endpoint said no.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenError {
    /// `invalid_grant`: the refresh token was revoked or expired; sign in again.
    InvalidGrant,
    Other(String),
}

/// The token endpoint's answer: tokens, or its `error` (+ `error_description`).
pub fn parse_tokens(body: &str) -> Result<Tokens, TokenError> {
    let v: serde_json::Value = serde_json::from_str(body).map_err(|_| TokenError::Other(snippet(body)))?;
    if let Some(e) = v.get("error").and_then(|e| e.as_str()) {
        if e == "invalid_grant" {
            return Err(TokenError::InvalidGrant);
        }
        let d = v.get("error_description").and_then(|d| d.as_str()).unwrap_or("");
        return Err(TokenError::Other(if d.is_empty() { e.to_string() } else { format!("{e}: {d}") }));
    }
    let t: Tokens = serde_json::from_value(v).map_err(|e| TokenError::Other(e.to_string()))?;
    if t.access_token.is_empty() {
        return Err(TokenError::Other("no access_token".into()));
    }
    Ok(t)
}

/// Whether the granted `scope` holds `drive.file` (Google lets the user untick it); a token
/// response without `scope` counts as granted.
pub fn has_drive_scope(scope: Option<&str>) -> bool {
    scope.is_none_or(|s| s.split(' ').any(|x| x == "https://www.googleapis.com/auth/drive.file"))
}

/// The `email` claim of an ID token (from Google's token endpoint over TLS, so its payload is
/// read without checking the signature, as Google's docs allow).
pub fn email_from_id_token(jwt: &str) -> Option<String> {
    let payload = jwt.split('.').nth(1)?;
    let v: serde_json::Value = serde_json::from_slice(&base64url_decode(payload)?).ok()?;
    v.get("email").and_then(|e| e.as_str()).filter(|e| e.contains('@')).map(String::from)
}

/// The start of a body, for an error message (never a request, so never a token).
fn snippet(body: &str) -> String {
    let s: String = body.chars().take(200).collect();
    s.trim().to_string()
}

// ---------------------------------------------------------------- HTTP

pub enum Body {
    Empty,
    Form(Vec<(&'static str, String)>),
    Json(String),
    Bytes { content_type: String, data: Vec<u8> },
    File { content_type: String, path: std::path::PathBuf },
}

pub struct Req {
    pub method: &'static str,
    pub url: String,
    pub bearer: Option<String>,
    pub headers: Vec<(&'static str, String)>,
    pub body: Body,
}

impl Req {
    fn new(method: &'static str, url: impl Into<String>) -> Self {
        Req { method, url: url.into(), bearer: None, headers: Vec::new(), body: Body::Empty }
    }

    fn auth(mut self, token: &str) -> Self {
        self.bearer = Some(token.to_string());
        self
    }

    fn header(mut self, k: &'static str, v: impl Into<String>) -> Self {
        self.headers.push((k, v.into()));
        self
    }

    fn body(mut self, b: Body) -> Self {
        self.body = b;
        self
    }
}

#[derive(Debug, Clone, Default)]
pub struct Resp {
    pub status: u16,
    pub body: Vec<u8>,
    pub location: Option<String>,
    /// The `Range` header (a resumable upload's `bytes=0-N` with status 308).
    pub range: Option<String>,
}

impl Resp {
    fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }

    fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

/// The HTTP the Drive backup uses; `Ureq` for real, a fake in the tests.
pub trait Http {
    fn send(&self, req: Req) -> Result<Resp, String>;

    /// `req`'s body into the file `dest`; returns the status (the body is written only on 2xx).
    fn download(&self, req: Req, dest: &Path) -> Result<u16, String> {
        let r = self.send(req)?;
        if r.ok() {
            std::fs::write(dest, &r.body).map_err(|e| e.to_string())?;
        }
        Ok(r.status)
    }

    /// `download` of at most `max` bytes (a cache backup may be larger than a settings backup).
    fn download_max(&self, req: Req, dest: &Path, _max: u64) -> Result<u16, String> {
        self.download(req, dest)
    }
}

/// Whether `url` is one of Google's API hosts.
pub fn api_url_ok(url: &str) -> bool {
    API_HOSTS.iter().any(|h| url.starts_with(h))
}

pub struct Ureq;

impl Ureq {
    fn agent() -> ureq::Agent {
        ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(20))
            .timeout_read(Duration::from_secs(120))
            .timeout_write(Duration::from_secs(120))
            .user_agent(concat!("larp-launcher/", env!("CARGO_PKG_VERSION")))
            .build()
    }

    fn call(req: Req) -> Result<ureq::Response, String> {
        if !api_url_ok(&req.url) {
            return Err(format!("refused host: {}", req.url.split('?').next().unwrap_or("")));
        }
        let mut r = Self::agent().request(req.method, &req.url);
        if let Some(t) = &req.bearer {
            r = r.set("Authorization", &format!("Bearer {t}"));
        }
        for (k, v) in &req.headers {
            r = r.set(k, v);
        }
        let res = match req.body {
            Body::Empty => r.call(),
            Body::Form(f) => {
                let pairs: Vec<(&str, &str)> = f.iter().map(|(k, v)| (*k, v.as_str())).collect();
                r.send_form(&pairs)
            }
            Body::Json(s) => r.set("Content-Type", "application/json; charset=UTF-8").send_string(&s),
            Body::Bytes { content_type, data } => r.set("Content-Type", &content_type).send_bytes(&data),
            Body::File { content_type, path } => {
                let f = std::fs::File::open(&path).map_err(|e| e.to_string())?;
                let len = f.metadata().map_err(|e| e.to_string())?.len();
                r.set("Content-Type", &content_type).set("Content-Length", &len.to_string()).send(f)
            }
        };
        match res {
            Ok(resp) | Err(ureq::Error::Status(_, resp)) => Ok(resp),
            // the transport error's text names the host, never a header or body
            Err(e) => Err(e.to_string()),
        }
    }
}

impl Http for Ureq {
    fn send(&self, req: Req) -> Result<Resp, String> {
        let resp = Self::call(req)?;
        let status = resp.status();
        let location = resp.header("Location").map(String::from);
        let range = resp.header("Range").map(String::from);
        let mut body = Vec::new();
        resp.into_reader().take(MAX_BODY).read_to_end(&mut body).map_err(|e| e.to_string())?;
        Ok(Resp { status, body, location, range })
    }

    fn download(&self, req: Req, dest: &Path) -> Result<u16, String> {
        self.download_max(req, dest, MAX_DOWNLOAD)
    }

    fn download_max(&self, req: Req, dest: &Path, max: u64) -> Result<u16, String> {
        let resp = Self::call(req)?;
        let status = resp.status();
        if !(200..300).contains(&status) {
            return Ok(status);
        }
        let mut f = std::fs::File::create(dest).map_err(|e| e.to_string())?;
        let n = std::io::copy(&mut resp.into_reader().take(max + 1), &mut f).map_err(|e| e.to_string())?;
        if n > max {
            drop(f);
            let _ = std::fs::remove_file(dest);
            return Err("download too large".into());
        }
        f.sync_all().map_err(|e| e.to_string())?;
        Ok(status)
    }
}

/// Google's error text of a failed response: `HTTP <status>: <message>`.
fn http_error(r: &Resp) -> String {
    let msg = serde_json::from_slice::<serde_json::Value>(&r.body)
        .ok()
        .and_then(|v| {
            let e = v.get("error")?;
            e.get("message").and_then(|m| m.as_str()).or_else(|| e.as_str()).map(String::from)
        })
        .unwrap_or_else(|| snippet(&r.text()));
    if msg.is_empty() {
        format!("HTTP {}", r.status)
    } else {
        format!("HTTP {}: {msg}", r.status)
    }
}

fn gerr(lang: &str, e: &str) -> String {
    trf(lang, "err.gdrive_http", &[("e", e)])
}

/// `r` when 2xx, else the error text.
fn checked(lang: &str, r: Result<Resp, String>) -> Result<Resp, String> {
    let r = r.map_err(|e| gerr(lang, &e))?;
    if r.ok() {
        Ok(r)
    } else {
        Err(gerr(lang, &http_error(&r)))
    }
}

// ---------------------------------------------------------------- the token store

/// Where the refresh token lives: the Credential Manager for real, memory in the tests.
pub trait Secrets {
    fn read(&self) -> Option<String>;
    fn write(&self, token: &str) -> Result<(), String>;
    fn delete(&self);
}

/// The desktop's keyring on Linux (KWallet, GNOME Keyring), else the Windows Credential Manager, entry `CRED_TARGET` (a generic credential of this user).
pub struct CredStore;

#[cfg(windows)]
impl Secrets for CredStore {
    fn read(&self) -> Option<String> {
        use windows::core::HSTRING;
        use windows::Win32::Security::Credentials::{CredFree, CredReadW, CREDENTIALW, CRED_TYPE_GENERIC};
        let mut p: *mut CREDENTIALW = std::ptr::null_mut();
        // SAFETY: valid NUL-terminated target; on success `p` points to a CREDENTIALW that
        // CredFree releases after its blob is copied.
        unsafe {
            CredReadW(&HSTRING::from(CRED_TARGET), CRED_TYPE_GENERIC, None, &mut p).ok()?;
            let c = &*p;
            let blob = if c.CredentialBlob.is_null() {
                Vec::new()
            } else {
                std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize).to_vec()
            };
            CredFree(p as *const _);
            String::from_utf8(blob).ok().filter(|s| !s.is_empty())
        }
    }

    fn write(&self, token: &str) -> Result<(), String> {
        use windows::core::PWSTR;
        use windows::Win32::Security::Credentials::{CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC};
        let mut target: Vec<u16> = CRED_TARGET.encode_utf16().chain([0]).collect();
        let mut user: Vec<u16> = "larp Launcher".encode_utf16().chain([0]).collect();
        let mut blob = token.as_bytes().to_vec();
        let cred = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            TargetName: PWSTR(target.as_mut_ptr()),
            UserName: PWSTR(user.as_mut_ptr()),
            CredentialBlobSize: blob.len() as u32,
            CredentialBlob: blob.as_mut_ptr(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            ..Default::default()
        };
        // SAFETY: every pointer in `cred` points into buffers that outlive the call.
        let r = unsafe { CredWriteW(&cred, 0) };
        blob.iter_mut().for_each(|b| *b = 0);
        r.map_err(|e| e.message())
    }

    fn delete(&self) {
        use windows::core::HSTRING;
        use windows::Win32::Security::Credentials::{CredDeleteW, CRED_TYPE_GENERIC};
        // SAFETY: valid NUL-terminated target.
        let _ = unsafe { CredDeleteW(&HSTRING::from(CRED_TARGET), CRED_TYPE_GENERIC, None) };
    }
}

#[cfg(not(windows))]
impl Secrets for CredStore {
    fn read(&self) -> Option<String> {
        crate::linux::secret_read("secret-tool", CRED_TARGET)
    }
    fn write(&self, token: &str) -> Result<(), String> {
        crate::linux::secret_write("secret-tool", CRED_TARGET, token)
    }
    fn delete(&self) {
        crate::linux::secret_delete("secret-tool", CRED_TARGET);
    }
}

// ---------------------------------------------------------------- OAuth calls

/// Exchanges the authorization `code` (with its PKCE `verifier`) for tokens.
pub fn exchange_code(lang: &str, http: &dyn Http, c: Client, code: &str, verifier: &str, redirect: &str) -> Result<Tokens, String> {
    let req = Req::new("POST", TOKEN_URL).body(Body::Form(vec![
        ("code", code.to_string()),
        ("client_id", c.id.to_string()),
        ("client_secret", c.secret.to_string()),
        ("redirect_uri", redirect.to_string()),
        ("grant_type", "authorization_code".to_string()),
        ("code_verifier", verifier.to_string()),
    ]));
    let r = http.send(req).map_err(|e| gerr(lang, &e))?;
    parse_tokens(&r.text()).map_err(|e| match e {
        TokenError::InvalidGrant => gerr(lang, "invalid_grant"),
        TokenError::Other(m) => gerr(lang, &m),
    })
}

/// A new access token from the refresh token.
pub fn refresh(lang: &str, http: &dyn Http, c: Client, refresh_token: &str) -> Result<Tokens, TokenError> {
    let req = Req::new("POST", TOKEN_URL).body(Body::Form(vec![
        ("client_id", c.id.to_string()),
        ("client_secret", c.secret.to_string()),
        ("refresh_token", refresh_token.to_string()),
        ("grant_type", "refresh_token".to_string()),
    ]));
    let r = http.send(req).map_err(|e| TokenError::Other(gerr(lang, &e)))?;
    parse_tokens(&r.text()).map_err(|e| match e {
        TokenError::Other(m) => TokenError::Other(gerr(lang, &m)),
        g => g,
    })
}

/// Revokes `token` at Google (best effort: a token already invalid is fine).
pub fn revoke(http: &dyn Http, token: &str) -> Result<(), String> {
    let r = http.send(Req::new("POST", REVOKE_URL).body(Body::Form(vec![("token", token.to_string())])))?;
    if r.ok() || r.status == 400 {
        Ok(())
    } else {
        Err(http_error(&r))
    }
}

/// The account's email: from the ID token, else Google's userinfo.
pub fn account_email(http: &dyn Http, t: &Tokens) -> Option<String> {
    if let Some(e) = t.id_token.as_deref().and_then(email_from_id_token) {
        return Some(e);
    }
    let r = http.send(Req::new("GET", USERINFO_URL).auth(&t.access_token)).ok().filter(Resp::ok)?;
    let v: serde_json::Value = serde_json::from_slice(&r.body).ok()?;
    v.get("email").and_then(|e| e.as_str()).map(String::from)
}

/// The access tokens of this process: (token, valid until).
static ACCESS: Mutex<Option<(String, Instant)>> = Mutex::new(None);

fn access_slot() -> std::sync::MutexGuard<'static, Option<(String, Instant)>> {
    ACCESS.lock().unwrap_or_else(|e| e.into_inner())
}

/// Forgets the access token in memory.
pub fn forget_access() {
    *access_slot() = None;
}

/// Keeps `t`'s access token in memory (a minute short of its expiry).
pub fn remember_access(t: &Tokens) {
    let ttl = Duration::from_secs(t.expires_in.saturating_sub(60).max(30));
    *access_slot() = Some((t.access_token.clone(), Instant::now() + ttl));
}

/// A valid access token: the one in memory, else a new one from the stored refresh token. A
/// refresh token Google no longer takes (`invalid_grant`) is deleted: Err
/// `err.gdrive_expired`, and `expired` is set so the caller forgets the account.
pub fn access_token(lang: &str, http: &dyn Http, c: Client, secrets: &dyn Secrets, expired: &mut bool) -> Result<String, String> {
    if let Some((t, until)) = access_slot().as_ref() {
        if Instant::now() < *until {
            return Ok(t.clone());
        }
    }
    let rt = secrets.read().ok_or_else(|| tr(lang, "err.gdrive_not_connected").to_string())?;
    match refresh(lang, http, c, &rt) {
        Ok(t) => {
            remember_access(&t);
            // Google may rotate the refresh token
            if let Some(new) = t.refresh_token.as_deref().filter(|n| *n != rt) {
                let _ = secrets.write(new);
            }
            Ok(t.access_token)
        }
        Err(TokenError::InvalidGrant) => {
            secrets.delete();
            forget_access();
            *expired = true;
            Err(tr(lang, "err.gdrive_expired").to_string())
        }
        Err(TokenError::Other(m)) => Err(m),
    }
}

// ---------------------------------------------------------------- Drive

/// A file in Drive as `files.list` returns it.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DriveFile {
    pub id: String,
    pub name: String,
    /// Bytes (the API sends a string).
    #[serde(default, deserialize_with = "size_of")]
    pub size: u64,
    #[serde(default)]
    pub created_time: String,
    #[serde(default, skip_serializing)]
    pub app_properties: BTreeMap<String, String>,
    #[serde(default, skip_serializing)]
    pub trashed: bool,
    #[serde(default, skip_serializing)]
    pub parents: Vec<String>,
}

fn size_of<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u64, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(match v {
        serde_json::Value::String(s) => s.parse().unwrap_or(0),
        serde_json::Value::Number(n) => n.as_u64().unwrap_or(0),
        _ => 0,
    })
}

/// `files.list`'s answer: the files and the next page's token.
pub fn parse_list(body: &str) -> Result<(Vec<DriveFile>, Option<String>), String> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct List {
        #[serde(default)]
        files: Vec<DriveFile>,
        #[serde(default)]
        next_page_token: Option<String>,
    }
    let l: List = serde_json::from_str(body).map_err(|e| e.to_string())?;
    Ok((l.files, l.next_page_token.filter(|t| !t.is_empty())))
}

/// A Drive query string literal: `'…'` with `\` and `'` escaped.
fn q_lit(s: &str) -> String {
    format!("'{}'", s.replace('\\', "\\\\").replace('\'', "\\'"))
}

/// The query that finds our folder.
pub fn folder_query() -> String {
    format!(
        "name = {} and mimeType = {} and trashed = false and appProperties has {{ key={} and value={} }}",
        q_lit(FOLDER_NAME),
        q_lit(FOLDER_MIME),
        q_lit(APP_KEY),
        q_lit(APP_FOLDER)
    )
}

/// The query that lists the files in the folder `folder`.
pub fn files_query(folder: &str) -> String {
    format!("{} in parents and trashed = false", q_lit(folder))
}

/// The app properties a backup carries besides ours: which parts, automatic or manual, and the
/// user's label.
pub const PROP_PARTS: &str = "parts";
pub const PROP_KIND: &str = "kind";
pub const PROP_LABEL: &str = "label";
/// The longest label, in characters.
pub const LABEL_MAX: usize = 60;
/// Drive allows 124 bytes for an app property's key and value together.
const LABEL_MAX_BYTES: usize = 124 - PROP_LABEL.len();

/// What a backup is, stored as app properties at the upload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupProps {
    pub parts: crate::backup::Parts,
    /// After a run (true) or "Jetzt in Google Drive sichern".
    pub auto: bool,
    /// Already sanitized (`sanitize_label`).
    pub label: Option<String>,
}

/// `settings,saves`, `settings` or `saves`.
fn parts_value(p: crate::backup::Parts) -> String {
    let mut v = Vec::new();
    if p.settings {
        v.push("settings");
    }
    if p.saves {
        v.push("saves");
    }
    v.join(",")
}

/// The parts of `parts_value`; None when missing or not ours.
fn parts_of(v: &str) -> Option<crate::backup::Parts> {
    let mut p = crate::backup::Parts::default();
    for x in v.split(',') {
        match x {
            "settings" => p.settings = true,
            "saves" => p.saves = true,
            _ => return None,
        }
    }
    p.any().then_some(p)
}

/// The user's label made safe: control characters become spaces, quotes, backslashes and angle
/// brackets go, runs of whitespace become one space, at most `LABEL_MAX` characters (and what
/// fits in an app property); None when nothing is left.
pub fn sanitize_label(s: &str) -> Option<String> {
    let cleaned: String = s
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .filter(|c| {
            !matches!(
                c,
                '"' | '\''
                    | '`'
                    | '\\'
                    | '<'
                    | '>'
                    | '\u{201C}'
                    | '\u{201D}'
                    | '\u{201E}'
                    | '\u{2018}'
                    | '\u{2019}'
                    | '\u{00AB}'
                    | '\u{00BB}'
            )
        })
        .collect();
    let mut out = String::new();
    for (i, word) in cleaned.split_whitespace().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        out.push_str(word);
    }
    let mut cut = String::new();
    for c in out.chars().take(LABEL_MAX) {
        if cut.len() + c.len_utf8() > LABEL_MAX_BYTES {
            break;
        }
        cut.push(c);
    }
    let cut = cut.trim_end().to_string();
    (!cut.is_empty()).then_some(cut)
}

/// A backup's metadata: name, parent folder, type, our app property and `props`.
pub fn file_metadata(name: &str, folder: &str, props: &BackupProps) -> serde_json::Value {
    let mut app = serde_json::Map::new();
    app.insert(APP_KEY.into(), APP_FILE.into());
    app.insert(PROP_PARTS.into(), parts_value(props.parts).into());
    app.insert(PROP_KIND.into(), (if props.auto { "auto" } else { "manual" }).into());
    if let Some(l) = props.label.as_deref().and_then(sanitize_label) {
        app.insert(PROP_LABEL.into(), l.into());
    }
    serde_json::json!({
        "name": name,
        "parents": [folder],
        "mimeType": "application/zip",
        "appProperties": app,
    })
}

/// A backup as the card's list shows it.
#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DriveItem {
    pub id: String,
    pub name: String,
    pub size: u64,
    pub created_time: String,
    /// None for a backup made before the launcher stored them.
    pub parts: Option<crate::backup::Parts>,
    /// `auto` or `manual`; None as `parts`.
    pub kind: Option<&'static str>,
    pub label: Option<String>,
}

/// The label of a backup, if it has one.
fn label_of(f: &DriveFile) -> Option<String> {
    f.app_properties.get(PROP_LABEL).and_then(|l| sanitize_label(l))
}

/// `f` with its app properties read (missing or unknown ones: None).
pub fn item_of(f: &DriveFile) -> DriveItem {
    let kind = match f.app_properties.get(PROP_KIND).map(String::as_str) {
        Some("auto") => Some("auto"),
        Some("manual") => Some("manual"),
        _ => None,
    };
    DriveItem {
        id: f.id.clone(),
        name: f.name.clone(),
        size: f.size,
        created_time: f.created_time.clone(),
        parts: f.app_properties.get(PROP_PARTS).and_then(|v| parts_of(v)),
        kind,
        label: label_of(f),
    }
}

/// A `multipart/related` body: the JSON metadata, then the content.
pub fn multipart_body(boundary: &str, metadata: &str, content_type: &str, data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() + metadata.len() + 256);
    out.extend_from_slice(format!("--{boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{metadata}\r\n").as_bytes());
    out.extend_from_slice(format!("--{boundary}\r\nContent-Type: {content_type}\r\n\r\n").as_bytes());
    out.extend_from_slice(data);
    out.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    out
}

/// Whether `f` is a backup of ours: our name pattern and app property, not trashed.
fn is_ours(f: &DriveFile) -> bool {
    !f.trashed && crate::backup::is_auto_name(&f.name) && f.app_properties.get(APP_KEY).map(String::as_str) == Some(APP_FILE)
}

/// Our backups among `files`: our name pattern and app property, newest first.
pub fn our_backups(files: &[DriveFile]) -> Vec<DriveFile> {
    let mut out: Vec<DriveFile> = files.iter().filter(|f| is_ours(f)).cloned().collect();
    // the stamp in the name sorts by time; the id breaks a tie
    out.sort_by(|a, b| b.name.cmp(&a.name).then_with(|| b.id.cmp(&a.id)));
    out
}

/// The backups of ours without a label beyond the newest `keep` (0: none goes); a backup with
/// a label is never pruned and does not count.
pub fn to_prune(files: &[DriveFile], keep: u32) -> Vec<DriveFile> {
    if keep == 0 {
        return Vec::new();
    }
    our_backups(files).into_iter().filter(|f| label_of(f).is_none()).skip(keep as usize).collect()
}

/// Whether the file `meta` (as Drive tells it for `id`) may go to the trash at the user's
/// request: the id asked for, a backup of ours (name pattern, app property, not trashed) and
/// in our folder `folder`.
pub fn may_delete(meta: &DriveFile, id: &str, folder: &str) -> bool {
    id_ok(id) && meta.id == id && is_ours(meta) && meta.parents.iter().any(|p| p == folder)
}

/// A Drive id as the API makes them (letters, digits, `-`, `_`), so it is safe in a URL path.
pub fn id_ok(id: &str) -> bool {
    !id.is_empty() && id.len() <= 200 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn id_checked(lang: &str, id: &str) -> Result<(), String> {
    if id_ok(id) {
        Ok(())
    } else {
        Err(gerr(lang, &format!("invalid id {id:?}")))
    }
}

const LIST_FIELDS: &str = "nextPageToken,files(id,name,size,createdTime,appProperties,trashed)";

/// All files `q` finds (every page).
fn list_query(lang: &str, http: &dyn Http, token: &str, q: &str) -> Result<Vec<DriveFile>, String> {
    let mut out = Vec::new();
    let mut page: Option<String> = None;
    for _ in 0..50 {
        let mut url = format!("{DRIVE_API}/files?q={}&spaces=drive&pageSize=100&fields={}", pct(q), pct(LIST_FIELDS));
        if let Some(p) = &page {
            url.push_str(&format!("&pageToken={}", pct(p)));
        }
        let r = checked(lang, http.send(Req::new("GET", url).auth(token)))?;
        let (files, next) = parse_list(&r.text()).map_err(|e| gerr(lang, &e))?;
        out.extend(files);
        match next {
            Some(n) => page = Some(n),
            None => break,
        }
    }
    Ok(out)
}

/// Our folder's id: `known` when it still exists (not trashed), else the one found by name and
/// app property, else a new one.
pub fn ensure_folder(lang: &str, http: &dyn Http, token: &str, known: Option<&str>) -> Result<String, String> {
    if let Some(id) = known.filter(|i| id_ok(i)) {
        let url = format!("{DRIVE_API}/files/{id}?fields=id,trashed,appProperties");
        let r = http.send(Req::new("GET", url).auth(token)).map_err(|e| gerr(lang, &e))?;
        if r.ok() {
            let f: serde_json::Value = serde_json::from_slice(&r.body).unwrap_or_default();
            let trashed = f.get("trashed").and_then(|t| t.as_bool()).unwrap_or(false);
            if !trashed {
                return Ok(id.to_string());
            }
        } else if r.status != 404 {
            return Err(gerr(lang, &http_error(&r)));
        }
    }
    let found = list_query(lang, http, token, &folder_query())?;
    if let Some(f) = found.iter().filter(|f| !f.trashed && id_ok(&f.id)).min_by(|a, b| a.created_time.cmp(&b.created_time)) {
        return Ok(f.id.clone());
    }
    let meta = serde_json::json!({ "name": FOLDER_NAME, "mimeType": FOLDER_MIME, "appProperties": { APP_KEY: APP_FOLDER } });
    let r =
        checked(lang, http.send(Req::new("POST", format!("{DRIVE_API}/files?fields=id")).auth(token).body(Body::Json(meta.to_string()))))?;
    let v: serde_json::Value = serde_json::from_slice(&r.body).map_err(|e| gerr(lang, &e.to_string()))?;
    let id = v.get("id").and_then(|i| i.as_str()).unwrap_or("").to_string();
    id_checked(lang, &id)?;
    Ok(id)
}

const FILE_FIELDS: &str = "id,name,size,createdTime";

fn parse_file(lang: &str, r: &Resp) -> Result<DriveFile, String> {
    serde_json::from_slice(&r.body).map_err(|e| gerr(lang, &e.to_string()))
}

/// Uploads the zip `path` as `name` into `folder` with `props`: multipart up to 5 MiB,
/// resumable above.
pub fn upload(
    lang: &str,
    http: &dyn Http,
    token: &str,
    folder: &str,
    name: &str,
    path: &Path,
    props: &BackupProps,
) -> Result<DriveFile, String> {
    upload_as(lang, http, token, folder, path, &file_metadata(name, folder, props))
}

fn upload_as(
    lang: &str,
    http: &dyn Http,
    token: &str,
    folder: &str,
    path: &Path,
    metadata: &serde_json::Value,
) -> Result<DriveFile, String> {
    id_checked(lang, folder)?;
    let size = std::fs::metadata(path).map_err(|e| gerr(lang, &e.to_string()))?.len();
    let meta = metadata.to_string();
    if size <= MULTIPART_MAX {
        let data = std::fs::read(path).map_err(|e| gerr(lang, &e.to_string()))?;
        let boundary = format!("larp-launcher-{}", base64url(&random(12).map_err(|e| gerr(lang, &e))?));
        let body = multipart_body(&boundary, &meta, "application/zip", &data);
        let url = format!("{UPLOAD_API}/files?uploadType=multipart&fields={}", pct(FILE_FIELDS));
        let req = Req::new("POST", url)
            .auth(token)
            .body(Body::Bytes { content_type: format!("multipart/related; boundary={boundary}"), data: body });
        return parse_file(lang, &checked(lang, http.send(req))?);
    }
    let url = format!("{UPLOAD_API}/files?uploadType=resumable&fields={}", pct(FILE_FIELDS));
    let req = Req::new("POST", url)
        .auth(token)
        .header("X-Upload-Content-Type", "application/zip")
        .header("X-Upload-Content-Length", size.to_string())
        .body(Body::Json(meta));
    let r = checked(lang, http.send(req))?;
    let session = r.location.filter(|l| api_url_ok(l)).ok_or_else(|| gerr(lang, "no upload session"))?;
    let req = Req::new("PUT", session).auth(token).body(Body::File { content_type: "application/zip".into(), path: path.to_path_buf() });
    parse_file(lang, &checked(lang, http.send(req))?)
}

/// Our backups in `folder`, newest first.
pub fn list(lang: &str, http: &dyn Http, token: &str, folder: &str) -> Result<Vec<DriveFile>, String> {
    id_checked(lang, folder)?;
    Ok(our_backups(&list_query(lang, http, token, &files_query(folder))?))
}

/// Downloads the file `id` to `dest`.
pub fn download(lang: &str, http: &dyn Http, token: &str, id: &str, dest: &Path) -> Result<(), String> {
    id_checked(lang, id)?;
    let req = Req::new("GET", format!("{DRIVE_API}/files/{id}?alt=media")).auth(token);
    match http.download(req, dest).map_err(|e| gerr(lang, &e))? {
        s if (200..300).contains(&s) => Ok(()),
        s => Err(gerr(lang, &format!("HTTP {s}"))),
    }
}

/// Moves the file `id` to the Drive trash (Drive keeps it there 30 days).
fn trash_file(lang: &str, http: &dyn Http, token: &str, id: &str) -> Result<(), String> {
    id_checked(lang, id)?;
    let req = Req::new("PATCH", format!("{DRIVE_API}/files/{id}?fields=id"))
        .auth(token)
        .body(Body::Json(serde_json::json!({ "trashed": true }).to_string()));
    checked(lang, http.send(req)).map(|_| ())
}

/// Moves our backups in `folder` without a label beyond the newest `keep` to the Drive trash
/// (`keep` 0: none); returns how many.
pub fn prune(lang: &str, http: &dyn Http, token: &str, folder: &str, keep: u32) -> Result<usize, String> {
    id_checked(lang, folder)?;
    if keep == 0 {
        return Ok(0);
    }
    let all = list_query(lang, http, token, &files_query(folder))?;
    let mut n = 0;
    for f in to_prune(&all, keep) {
        if id_ok(&f.id) && trash_file(lang, http, token, &f.id).is_ok() {
            n += 1;
        }
    }
    Ok(n)
}

/// "Löschen": moves our backup `id` in `folder` to the Drive trash, after Drive confirms it is
/// one (`may_delete`); anything else is `err.gdrive_not_found`.
pub fn delete(lang: &str, http: &dyn Http, token: &str, folder: &str, id: &str) -> Result<(), String> {
    delete_if(lang, http, token, folder, id, |meta| may_delete(meta, id, folder))
}

/// Moves `id` to the Drive trash when Drive's answer about it is `ours`.
fn delete_if(lang: &str, http: &dyn Http, token: &str, folder: &str, id: &str, ours: impl Fn(&DriveFile) -> bool) -> Result<(), String> {
    id_checked(lang, folder)?;
    id_checked(lang, id)?;
    let url = format!("{DRIVE_API}/files/{id}?fields={}", pct("id,name,parents,trashed,appProperties"));
    let r = http.send(Req::new("GET", url).auth(token)).map_err(|e| gerr(lang, &e))?;
    if r.status == 404 {
        return Err(tr(lang, "err.gdrive_not_found").to_string());
    }
    let meta = parse_file(lang, &checked(lang, Ok(r))?)?;
    if !ours(&meta) {
        return Err(tr(lang, "err.gdrive_not_found").to_string());
    }
    trash_file(lang, http, token, id)
}

// ---------------------------------------------------------------- larp-more-better's backups

/// The `kind` app property of a backup of larp-more-better (`lmb_backup`).
const KIND_LMB: &str = "lmb";

/// Such a backup's metadata.
fn lmb_metadata(name: &str, folder: &str) -> serde_json::Value {
    serde_json::json!({
        "name": name,
        "parents": [folder],
        "mimeType": "application/zip",
        "appProperties": { APP_KEY: APP_FILE, PROP_KIND: KIND_LMB },
    })
}

/// Whether `f` is one: its name pattern and app properties, not trashed. None is among
/// `our_backups` or `cache_backups`, so larp's card neither lists nor prunes them.
fn is_lmb(f: &DriveFile) -> bool {
    !f.trashed
        && crate::lmb_backup::is_zip_name(&f.name)
        && f.app_properties.get(APP_KEY).map(String::as_str) == Some(APP_FILE)
        && f.app_properties.get(PROP_KIND).map(String::as_str) == Some(KIND_LMB)
}

/// Uploads the zip `path` as `name` into `folder` as a backup of larp-more-better.
pub fn upload_lmb(lang: &str, http: &dyn Http, token: &str, folder: &str, name: &str, path: &Path) -> Result<DriveFile, String> {
    upload_as(lang, http, token, folder, path, &lmb_metadata(name, folder))
}

/// larp-more-better's backups in `folder`, newest first.
pub fn list_lmb(lang: &str, http: &dyn Http, token: &str, folder: &str) -> Result<Vec<DriveFile>, String> {
    id_checked(lang, folder)?;
    let mut out = list_query(lang, http, token, &files_query(folder))?;
    out.retain(is_lmb);
    out.sort_by(|a, b| b.name.cmp(&a.name).then_with(|| b.id.cmp(&a.id)));
    Ok(out)
}

/// Moves the backup `id` of larp-more-better in `folder` to the Drive trash.
pub fn delete_lmb(lang: &str, http: &dyn Http, token: &str, folder: &str, id: &str) -> Result<(), String> {
    delete_if(lang, http, token, folder, id, |f| f.id == id && is_lmb(f) && f.parents.iter().any(|p| p == folder))
}

// ---------------------------------------------------------------- cache backups

/// The cache backup's largest size offered for Drive, in MiB: the choices and the default.
pub const CACHE_LIMIT_CHOICES_MB: [u64; 5] = [1024, 2048, 5120, 10240, 20480];
pub const DEFAULT_CACHE_LIMIT_MB: u64 = 2048;
/// The PUT chunk of a cache upload: 32 MiB (Drive wants multiples of 256 KiB).
pub const CACHE_CHUNK: u64 = 32 * 1024 * 1024;
/// The `kind` app property of a cache backup (`cachebackup`).
pub const KIND_CACHE: &str = "cache";
const PROP_GPU: &str = "gpu";
const PROP_DRIVER: &str = "driver";
const PROP_LARP: &str = "larp";

/// `mb` when it is one of the choices, else the default.
pub fn cache_limit_or_default(mb: u64) -> u64 {
    if CACHE_LIMIT_CHOICES_MB.contains(&mb) {
        mb
    } else {
        DEFAULT_CACHE_LIMIT_MB
    }
}

/// Drive's storage quota (`about.get`): the limit (None: unlimited) and what is used.
#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Quota {
    pub limit: Option<u64>,
    pub usage: u64,
}

/// `about?fields=storageQuota`'s answer; None when it does not parse.
pub fn parse_quota(body: &str) -> Option<Quota> {
    let v: serde_json::Value = serde_json::from_str(body).ok()?;
    let q = v.get("storageQuota")?;
    let num = |k: &str| -> Option<u64> {
        match q.get(k)? {
            serde_json::Value::String(s) => s.parse().ok(),
            serde_json::Value::Number(n) => n.as_u64(),
            _ => None,
        }
    };
    Some(Quota { limit: num("limit"), usage: num("usage").unwrap_or(0) })
}

/// The Drive's quota, or None when Drive does not tell it (an error, a scope that does not
/// allow `about.get`): then only the size limit applies.
pub fn quota(http: &dyn Http, token: &str) -> Option<Quota> {
    let r = http.send(Req::new("GET", format!("{DRIVE_API}/about?fields=storageQuota")).auth(token)).ok()?;
    if !r.ok() {
        return None;
    }
    parse_quota(&r.text())
}

/// Whether a cache backup of `size` bytes may go to Drive: at most `limit` bytes, and room in
/// the Drive when its `quota` is known. `reason`: `too_big` or `no_space`.
#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct CacheGate {
    pub ok: bool,
    pub reason: Option<&'static str>,
    pub size: u64,
    pub limit: u64,
    /// Free and total bytes of the Drive, when known (and limited).
    pub free: Option<u64>,
    pub total: Option<u64>,
}

pub fn cache_gate(size: u64, limit: u64, quota: Option<&Quota>) -> CacheGate {
    let total = quota.and_then(|q| q.limit);
    let free = quota.and_then(|q| q.limit.map(|l| l.saturating_sub(q.usage)));
    let reason = if size > limit {
        Some("too_big")
    } else if free.is_some_and(|f| f < size) {
        Some("no_space")
    } else {
        None
    };
    CacheGate { ok: reason.is_none(), reason, size, limit, free, total }
}

/// What a cache backup is, stored as app properties at the upload (shown in the list).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CacheProps {
    pub gpu: String,
    pub driver: String,
    pub larp: String,
}

/// `v` cut to what fits an app property with `key` (124 bytes for both), on a char boundary.
fn prop_value(key: &str, v: &str) -> String {
    let max = 124 - key.len();
    let mut out = String::new();
    for c in v.chars().filter(|c| !c.is_control()) {
        if out.len() + c.len_utf8() > max {
            break;
        }
        out.push(c);
    }
    out
}

/// A cache backup's metadata: name, parent folder, type, our app property, `kind=cache` and
/// `props`.
pub fn cache_metadata(name: &str, folder: &str, props: &CacheProps) -> serde_json::Value {
    let mut app = serde_json::Map::new();
    app.insert(APP_KEY.into(), APP_FILE.into());
    app.insert(PROP_KIND.into(), KIND_CACHE.into());
    for (k, v) in [(PROP_GPU, &props.gpu), (PROP_DRIVER, &props.driver), (PROP_LARP, &props.larp)] {
        let v = prop_value(k, v);
        if !v.is_empty() {
            app.insert(k.into(), v.into());
        }
    }
    serde_json::json!({
        "name": name,
        "parents": [folder],
        "mimeType": "application/zip",
        "appProperties": app,
    })
}

/// Whether `f` is a cache backup of ours: the cache name pattern, our app property with
/// `kind=cache`, not trashed. These are never among `our_backups`, so "Behalten" never prunes
/// them.
fn is_cache(f: &DriveFile) -> bool {
    !f.trashed
        && crate::cachebackup::is_cache_name(&f.name)
        && f.app_properties.get(APP_KEY).map(String::as_str) == Some(APP_FILE)
        && f.app_properties.get(PROP_KIND).map(String::as_str) == Some(KIND_CACHE)
}

/// Our cache backups among `files`, newest first.
pub fn cache_backups(files: &[DriveFile]) -> Vec<DriveFile> {
    let mut out: Vec<DriveFile> = files.iter().filter(|f| is_cache(f)).cloned().collect();
    out.sort_by(|a, b| b.created_time.cmp(&a.created_time).then_with(|| b.name.cmp(&a.name)));
    out
}

/// A cache backup as the card's list shows it.
#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CacheItem {
    pub id: String,
    pub name: String,
    pub size: u64,
    pub created_time: String,
    pub gpu: Option<String>,
    pub driver: Option<String>,
    pub larp: Option<String>,
}

pub fn cache_item_of(f: &DriveFile) -> CacheItem {
    let get = |k: &str| f.app_properties.get(k).map(|v| prop_value(k, v)).filter(|v| !v.is_empty());
    CacheItem {
        id: f.id.clone(),
        name: f.name.clone(),
        size: f.size,
        created_time: f.created_time.clone(),
        gpu: get(PROP_GPU),
        driver: get(PROP_DRIVER),
        larp: get(PROP_LARP),
    }
}

/// Our cache backups in `folder`, newest first.
pub fn list_cache(lang: &str, http: &dyn Http, token: &str, folder: &str) -> Result<Vec<DriveFile>, String> {
    id_checked(lang, folder)?;
    Ok(cache_backups(&list_query(lang, http, token, &files_query(folder))?))
}

/// Downloads the cache backup `id` (at most `max` bytes) to `dest`.
pub fn download_cache(lang: &str, http: &dyn Http, token: &str, id: &str, dest: &Path, max: u64) -> Result<(), String> {
    id_checked(lang, id)?;
    let req = Req::new("GET", format!("{DRIVE_API}/files/{id}?alt=media")).auth(token);
    match http.download_max(req, dest, max).map_err(|e| gerr(lang, &e))? {
        s if (200..300).contains(&s) => Ok(()),
        s => Err(gerr(lang, &format!("HTTP {s}"))),
    }
}

/// Moves our cache backup `id` in `folder` to the Drive trash, after Drive confirms it is one.
pub fn delete_cache(lang: &str, http: &dyn Http, token: &str, folder: &str, id: &str) -> Result<(), String> {
    delete_if(lang, http, token, folder, id, |f| f.id == id && is_cache(f) && f.parents.iter().any(|p| p == folder))
}

/// How a chunked upload reports, stops and waits.
pub struct Chunked<'a> {
    /// Bytes per PUT; a multiple of 256 KiB.
    pub chunk: u64,
    /// Transient failures in a row before it gives up.
    pub retries: u32,
    /// (bytes Drive has, bytes in all).
    pub progress: &'a dyn Fn(u64, u64),
    pub cancel: &'a AtomicBool,
    /// Waits before the `n`th retry (1, 2, …).
    pub pause: &'a dyn Fn(u32),
}

/// The waits between retries of a chunked upload: 2, 4, 8, … seconds, at most a minute.
pub fn backoff(n: u32) {
    std::thread::sleep(Duration::from_secs((1u64 << n.min(5)).min(60)));
}

/// `Content-Range` of the chunk `start`..`start+len` of `total` bytes; `bytes */total` for
/// none (the status query).
pub fn content_range(start: u64, len: u64, total: u64) -> String {
    if len == 0 {
        format!("bytes */{total}")
    } else {
        format!("bytes {}-{}/{}", start, start + len - 1, total)
    }
}

/// The next byte Drive wants after a 308: the end of its `Range: bytes=0-N` plus one; 0 without
/// a Range (it has nothing yet); None when it does not parse.
pub fn next_offset(range: Option<&str>) -> Option<u64> {
    let Some(r) = range else { return Some(0) };
    let (_, end) = r.trim().strip_prefix("bytes=")?.split_once('-')?;
    end.trim().parse::<u64>().ok().map(|n| n + 1)
}

/// A status worth a retry: a timeout, too many requests, a server error.
fn transient(status: u16) -> bool {
    matches!(status, 408 | 429) || (500..600).contains(&status)
}

/// Uploads the file `path` with the metadata `meta` as a resumable upload in PUT chunks of
/// `o.chunk` bytes (`Content-Range`). A dropped connection or a server error asks Drive how far
/// it got (`bytes */total`) and goes on from there, up to `o.retries` times in a row; a cancel
/// ends the session at Drive.
pub fn upload_chunked(
    lang: &str,
    http: &dyn Http,
    token: &str,
    meta: &serde_json::Value,
    path: &Path,
    o: &Chunked,
) -> Result<DriveFile, String> {
    use std::io::Seek;
    if o.chunk == 0 || !o.chunk.is_multiple_of(256 * 1024) {
        return Err(gerr(lang, "chunk size"));
    }
    let size = std::fs::metadata(path).map_err(|e| gerr(lang, &e.to_string()))?.len();
    let url = format!("{UPLOAD_API}/files?uploadType=resumable&fields={}", pct(FILE_FIELDS));
    let req = Req::new("POST", url)
        .auth(token)
        .header("X-Upload-Content-Type", "application/zip")
        .header("X-Upload-Content-Length", size.to_string())
        .body(Body::Json(meta.to_string()));
    let r = checked(lang, http.send(req))?;
    let session = r.location.filter(|l| api_url_ok(l)).ok_or_else(|| gerr(lang, "no upload session"))?;
    let mut file = std::fs::File::open(path).map_err(|e| gerr(lang, &e.to_string()))?;
    let put = |range: String, data: Vec<u8>| {
        Req::new("PUT", session.clone())
            .auth(token)
            .header("Content-Range", range)
            .body(Body::Bytes { content_type: "application/zip".into(), data })
    };
    let mut offset = 0u64;
    let mut fails = 0u32;
    (o.progress)(0, size);
    loop {
        if o.cancel.load(Ordering::SeqCst) {
            let _ = http.send(Req::new("DELETE", session.clone()).auth(token));
            return Err(tr(lang, "err.cache_cancelled").to_string());
        }
        let len = o.chunk.min(size - offset);
        let mut data = vec![0u8; len as usize];
        file.seek(std::io::SeekFrom::Start(offset)).and_then(|_| file.read_exact(&mut data)).map_err(|e| gerr(lang, &e.to_string()))?;
        let last_err = match http.send(put(content_range(offset, len, size), data)) {
            Ok(r) if r.status == 200 || r.status == 201 => {
                (o.progress)(size, size);
                return parse_file(lang, &r);
            }
            Ok(r) if r.status == 308 => {
                let next = next_offset(r.range.as_deref()).ok_or_else(|| gerr(lang, "bad Range"))?.min(size);
                if next > offset {
                    offset = next;
                    fails = 0;
                    (o.progress)(offset, size);
                    continue;
                }
                // Drive took nothing of it: counts as a failure
                offset = next;
                "no progress".to_string()
            }
            Ok(r) if transient(r.status) => http_error(&r),
            Ok(r) => return Err(gerr(lang, &http_error(&r))),
            Err(e) => e,
        };
        fails += 1;
        if fails > o.retries {
            return Err(gerr(lang, &last_err));
        }
        (o.pause)(fails);
        // how far did Drive get?
        match http.send(put(content_range(0, 0, size), Vec::new())) {
            Ok(r) if r.status == 200 || r.status == 201 => {
                (o.progress)(size, size);
                return parse_file(lang, &r);
            }
            Ok(r) if r.status == 308 => {
                if let Some(n) = next_offset(r.range.as_deref()) {
                    // Drive got further: the failures in a row start again
                    if n.min(size) > offset {
                        fails = 0;
                    }
                    offset = n.min(size);
                    (o.progress)(offset, size);
                }
            }
            Ok(r) if r.status == 404 || r.status == 410 => return Err(gerr(lang, &http_error(&r))),
            // try the same chunk again
            _ => {}
        }
    }
}

#[cfg(test)]
#[path = "gdrive_tests.rs"]
mod tests;
