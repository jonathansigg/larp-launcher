use super::*;
use std::cell::RefCell;
use std::collections::VecDeque;

/// A request as the fake saw it.
#[derive(Debug, Clone)]
struct Seen {
    method: &'static str,
    url: String,
    bearer: Option<String>,
    headers: Vec<(&'static str, String)>,
    form: Vec<(&'static str, String)>,
    json: Option<String>,
    bytes: Option<(String, Vec<u8>)>,
    file: Option<String>,
}

/// Answers each request with the next queued response.
#[derive(Default)]
struct Fake {
    seen: RefCell<Vec<Seen>>,
    replies: RefCell<VecDeque<Result<Resp, String>>>,
}

impl Fake {
    fn reply(self, status: u16, body: &str) -> Self {
        self.replies.borrow_mut().push_back(Ok(Resp { status, body: body.as_bytes().to_vec(), location: None, range: None }));
        self
    }

    fn reply_loc(self, status: u16, location: &str) -> Self {
        self.replies.borrow_mut().push_back(Ok(Resp { status, body: Vec::new(), location: Some(location.into()), range: None }));
        self
    }

    fn fail(self, e: &str) -> Self {
        self.replies.borrow_mut().push_back(Err(e.into()));
        self
    }

    fn seen(&self) -> Vec<Seen> {
        self.seen.borrow().clone()
    }
}

impl Http for Fake {
    fn send(&self, req: Req) -> Result<Resp, String> {
        let mut s = Seen {
            method: req.method,
            url: req.url.clone(),
            bearer: req.bearer.clone(),
            headers: req.headers.clone(),
            form: Vec::new(),
            json: None,
            bytes: None,
            file: None,
        };
        match req.body {
            Body::Empty => {}
            Body::Form(f) => s.form = f,
            Body::Json(j) => s.json = Some(j),
            Body::Bytes { content_type, data } => s.bytes = Some((content_type, data)),
            Body::File { path, .. } => s.file = Some(path.display().to_string()),
        }
        self.seen.borrow_mut().push(s);
        self.replies.borrow_mut().pop_front().unwrap_or_else(|| Err("no reply queued".into()))
    }
}

#[derive(Default)]
struct Mem(RefCell<Option<String>>);

impl Secrets for Mem {
    fn read(&self) -> Option<String> {
        self.0.borrow().clone()
    }
    fn write(&self, token: &str) -> Result<(), String> {
        *self.0.borrow_mut() = Some(token.into());
        Ok(())
    }
    fn delete(&self) {
        *self.0.borrow_mut() = None;
    }
}

const C: Client = Client { id: "cid.apps.googleusercontent.com", secret: "sec" };

fn file(id: &str, name: &str, ours: bool) -> DriveFile {
    let mut app = BTreeMap::new();
    if ours {
        app.insert(APP_KEY.to_string(), "backup".to_string());
    }
    DriveFile {
        id: id.into(),
        name: name.into(),
        size: 10,
        created_time: String::new(),
        app_properties: app,
        trashed: false,
        parents: Vec::new(),
    }
}

/// `f` with the app property `k` = `v`.
fn with_prop(mut f: DriveFile, k: &str, v: &str) -> DriveFile {
    f.app_properties.insert(k.into(), v.into());
    f
}

const BOTH: crate::backup::Parts = crate::backup::Parts { settings: true, saves: true };

fn manual(label: Option<&str>) -> BackupProps {
    BackupProps { parts: BOTH, auto: false, label: label.map(String::from) }
}

fn tmp(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("larp-gdrive-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

// ---------------------------------------------------------------- client, encoding, PKCE

#[test]
fn client_needs_both_values() {
    assert_eq!(client_from(Some("a"), Some("b")), Some(Client { id: "a", secret: "b" }));
    assert_eq!(client_from(Some(" a "), Some("b")).map(|c| c.id), Some("a"));
    assert_eq!(client_from(None, Some("b")), None);
    assert_eq!(client_from(Some("a"), None), None);
    assert_eq!(client_from(Some(""), Some("b")), None);
    assert_eq!(client_from(Some("a"), Some("  ")), None);
}

#[test]
fn base64url_round_trips() {
    assert_eq!(base64url(b""), "");
    assert_eq!(base64url(b"f"), "Zg");
    assert_eq!(base64url(b"fo"), "Zm8");
    assert_eq!(base64url(b"foo"), "Zm9v");
    assert_eq!(base64url(&[0xfb, 0xff]), "-_8");
    for n in 0..40u8 {
        let data: Vec<u8> = (0..n).map(|i| i.wrapping_mul(37)).collect();
        assert_eq!(base64url_decode(&base64url(&data)).unwrap(), data);
    }
    assert_eq!(base64url_decode("Zm9v=").unwrap(), b"foo");
    assert_eq!(base64url_decode("Zm9v!"), None);
}

#[test]
fn pkce_matches_rfc7636_vector() {
    // RFC 7636, Appendix B
    assert_eq!(pkce_challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
    let v = new_verifier().unwrap();
    assert_eq!(v.len(), 43);
    assert!(v.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'));
    assert_ne!(v, new_verifier().unwrap());
    assert_ne!(new_state().unwrap(), new_state().unwrap());
}

#[test]
fn pct_encodes_and_decodes() {
    assert_eq!(pct("a b/c:d~e"), "a%20b%2Fc%3Ad~e");
    assert_eq!(pct("ä"), "%C3%A4");
    assert_eq!(pct_decode("a%20b+c%2F").as_deref(), Some("a b c/"));
    assert_eq!(pct_decode("%zz"), None);
    assert_eq!(pct_decode("%4"), None);
}

#[test]
fn auth_url_has_every_parameter() {
    let u = auth_url("cid", "http://127.0.0.1:5000/", "chal", "st8");
    assert!(u.starts_with("https://accounts.google.com/o/oauth2/v2/auth?"), "{u}");
    for part in [
        "client_id=cid",
        "redirect_uri=http%3A%2F%2F127.0.0.1%3A5000%2F",
        "response_type=code",
        "scope=openid%20email%20https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fdrive.file",
        "code_challenge=chal",
        "code_challenge_method=S256",
        "state=st8",
        "access_type=offline",
        "prompt=consent",
    ] {
        assert!(u.contains(part), "{part} missing in {u}");
    }
    // only drive.file of Drive's scopes
    assert!(!u.contains("auth%2Fdrive%20") && !u.contains("drive.readonly") && !u.contains("drive.appdata"));
    assert_eq!(redirect_uri(5000), "http://127.0.0.1:5000/");
}

// ---------------------------------------------------------------- the loopback request

#[test]
fn callback_parsing() {
    let st = "abc-123_x";
    let good = "GET /?state=abc-123_x&code=4%2F0Ab_c&scope=email HTTP/1.1\r\nHost: 127.0.0.1:5000\r\n\r\n";
    assert_eq!(parse_callback(good, st), Callback::Code("4/0Ab_c".into()));
    // the order of the parameters does not matter
    assert_eq!(parse_callback("GET /?code=xyz&state=abc-123_x HTTP/1.1\r\n\r\n", st), Callback::Code("xyz".into()));
    assert_eq!(parse_callback("GET /?state=other&code=xyz HTTP/1.1\r\n\r\n", st), Callback::WrongState);
    assert_eq!(parse_callback("GET /?state=abc-123_&code=xyz HTTP/1.1\r\n\r\n", st), Callback::WrongState);
    assert_eq!(parse_callback("GET /?error=access_denied&state=abc-123_x HTTP/1.1\r\n\r\n", st), Callback::Denied("access_denied".into()));
    // an error with a foreign state is no answer of ours either
    assert_eq!(parse_callback("GET /?error=access_denied&state=nope HTTP/1.1\r\n\r\n", st), Callback::WrongState);
    for garbage in [
        "",
        "\r\n\r\n",
        "hello",
        "GET /favicon.ico HTTP/1.1\r\n\r\n",
        "GET / HTTP/1.1\r\n\r\n",
        "GET /?code=xyz HTTP/1.1\r\n\r\n",
        "POST /?state=abc-123_x&code=xyz HTTP/1.1\r\n\r\n",
        "GET /other?state=abc-123_x&code=xyz HTTP/1.1\r\n\r\n",
        "GET /?state=abc-123_x&code= HTTP/1.1\r\n\r\n",
        "GET /?state=abc-123_x HTTP/1.1\r\n\r\n",
        "GET /?state=abc-123_x&code=xyz\r\n\r\n",
        "GET /?state=abc-123_x&code=xyz FTP/1 extra\r\n\r\n",
        "\u{0}\u{1}\u{2}",
    ] {
        assert_eq!(parse_callback(garbage, st), Callback::Ignored, "{garbage:?}");
    }
}

#[test]
fn page_is_a_complete_response() {
    let p = page("de", true);
    assert!(p.starts_with("HTTP/1.1 200 OK\r\n"));
    assert!(p.contains("Angemeldet"), "{p}");
    let (head, body) = p.split_once("\r\n\r\n").unwrap();
    assert!(head.contains(&format!("Content-Length: {}", body.len())));
    assert!(page("en", false).starts_with("HTTP/1.1 400"));
}

fn send_raw(port: u16, text: &str) -> String {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.write_all(text.as_bytes()).unwrap();
    let mut out = String::new();
    let _ = s.read_to_string(&mut out);
    out
}

#[test]
fn listener_ignores_strangers_and_takes_the_redirect() {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let client = std::thread::spawn(move || {
        let a = send_raw(port, "GET /favicon.ico HTTP/1.1\r\n\r\n");
        let b = send_raw(port, "GET /?state=evil&code=bad HTTP/1.1\r\n\r\n");
        let c = send_raw(port, "GET /?state=s1&code=good HTTP/1.1\r\nHost: x\r\n\r\n");
        (a, b, c)
    });
    let cancel = AtomicBool::new(false);
    let r = wait_for_code("en", &l, "s1", Instant::now() + Duration::from_secs(20), &cancel);
    assert_eq!(r, Ok("good".into()));
    let (a, b, c) = client.join().unwrap();
    assert!(a.starts_with("HTTP/1.1 404"), "{a}");
    assert!(b.starts_with("HTTP/1.1 404"), "{b}");
    assert!(c.starts_with("HTTP/1.1 200"), "{c}");
}

#[test]
fn listener_reports_denial_timeout_and_cancel() {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let t = std::thread::spawn(move || send_raw(port, "GET /?error=access_denied&state=s2 HTTP/1.1\r\n\r\n"));
    let cancel = AtomicBool::new(false);
    let r = wait_for_code("en", &l, "s2", Instant::now() + Duration::from_secs(20), &cancel);
    assert_eq!(r, Err(LoginError::Denied("access_denied".into())));
    assert!(t.join().unwrap().starts_with("HTTP/1.1 400"));
    assert_eq!(wait_for_code("en", &l, "s2", Instant::now(), &cancel), Err(LoginError::Timeout));
    cancel.store(true, Ordering::SeqCst);
    assert_eq!(wait_for_code("en", &l, "s2", Instant::now() + Duration::from_secs(20), &cancel), Err(LoginError::Cancelled));
}

// ---------------------------------------------------------------- tokens

#[test]
fn token_responses() {
    let t = parse_tokens(
        r#"{"access_token":"ya29.a","expires_in":3599,"refresh_token":"1//r","scope":"x","token_type":"Bearer","id_token":"h.p.s"}"#,
    )
    .unwrap();
    assert_eq!(t.access_token, "ya29.a");
    assert_eq!(t.expires_in, 3599);
    assert_eq!(t.refresh_token.as_deref(), Some("1//r"));
    let t = parse_tokens(r#"{"access_token":"ya29.b"}"#).unwrap();
    assert_eq!((t.expires_in, t.refresh_token), (3600, None));
    assert_eq!(
        parse_tokens(r#"{"error":"invalid_grant","error_description":"Token has been expired or revoked."}"#),
        Err(TokenError::InvalidGrant)
    );
    assert_eq!(
        parse_tokens(r#"{"error":"invalid_client","error_description":"Unauthorized"}"#),
        Err(TokenError::Other("invalid_client: Unauthorized".into()))
    );
    assert!(matches!(parse_tokens("<html>oops</html>"), Err(TokenError::Other(_))));
    assert!(matches!(parse_tokens(r#"{"access_token":""}"#), Err(TokenError::Other(_))));
}

#[test]
fn drive_scope_must_be_granted() {
    assert!(has_drive_scope(None));
    assert!(has_drive_scope(Some("openid https://www.googleapis.com/auth/drive.file https://www.googleapis.com/auth/userinfo.email")));
    assert!(!has_drive_scope(Some("openid https://www.googleapis.com/auth/userinfo.email")));
    assert!(!has_drive_scope(Some("https://www.googleapis.com/auth/drive.file.x")));
}

#[test]
fn email_from_the_id_token() {
    let payload = base64url(br#"{"iss":"https://accounts.google.com","email":"name@gmail.com","email_verified":true}"#);
    assert_eq!(email_from_id_token(&format!("eyJhbGciOiJSUzI1NiJ9.{payload}.sig")).as_deref(), Some("name@gmail.com"));
    assert_eq!(email_from_id_token("nodots"), None);
    assert_eq!(email_from_id_token(&format!("h.{}.s", base64url(br#"{"sub":"1"}"#))), None);
    assert_eq!(email_from_id_token("h.!!!.s"), None);
}

#[test]
fn code_exchange_sends_the_verifier() {
    let http = Fake::default().reply(200, r#"{"access_token":"A","refresh_token":"R","expires_in":3600}"#);
    let t = exchange_code("en", &http, C, "the-code", "the-verifier", "http://127.0.0.1:1/").unwrap();
    assert_eq!(t.refresh_token.as_deref(), Some("R"));
    let s = &http.seen()[0];
    assert_eq!((s.method, s.url.as_str()), ("POST", TOKEN_URL));
    let f: BTreeMap<_, _> = s.form.iter().cloned().collect();
    assert_eq!(f["code"], "the-code");
    assert_eq!(f["code_verifier"], "the-verifier");
    assert_eq!(f["grant_type"], "authorization_code");
    assert_eq!(f["redirect_uri"], "http://127.0.0.1:1/");
    assert_eq!(f["client_id"], C.id);
    assert_eq!(f["client_secret"], C.secret);
    let http = Fake::default().reply(400, r#"{"error":"invalid_grant"}"#);
    let e = exchange_code("en", &http, C, "c", "v", "r").unwrap_err();
    assert!(e.contains("invalid_grant"), "{e}");
}

#[test]
fn access_token_refreshes_once_and_forgets_a_revoked_grant() {
    forget_access();
    let secrets = Mem::default();
    let mut expired = false;
    let e = access_token("en", &Fake::default(), C, &secrets, &mut expired).unwrap_err();
    assert_eq!(e, tr("en", "err.gdrive_not_connected"));
    secrets.write("R1").unwrap();
    let http = Fake::default().reply(200, r#"{"access_token":"A1","expires_in":3600,"refresh_token":"R2"}"#);
    assert_eq!(access_token("en", &http, C, &secrets, &mut expired).unwrap(), "A1");
    // a rotated refresh token is stored
    assert_eq!(secrets.read().as_deref(), Some("R2"));
    let f: BTreeMap<_, _> = http.seen()[0].form.iter().cloned().collect();
    assert_eq!((f["grant_type"].as_str(), f["refresh_token"].as_str()), ("refresh_token", "R1"));
    // the second call takes the one in memory
    assert_eq!(access_token("en", &Fake::default(), C, &secrets, &mut expired).unwrap(), "A1");
    forget_access();
    let http = Fake::default().reply(400, r#"{"error":"invalid_grant"}"#);
    let e = access_token("en", &http, C, &secrets, &mut expired).unwrap_err();
    assert_eq!(e, tr("en", "err.gdrive_expired"));
    assert!(expired);
    assert_eq!(secrets.read(), None);
    forget_access();
}

#[test]
fn revoke_posts_the_token() {
    let http = Fake::default().reply(200, "").reply(400, r#"{"error":"invalid_token"}"#).reply(503, "down");
    assert!(revoke(&http, "R").is_ok());
    assert!(revoke(&http, "R").is_ok(), "an invalid token is revoked already");
    assert!(revoke(&http, "R").is_err());
    let s = &http.seen()[0];
    assert_eq!((s.method, s.url.as_str()), ("POST", REVOKE_URL));
    assert_eq!(s.form, vec![("token", "R".to_string())]);
}

#[test]
fn email_falls_back_to_userinfo() {
    let http = Fake::default().reply(200, r#"{"email":"x@y.org"}"#);
    let t = Tokens { access_token: "A".into(), expires_in: 1, refresh_token: None, id_token: None, scope: None };
    assert_eq!(account_email(&http, &t).as_deref(), Some("x@y.org"));
    let s = &http.seen()[0];
    assert_eq!((s.url.as_str(), s.bearer.as_deref()), (USERINFO_URL, Some("A")));
}

// ---------------------------------------------------------------- Drive

#[test]
fn credential_target_and_hosts() {
    assert_eq!(CRED_TARGET, "larp-launcher/google-drive");
    assert!(api_url_ok("https://www.googleapis.com/drive/v3/files"));
    assert!(api_url_ok("https://oauth2.googleapis.com/token"));
    assert!(!api_url_ok("https://www.googleapis.com.evil.org/x"));
    assert!(!api_url_ok("http://www.googleapis.com/x"));
    assert!(!api_url_ok("https://accounts.google.com/o/oauth2/v2/auth"));
    for u in [TOKEN_URL, REVOKE_URL, DRIVE_API, UPLOAD_API, USERINFO_URL] {
        assert!(api_url_ok(&format!("{u}/")), "{u}");
    }
}

#[test]
fn multipart_body_layout() {
    let b = multipart_body("BND", r#"{"name":"a.zip"}"#, "application/zip", b"PK\x03\x04data");
    let expected = b"--BND\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{\"name\":\"a.zip\"}\r\n\
--BND\r\nContent-Type: application/zip\r\n\r\nPK\x03\x04data\r\n--BND--\r\n";
    assert_eq!(b, expected.to_vec());
    let m = file_metadata("larp-backup-2026-01-02_030405.zip", "F1", &manual(None));
    assert_eq!(m["parents"][0], "F1");
    assert_eq!(m["appProperties"][APP_KEY], "backup");
    assert_eq!(m["mimeType"], "application/zip");
}

#[test]
fn list_parsing() {
    let body = r#"{"nextPageToken":"p2","files":[
        {"id":"a1","name":"larp-backup-2026-01-02_030405.zip","size":"12345","createdTime":"2026-01-02T03:04:06.000Z","appProperties":{"larpLauncher":"backup"}},
        {"id":"b2","name":"other.txt"}]}"#;
    let (files, next) = parse_list(body).unwrap();
    assert_eq!(next.as_deref(), Some("p2"));
    assert_eq!(files.len(), 2);
    assert_eq!(files[0].size, 12345);
    assert_eq!(files[0].created_time, "2026-01-02T03:04:06.000Z");
    assert_eq!(files[1].size, 0);
    assert!(files[1].app_properties.is_empty());
    let (files, next) = parse_list(r#"{"files":[],"nextPageToken":""}"#).unwrap();
    assert!(files.is_empty() && next.is_none());
    assert!(parse_list(r#"{}"#).unwrap().0.is_empty());
    assert!(parse_list("nope").is_err());
    // the UI gets no app properties
    let json = serde_json::to_value(&parse_list(body).unwrap().0[0]).unwrap();
    assert_eq!(json["createdTime"], "2026-01-02T03:04:06.000Z");
    assert!(json.get("appProperties").is_none());
}

#[test]
fn queries_escape_and_find_ours() {
    assert_eq!(
        folder_query(),
        "name = 'larp Launcher Backups' and mimeType = 'application/vnd.google-apps.folder' and trashed = false and appProperties has { key='larpLauncher' and value='backups' }"
    );
    assert_eq!(files_query("F1"), "'F1' in parents and trashed = false");
    assert_eq!(q_lit("a'b\\c"), "'a\\'b\\\\c'");
}

#[test]
fn retention_keeps_newest_of_ours_only() {
    let mut files: Vec<DriveFile> =
        (1..=13).map(|d| file(&format!("id{d}"), &format!("larp-backup-2026-01-{d:02}_120000.zip"), true)).collect();
    files.push(file("x1", "larp-backup-2025-01-01_120000.zip", false)); // not marked as ours
    files.push(file("x2", "notes.zip", true)); // not our name
    files.push(file("x3", "larp-backup-2025-1-01_120000.zip", true));
    let mut trashed = file("x4", "larp-backup-2024-01-01_120000.zip", true);
    trashed.trashed = true;
    files.push(trashed);
    let ours = our_backups(&files);
    assert_eq!(ours.len(), 13);
    assert_eq!(ours[0].id, "id13");
    let gone: Vec<_> = to_prune(&files, 10).into_iter().map(|f| f.id).collect();
    assert_eq!(gone, vec!["id3", "id2", "id1"]);
    assert!(to_prune(&files, 20).is_empty());
}

#[test]
fn ids_are_checked() {
    assert!(id_ok("1AbC-d_e"));
    for bad in ["", "a/b", "a?b", "a b", "..", "a%2F"] {
        assert!(!id_ok(bad), "{bad}");
    }
    let http = Fake::default();
    assert!(download("en", &http, "T", "../x", Path::new("x")).is_err());
    assert!(http.seen().is_empty());
}

#[test]
fn ensure_folder_reuses_finds_or_creates() {
    // the known one still there
    let http = Fake::default().reply(200, r#"{"id":"F1","trashed":false}"#);
    assert_eq!(ensure_folder("en", &http, "T", Some("F1")).unwrap(), "F1");
    assert_eq!(http.seen()[0].bearer.as_deref(), Some("T"));
    // the known one gone: found by name and app property
    let http = Fake::default().reply(404, r#"{"error":{"code":404,"message":"File not found"}}"#).reply(
        200,
        r#"{"files":[{"id":"F2","name":"larp Launcher Backups","createdTime":"2026-02-01T00:00:00Z"},{"id":"F0","name":"larp Launcher Backups","createdTime":"2026-01-01T00:00:00Z"}]}"#,
    );
    assert_eq!(ensure_folder("en", &http, "T", Some("F1")).unwrap(), "F0");
    let q = &http.seen()[1].url;
    assert!(q.starts_with(&format!("{DRIVE_API}/files?q=")), "{q}");
    assert!(q.contains(&pct(&folder_query())), "{q}");
    // a trashed one and none found: created
    let http = Fake::default().reply(200, r#"{"id":"F1","trashed":true}"#).reply(200, r#"{"files":[]}"#).reply(200, r#"{"id":"NEW"}"#);
    assert_eq!(ensure_folder("en", &http, "T", Some("F1")).unwrap(), "NEW");
    let create = &http.seen()[2];
    assert_eq!(create.method, "POST");
    let meta: serde_json::Value = serde_json::from_str(create.json.as_deref().unwrap()).unwrap();
    assert_eq!(meta["name"], FOLDER_NAME);
    assert_eq!(meta["mimeType"], FOLDER_MIME);
    assert_eq!(meta["appProperties"][APP_KEY], "backups");
    // a server error is told, not papered over with a new folder
    let http = Fake::default().reply(500, "boom");
    let e = ensure_folder("en", &http, "T", Some("F1")).unwrap_err();
    assert!(e.contains("HTTP 500"), "{e}");
    let http = Fake::default().fail("dns failed");
    assert!(ensure_folder("en", &http, "T", None).unwrap_err().contains("dns failed"));
}

#[test]
fn small_upload_is_multipart() {
    let d = tmp("up-small");
    let zip = d.join("b.zip");
    std::fs::write(&zip, b"PKzip").unwrap();
    let http = Fake::default().reply(200, r#"{"id":"N1","name":"larp-backup-2026-01-02_030405.zip","size":"5","createdTime":"t"}"#);
    let f = upload("en", &http, "T", "F1", "larp-backup-2026-01-02_030405.zip", &zip, &manual(Some("vor Mod-Test"))).unwrap();
    assert_eq!((f.id.as_str(), f.size), ("N1", 5));
    let s = &http.seen()[0];
    assert!(s.url.starts_with(&format!("{UPLOAD_API}/files?uploadType=multipart")), "{}", s.url);
    let (ct, body) = s.bytes.clone().unwrap();
    let boundary = ct.strip_prefix("multipart/related; boundary=").unwrap();
    let text = String::from_utf8_lossy(&body);
    assert!(text.starts_with(&format!("--{boundary}\r\n")));
    assert!(text.contains("\"parents\":[\"F1\"]"), "{text}");
    assert!(text.contains("\"label\":\"vor Mod-Test\""), "{text}");
    assert!(text.contains("\"kind\":\"manual\""), "{text}");
    assert!(text.contains("\r\n\r\nPKzip\r\n"), "{text}");
    assert!(text.ends_with(&format!("--{boundary}--\r\n")));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn large_upload_is_resumable() {
    let d = tmp("up-large");
    let zip = d.join("b.zip");
    std::fs::write(&zip, vec![7u8; (MULTIPART_MAX + 1) as usize]).unwrap();
    let http = Fake::default()
        .reply_loc(200, "https://www.googleapis.com/upload/drive/v3/files?uploadType=resumable&upload_id=U1")
        .reply(200, r#"{"id":"N2","name":"n.zip"}"#);
    assert_eq!(upload("en", &http, "T", "F1", "n.zip", &zip, &manual(None)).unwrap().id, "N2");
    let seen = http.seen();
    assert!(seen[0].url.contains("uploadType=resumable"));
    assert!(seen[0].headers.contains(&("X-Upload-Content-Length", (MULTIPART_MAX + 1).to_string())));
    let meta: serde_json::Value = serde_json::from_str(seen[0].json.as_deref().unwrap()).unwrap();
    assert_eq!(meta["appProperties"]["parts"], "settings,saves");
    assert_eq!(seen[1].method, "PUT");
    assert!(seen[1].url.ends_with("upload_id=U1"));
    assert_eq!(seen[1].file.as_deref(), Some(zip.display().to_string().as_str()));
    // an upload session on a foreign host is refused
    let http = Fake::default().reply_loc(200, "https://evil.example/upload");
    assert!(upload("en", &http, "T", "F1", "n.zip", &zip, &manual(None)).is_err());
    assert_eq!(http.seen().len(), 1);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn list_download_and_prune() {
    let page1 = r#"{"nextPageToken":"P2","files":[{"id":"a","name":"larp-backup-2026-01-01_000000.zip","appProperties":{"larpLauncher":"backup"}}]}"#;
    let page2 = r#"{"files":[{"id":"b","name":"larp-backup-2026-01-02_000000.zip","appProperties":{"larpLauncher":"backup"}},{"id":"c","name":"mine.zip"}]}"#;
    let http = Fake::default().reply(200, page1).reply(200, page2);
    let got: Vec<_> = list("en", &http, "T", "F1").unwrap().into_iter().map(|f| f.id).collect();
    assert_eq!(got, vec!["b", "a"]);
    assert!(http.seen()[1].url.ends_with("&pageToken=P2"));
    assert!(http.seen()[0].url.contains(&pct("'F1' in parents and trashed = false")));

    let d = tmp("down");
    let dest = d.join("x.zip");
    let http = Fake::default().reply(200, "PKdata").reply(403, "{}");
    download("en", &http, "T", "a", &dest).unwrap();
    assert_eq!(std::fs::read(&dest).unwrap(), b"PKdata");
    assert_eq!(http.seen()[0].url, format!("{DRIVE_API}/files/a?alt=media"));
    assert!(download("en", &http, "T", "a", &d.join("y.zip")).is_err());
    assert!(!d.join("y.zip").exists());
    let _ = std::fs::remove_dir_all(&d);

    let files: Vec<String> = (1..=12)
        .map(|i| format!(r#"{{"id":"i{i}","name":"larp-backup-2026-01-{i:02}_000000.zip","appProperties":{{"larpLauncher":"backup"}}}}"#))
        .collect();
    let body = format!(r#"{{"files":[{}]}}"#, files.join(","));
    let http = Fake::default().reply(200, &body).reply(200, r#"{"id":"i2"}"#).reply(500, "{}");
    assert_eq!(prune("en", &http, "T", "F1", 10).unwrap(), 1);
    let seen = http.seen();
    assert_eq!((seen[1].method, seen[1].url.as_str()), ("PATCH", format!("{DRIVE_API}/files/i2?fields=id").as_str()));
    assert_eq!(seen[1].json.as_deref(), Some(r#"{"trashed":true}"#));
    assert!(seen[2].url.contains("/files/i1?"));
}

#[test]
fn http_errors_read_googles_message() {
    let r =
        Resp { status: 403, body: br#"{"error":{"code":403,"message":"Insufficient Permission"}}"#.to_vec(), location: None, range: None };
    assert_eq!(http_error(&r), "HTTP 403: Insufficient Permission");
    let r = Resp { status: 502, body: Vec::new(), location: None, range: None };
    assert_eq!(http_error(&r), "HTTP 502");
}

#[test]
fn drive_state_defaults_and_keeps_no_token() {
    let s: DriveState = serde_json::from_str(r#"{"email":"a@b.c","auto":true,"refresh_token":"x"}"#).unwrap();
    assert_eq!(s, DriveState { email: Some("a@b.c".into()), auto: true, ..Default::default() });
    assert_eq!(s.parts, crate::backup::Parts { settings: true, saves: true });
    let json = serde_json::to_string(&s).unwrap();
    assert!(!json.contains("token"), "{json}");
}

// ---------------------------------------------------------------- several backups

#[test]
fn upload_metadata_carries_app_properties() {
    let p = BackupProps { parts: crate::backup::Parts { settings: true, saves: false }, auto: true, label: None };
    let m = file_metadata("larp-backup-2026-01-02_030405.zip", "F1", &p);
    let app = m["appProperties"].as_object().unwrap();
    assert_eq!(app[APP_KEY], "backup");
    assert_eq!(app["parts"], "settings");
    assert_eq!(app["kind"], "auto");
    assert!(!app.contains_key("label"));
    let p = BackupProps { parts: crate::backup::Parts { settings: false, saves: true }, auto: false, label: Some("vor Mod-Test".into()) };
    let m = file_metadata("larp-backup-2026-01-02_030405.zip", "F1", &p);
    assert_eq!(m["appProperties"]["parts"], "saves");
    assert_eq!(m["appProperties"]["kind"], "manual");
    assert_eq!(m["appProperties"]["label"], "vor Mod-Test");
    // a label is sanitized here too, and a blank one is left out
    let m = file_metadata("n.zip", "F1", &manual(Some("a\"b\n")));
    assert_eq!(m["appProperties"]["label"], "ab");
    let m = file_metadata("n.zip", "F1", &manual(Some("  \t ")));
    assert!(m["appProperties"].get("label").is_none());
    // every app property fits Drive's 124 bytes for key and value
    let m = file_metadata("n.zip", "F1", &manual(Some(&"ü".repeat(200))));
    for (k, v) in m["appProperties"].as_object().unwrap() {
        assert!(k.len() + v.as_str().unwrap().len() <= 124, "{k}");
    }
}

#[test]
fn list_items_read_app_properties() {
    let body = r#"{"files":[
        {"id":"a","name":"larp-backup-2026-01-02_030405.zip","size":"2048","createdTime":"2026-01-02T02:04:06.000Z",
         "appProperties":{"larpLauncher":"backup","parts":"settings,saves","kind":"manual","label":"vor Mod-Test"}},
        {"id":"b","name":"larp-backup-2026-01-01_030405.zip","appProperties":{"larpLauncher":"backup"}},
        {"id":"c","name":"larp-backup-2025-12-31_030405.zip","appProperties":{"larpLauncher":"backup","parts":"saves,bogus","kind":"weird","label":"  "}},
        {"id":"d","name":"larp-backup-2025-12-30_030405.zip","appProperties":{"larpLauncher":"backup","parts":"saves","kind":"auto"}}]}"#;
    let files = our_backups(&parse_list(body).unwrap().0);
    let items: Vec<DriveItem> = files.iter().map(item_of).collect();
    assert_eq!(items[0].parts, Some(BOTH));
    assert_eq!(items[0].kind, Some("manual"));
    assert_eq!(items[0].label.as_deref(), Some("vor Mod-Test"));
    assert_eq!(items[0].size, 2048);
    // an older backup without them
    assert_eq!((items[1].parts, items[1].kind, items[1].label.as_deref()), (None, None, None));
    // unknown values count as missing
    assert_eq!((items[2].parts, items[2].kind, items[2].label.as_deref()), (None, None, None));
    assert_eq!(items[3].parts, Some(crate::backup::Parts { settings: false, saves: true }));
    assert_eq!(items[3].kind, Some("auto"));
}

#[test]
fn list_item_json_shape() {
    let f = with_prop(
        with_prop(with_prop(file("a1", "larp-backup-2026-01-02_030405.zip", true), "parts", "settings"), "kind", "manual"),
        "label",
        "x",
    );
    let json = serde_json::to_value(item_of(&f)).unwrap();
    assert_eq!(
        json,
        serde_json::json!({
            "id": "a1",
            "name": "larp-backup-2026-01-02_030405.zip",
            "size": 10,
            "createdTime": "",
            "parts": { "settings": true, "saves": false },
            "kind": "manual",
            "label": "x",
        })
    );
    let json = serde_json::to_value(item_of(&file("a2", "larp-backup-2026-01-02_030405.zip", true))).unwrap();
    assert!(json["parts"].is_null() && json["kind"].is_null() && json["label"].is_null(), "{json}");
    assert!(json.get("appProperties").is_none() && json.get("parents").is_none());
}

#[test]
fn labels_are_sanitized() {
    assert_eq!(sanitize_label("vor Mod-Test").as_deref(), Some("vor Mod-Test"));
    assert_eq!(sanitize_label("  a \t\n b\r\u{0}c  ").as_deref(), Some("a b c"));
    assert_eq!(sanitize_label("say \"hi\" 'there' `x` \\y <b> „z“ «w»").as_deref(), Some("say hi there x y b z w"));
    assert_eq!(sanitize_label(""), None);
    assert_eq!(sanitize_label(" \u{7}\"' "), None);
    let long = "x".repeat(100);
    assert_eq!(sanitize_label(&long).unwrap().chars().count(), LABEL_MAX);
    // multi-byte characters: at most 60 and within the app property's bytes
    let l = sanitize_label(&"😀".repeat(70)).unwrap();
    assert!(l.chars().count() <= LABEL_MAX && l.len() + PROP_LABEL.len() <= 124, "{}", l.len());
    // 60 "ä" would be 120 bytes, one too many with the key
    let l = sanitize_label(&"ä".repeat(70)).unwrap();
    assert_eq!(l.chars().count(), 59);
    assert_eq!(sanitize_label(&"ä".repeat(30)).unwrap().chars().count(), 30);
    // no trailing space where the cut fell
    assert_eq!(sanitize_label(&format!("{} b", "a".repeat(59))).as_deref(), Some("a".repeat(59).as_str()));
}

#[test]
fn retention_follows_keep_and_spares_labels() {
    let name = |d: u32| format!("larp-backup-2026-{:02}-{:02}_120000.zip", 1 + (d - 1) / 28, 1 + (d - 1) % 28);
    let mut files: Vec<DriveFile> = (1..=60).map(|d| file(&format!("id{d}"), &name(d), true)).collect();
    let order: Vec<String> = our_backups(&files).into_iter().map(|f| f.id).collect();
    assert_eq!(order.len(), 60);
    assert_eq!((order[0].as_str(), order[59].as_str()), ("id60", "id1"));
    for keep in [5u32, 10, 20, 50] {
        let gone = to_prune(&files, keep);
        assert_eq!(gone.len(), 60 - keep as usize, "keep {keep}");
        let gone_ids: Vec<String> = gone.into_iter().map(|f| f.id).collect();
        assert_eq!(gone_ids, order[keep as usize..].to_vec());
    }
    assert!(to_prune(&files, 0).is_empty(), "all: nothing goes");
    // labeled backups never go and do not count
    let oldest = order[59].clone();
    let second = order[1].clone();
    for f in files.iter_mut() {
        if f.id == oldest || f.id == second {
            f.app_properties.insert("kind".into(), "manual".into());
            f.app_properties.insert("label".into(), "vor Mod-Test".into());
        }
    }
    let gone: Vec<String> = to_prune(&files, 5).into_iter().map(|f| f.id).collect();
    assert_eq!(gone.len(), 58 - 5);
    assert!(!gone.contains(&oldest) && !gone.contains(&second));
    let kept: Vec<&String> = order.iter().filter(|id| !gone.contains(id)).collect();
    assert_eq!(kept.len(), 7);
    // a blank label protects nothing
    for f in files.iter_mut() {
        if f.id == oldest {
            f.app_properties.insert("label".into(), " ".into());
        }
    }
    assert!(to_prune(&files, 5).iter().any(|f| f.id == oldest));
}

#[test]
fn keep_setting_defaults_and_choices() {
    assert_eq!(DriveState::default().keep, 10);
    let s: DriveState = serde_json::from_str(r#"{"email":"a@b.c"}"#).unwrap();
    assert_eq!(s.keep, 10, "launcher.json without keep");
    let s: DriveState = serde_json::from_str(r#"{"keep":0}"#).unwrap();
    assert_eq!(s.keep, 0);
    for k in [5, 10, 20, 50, 0] {
        assert_eq!(keep_or_default(k), k);
    }
    for k in [1, 7, 100, 999] {
        assert_eq!(keep_or_default(k), DEFAULT_KEEP);
    }
}

#[test]
fn prune_with_all_lists_nothing() {
    let http = Fake::default();
    assert_eq!(prune("en", &http, "T", "F1", 0).unwrap(), 0);
    assert!(http.seen().is_empty());
}

#[test]
fn delete_only_our_backups_in_our_folder() {
    let ours = || {
        let mut f = file("a1", "larp-backup-2026-01-02_030405.zip", true);
        f.parents = vec!["F1".into()];
        f
    };
    assert!(may_delete(&ours(), "a1", "F1"));
    assert!(!may_delete(&ours(), "a2", "F1"), "another id");
    assert!(!may_delete(&ours(), "a1", "F2"), "another folder");
    let mut f = ours();
    f.parents.clear();
    assert!(!may_delete(&f, "a1", "F1"), "no parent");
    let mut f = ours();
    f.name = "notes.zip".into();
    assert!(!may_delete(&f, "a1", "F1"), "not our name");
    let mut f = ours();
    f.app_properties.clear();
    assert!(!may_delete(&f, "a1", "F1"), "not made by the launcher");
    let mut f = ours();
    f.trashed = true;
    assert!(!may_delete(&f, "a1", "F1"), "trashed already");
    let mut f = ours();
    f.id = "../x".into();
    assert!(!may_delete(&f, "../x", "F1"), "bad id");

    // the real call: metadata, then the trash
    let meta = r#"{"id":"a1","name":"larp-backup-2026-01-02_030405.zip","parents":["F1"],"appProperties":{"larpLauncher":"backup"}}"#;
    let http = Fake::default().reply(200, meta).reply(200, r#"{"id":"a1"}"#);
    delete("en", &http, "T", "F1", "a1").unwrap();
    let seen = http.seen();
    assert_eq!(seen[0].method, "GET");
    assert!(seen[0].url.starts_with(&format!("{DRIVE_API}/files/a1?fields=")), "{}", seen[0].url);
    assert!(seen[0].url.contains("parents"), "{}", seen[0].url);
    assert_eq!((seen[1].method, seen[1].url.as_str()), ("PATCH", format!("{DRIVE_API}/files/a1?fields=id").as_str()));
    assert_eq!(seen[1].json.as_deref(), Some(r#"{"trashed":true}"#));
    // a file elsewhere is refused before any change
    let elsewhere =
        r#"{"id":"a1","name":"larp-backup-2026-01-02_030405.zip","parents":["OTHER"],"appProperties":{"larpLauncher":"backup"}}"#;
    let http = Fake::default().reply(200, elsewhere);
    assert_eq!(delete("en", &http, "T", "F1", "a1").unwrap_err(), tr("en", "err.gdrive_not_found"));
    assert_eq!(http.seen().len(), 1);
    // gone, or a bad id: nothing sent at all for the latter
    let http = Fake::default().reply(404, "{}");
    assert_eq!(delete("en", &http, "T", "F1", "a1").unwrap_err(), tr("en", "err.gdrive_not_found"));
    let http = Fake::default();
    assert!(delete("en", &http, "T", "F1", "a/1").is_err());
    assert!(delete("en", &http, "T", "F/1", "a1").is_err());
    assert!(http.seen().is_empty());
}

// ---------------------------------------------------------------- cache backups

impl Fake {
    fn reply_range(self, status: u16, range: Option<&str>) -> Self {
        self.replies.borrow_mut().push_back(Ok(Resp { status, body: Vec::new(), location: None, range: range.map(String::from) }));
        self
    }
}

fn header<'a>(s: &'a Seen, k: &str) -> Option<&'a str> {
    s.headers.iter().find(|(h, _)| *h == k).map(|(_, v)| v.as_str())
}

const SESSION: &str = "https://www.googleapis.com/upload/drive/v3/files?uploadType=resumable&upload_id=C1";
const KIB256: u64 = 256 * 1024;

/// What `chunked_upload` returns: the result, the progress reports and the pauses.
type ChunkedRun = (Result<DriveFile, String>, Vec<(u64, u64)>, Vec<u32>);

/// An upload of `len` bytes in 256 KiB chunks with `retries`, no waiting, and what it reported.
fn chunked_upload(http: &Fake, len: usize, retries: u32, cancel: bool) -> ChunkedRun {
    // a folder per call: tests with the same sizes run in parallel and must not share the file
    static RUN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = RUN.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let d = tmp(&format!("chunk-{len}-{retries}-{cancel}-{n}"));
    let zip = d.join("larp-cache-x.zip");
    let data: Vec<u8> = (0..len).map(|i| (i % 251) as u8).collect();
    std::fs::write(&zip, &data).unwrap();
    let seen = RefCell::new(Vec::new());
    let pauses = RefCell::new(Vec::new());
    let progress = |a: u64, b: u64| seen.borrow_mut().push((a, b));
    let pause = |n: u32| pauses.borrow_mut().push(n);
    let stop = AtomicBool::new(cancel);
    let meta = cache_metadata("larp-cache-x.zip", "F1", &CacheProps::default());
    let o = Chunked { chunk: KIB256, retries, progress: &progress, cancel: &stop, pause: &pause };
    let r = upload_chunked("en", http, "T", &meta, &zip, &o);
    let _ = std::fs::remove_dir_all(&d);
    (r, seen.into_inner(), pauses.into_inner())
}

#[test]
fn chunked_upload_sends_content_ranges_in_order() {
    let size = 600_000u64;
    let http = Fake::default()
        .reply_loc(200, SESSION)
        .reply_range(308, Some("bytes=0-262143"))
        .reply_range(308, Some("bytes=0-524287"))
        .reply(200, r#"{"id":"C9","name":"larp-cache-x.zip","size":"600000"}"#);
    let (r, progress, pauses) = chunked_upload(&http, size as usize, 3, false);
    assert_eq!(r.unwrap().id, "C9");
    assert!(pauses.is_empty());
    let seen = http.seen();
    assert_eq!(seen.len(), 4);
    assert!(seen[0].url.contains("uploadType=resumable"));
    assert!(seen[0].headers.contains(&("X-Upload-Content-Length", size.to_string())));
    let meta: serde_json::Value = serde_json::from_str(seen[0].json.as_deref().unwrap()).unwrap();
    assert_eq!(meta["appProperties"]["kind"], "cache");
    let ranges: Vec<&str> = seen[1..].iter().map(|s| header(s, "Content-Range").unwrap()).collect();
    assert_eq!(ranges, ["bytes 0-262143/600000", "bytes 262144-524287/600000", "bytes 524288-599999/600000"]);
    assert!(seen[1..].iter().all(|s| s.method == "PUT" && s.url == SESSION));
    // the chunks are the file's bytes
    let (_, last) = seen[3].bytes.clone().unwrap();
    assert_eq!(last.len(), 600_000 - 524_288);
    assert_eq!(last[0], (524_288 % 251) as u8);
    assert_eq!(progress, [(0, size), (262_144, size), (524_288, size), (size, size)]);
}

#[test]
fn chunked_upload_resumes_where_drive_stopped() {
    let size = 600_000u64;
    let http = Fake::default()
        .reply_loc(200, SESSION)
        .reply_range(308, Some("bytes=0-262143"))
        // the connection drops during the second chunk; Drive got part of it
        .fail("connection reset")
        .reply_range(308, Some("bytes=0-393215"))
        // a server error on the next one; Drive has nothing more
        .reply(503, r#"{"error":{"message":"backend"}}"#)
        .reply_range(308, Some("bytes=0-393215"))
        .reply(201, r#"{"id":"C9","name":"larp-cache-x.zip"}"#);
    let (r, _, pauses) = chunked_upload(&http, size as usize, 3, false);
    assert_eq!(r.unwrap().id, "C9");
    assert_eq!(pauses, [1, 1], "the count starts again once Drive got further");
    let all = http.seen();
    let ranges: Vec<&str> = all[1..].iter().map(|s| header(s, "Content-Range").unwrap()).collect();
    assert_eq!(
        ranges,
        [
            "bytes 0-262143/600000",
            "bytes 262144-524287/600000",
            "bytes */600000",
            "bytes 393216-599999/600000",
            "bytes */600000",
            "bytes 393216-599999/600000",
        ]
    );
    // the status query has no body
    assert_eq!(http.seen()[3].bytes.as_ref().map(|(_, b)| b.len()), Some(0));
}

#[test]
fn chunked_upload_gives_up_cancels_and_refuses() {
    // every try fails: after the retries it stops with the last error
    let http = Fake::default().reply_loc(200, SESSION).fail("down").fail("down").fail("down").fail("down").fail("down");
    let (r, _, pauses) = chunked_upload(&http, 1000, 2, false);
    assert!(r.unwrap_err().contains("down"));
    assert_eq!(pauses, [1, 2]);
    assert_eq!(http.seen().len(), 6, "start, then put, status, put, status, put");
    // the status query says it is complete after all
    let http = Fake::default().reply_loc(200, SESSION).fail("timeout").reply(200, r#"{"id":"C3","name":"n"}"#);
    assert_eq!(chunked_upload(&http, 1000, 2, false).0.unwrap().id, "C3");
    // a refusal (not transient) ends it at once
    let http = Fake::default().reply_loc(200, SESSION).reply(403, r#"{"error":{"message":"storageQuotaExceeded"}}"#);
    assert!(chunked_upload(&http, 1000, 5, false).0.unwrap_err().contains("storageQuotaExceeded"));
    assert_eq!(http.seen().len(), 2);
    // an expired session too
    let http = Fake::default().reply_loc(200, SESSION).fail("x").reply(404, "{}");
    assert!(chunked_upload(&http, 1000, 5, false).0.is_err());
    // cancel: the session is ended at Drive
    let http = Fake::default().reply_loc(200, SESSION).reply(204, "");
    assert_eq!(chunked_upload(&http, 1000, 5, true).0.unwrap_err(), tr("en", "err.cache_cancelled"));
    let seen = http.seen();
    assert_eq!((seen[1].method, seen[1].url.as_str()), ("DELETE", SESSION));
    // a session on a foreign host is refused
    let http = Fake::default().reply_loc(200, "https://evil.example/upload");
    assert!(chunked_upload(&http, 1000, 5, false).0.is_err());
    assert_eq!(http.seen().len(), 1);
}

#[test]
fn content_range_and_next_offset() {
    assert_eq!(content_range(0, 10, 100), "bytes 0-9/100");
    assert_eq!(content_range(90, 10, 100), "bytes 90-99/100");
    assert_eq!(content_range(0, 0, 100), "bytes */100");
    assert_eq!(next_offset(Some("bytes=0-33554431")), Some(33_554_432));
    assert_eq!(next_offset(None), Some(0));
    assert_eq!(next_offset(Some("garbage")), None);
    assert_eq!(CACHE_CHUNK % KIB256, 0);
}

#[test]
fn drive_size_gate() {
    const GB: u64 = 1_000_000_000;
    let limit = 2048 * 1024 * 1024;
    // small enough, quota unknown: only the limit counts
    let g = cache_gate(GB, limit, None);
    assert!(g.ok && g.reason.is_none() && g.free.is_none());
    // larger than the limit
    let g = cache_gate(9 * GB, limit, None);
    assert_eq!((g.ok, g.reason), (false, Some("too_big")));
    // within the limit, but Drive is nearly full
    let q = Quota { limit: Some(15 * GB), usage: 14 * GB };
    let g = cache_gate(GB + 1, limit, Some(&q));
    assert_eq!((g.ok, g.reason, g.free, g.total), (false, Some("no_space"), Some(GB), Some(15 * GB)));
    assert!(cache_gate(GB, limit, Some(&q)).ok);
    // unlimited storage
    assert!(cache_gate(GB, limit, Some(&Quota { limit: None, usage: 99 * GB })).ok);
    // the quota as about.get tells it (strings), or not at all
    assert_eq!(
        parse_quota(r#"{"storageQuota":{"limit":"16106127360","usage":"1000","usageInDrive":"10"}}"#),
        Some(Quota { limit: Some(16_106_127_360), usage: 1000 })
    );
    assert_eq!(parse_quota(r#"{"storageQuota":{"usage":"5"}}"#), Some(Quota { limit: None, usage: 5 }));
    assert_eq!(parse_quota("{}"), None);
    let http = Fake::default().reply(200, r#"{"storageQuota":{"limit":"100","usage":"40"}}"#);
    assert_eq!(quota(&http, "T"), Some(Quota { limit: Some(100), usage: 40 }));
    assert_eq!(http.seen()[0].url, format!("{DRIVE_API}/about?fields=storageQuota"));
    // a scope that does not allow it: skip the check
    assert_eq!(quota(&Fake::default().reply(403, r#"{"error":{"message":"Insufficient Permission"}}"#), "T"), None);
    assert_eq!(quota(&Fake::default().fail("offline"), "T"), None);
    // the limit setting
    assert_eq!(cache_limit_or_default(5120), 5120);
    assert_eq!(cache_limit_or_default(7), DEFAULT_CACHE_LIMIT_MB);
    assert_eq!(DriveState::default().cache_limit_mb, 2048);
    let s: DriveState = serde_json::from_str(r#"{"email":"a@b.c"}"#).unwrap();
    assert_eq!(s.cache_limit_mb, 2048);
}

#[test]
fn cache_backups_are_listed_apart_and_never_pruned() {
    let files: Vec<DriveFile> = serde_json::from_str(
        r#"[
        {"id":"s1","name":"larp-backup-2026-01-01_000000.zip","createdTime":"2026-01-01","appProperties":{"larpLauncher":"backup","kind":"auto"}},
        {"id":"s2","name":"larp-backup-2026-01-02_000000.zip","createdTime":"2026-01-02","appProperties":{"larpLauncher":"backup","kind":"auto"}},
        {"id":"c1","name":"larp-cache-GeForce-RTX-5080-576.80-v1.2.6-2026-01-03.zip","createdTime":"2026-01-03","size":"900","appProperties":{"larpLauncher":"backup","kind":"cache","gpu":"NVIDIA GeForce RTX 5080","driver":"576.80","larp":"v1.2.6"}},
        {"id":"c2","name":"larp-cache-old-2026-01-01.zip","createdTime":"2026-01-01","appProperties":{"larpLauncher":"backup","kind":"cache"}},
        {"id":"x1","name":"larp-cache-foreign.zip","appProperties":{}},
        {"id":"x2","name":"larp-cache-trashed.zip","trashed":true,"appProperties":{"larpLauncher":"backup","kind":"cache"}}
    ]"#,
    )
    .unwrap();
    let c = cache_backups(&files);
    assert_eq!(c.iter().map(|f| f.id.as_str()).collect::<Vec<_>>(), ["c1", "c2"], "newest first, only ours");
    let it = cache_item_of(&c[0]);
    assert_eq!(
        (it.gpu.as_deref(), it.driver.as_deref(), it.larp.as_deref(), it.size),
        (Some("NVIDIA GeForce RTX 5080"), Some("576.80"), Some("v1.2.6"), 900)
    );
    // the settings list and "Behalten" never see them
    assert!(our_backups(&files).iter().all(|f| f.id.starts_with('s')));
    assert!(to_prune(&files, 1).iter().all(|f| f.id.starts_with('s')));
    // metadata: kind=cache, properties cut to what Drive takes
    let long = "x".repeat(300);
    let m = cache_metadata("larp-cache-a.zip", "F1", &CacheProps { gpu: long, driver: "576.80".into(), larp: String::new() });
    assert_eq!(m["appProperties"]["kind"], "cache");
    assert_eq!(m["appProperties"]["larpLauncher"], "backup");
    assert_eq!(m["appProperties"]["gpu"].as_str().unwrap().len(), 124 - "gpu".len());
    assert!(m["appProperties"].get("larp").is_none());
    // delete: only a cache backup of ours in our folder
    let meta = r#"{"id":"c1","name":"larp-cache-a.zip","parents":["F1"],"appProperties":{"larpLauncher":"backup","kind":"cache"}}"#;
    let http = Fake::default().reply(200, meta).reply(200, r#"{"id":"c1"}"#);
    delete_cache("en", &http, "T", "F1", "c1").unwrap();
    assert_eq!(http.seen()[1].method, "PATCH");
    let settings = r#"{"id":"s1","name":"larp-backup-2026-01-01_000000.zip","parents":["F1"],"appProperties":{"larpLauncher":"backup"}}"#;
    let http = Fake::default().reply(200, settings);
    assert_eq!(delete_cache("en", &http, "T", "F1", "s1").unwrap_err(), tr("en", "err.gdrive_not_found"));
    // and the settings delete refuses a cache backup
    let http = Fake::default().reply(200, meta);
    assert_eq!(delete("en", &http, "T", "F1", "c1").unwrap_err(), tr("en", "err.gdrive_not_found"));
}

#[test]
fn the_two_engines_backups_never_mix() {
    let body = r#"{"files":[
        {"id":"larp","name":"larp-backup-2026-01-02_030405.zip","appProperties":{"larpLauncher":"backup"}},
        {"id":"lmb","name":"larp-more-better-backup-2026-01-03_030405.zip","appProperties":{"larpLauncher":"backup","kind":"lmb"}},
        {"id":"named","name":"larp-more-better-backup-2026-01-04_030405.zip"}]}"#;
    let ids = |l: Vec<DriveFile>| l.into_iter().map(|f| f.id).collect::<Vec<_>>();
    let files = parse_list(body).unwrap().0;
    assert_eq!(ids(our_backups(&files)), ["larp"]);
    assert!(cache_backups(&files).is_empty());
    let http = Fake::default().reply(200, body);
    assert_eq!(ids(list_lmb("en", &http, "T", "F1").unwrap()), ["lmb"]);
    // larp's own backup is not deleted from the other list
    let one = r#"{"id":"larp","name":"larp-backup-2026-01-02_030405.zip","parents":["F1"],"appProperties":{"larpLauncher":"backup"}}"#;
    let http = Fake::default().reply(200, one);
    assert!(delete_lmb("en", &http, "T", "F1", "larp").is_err());
    assert_eq!(http.seen().len(), 1, "only looked at");
}
