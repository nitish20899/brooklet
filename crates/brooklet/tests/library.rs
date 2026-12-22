//! The library as another program uses it (the desktop app does): started on a port, given a desktop
//! to ask for things, and stopped. Everything here stays on this computer, in a folder of its own.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use brooklet::{Desktop, Options};
use serde_json::{Value, json};

/// Stands in for the window around the page: it notes what it was asked to do.
#[derive(Default)]
struct Shell {
    opened: Mutex<Vec<String>>,
    saved: Mutex<Vec<(String, Vec<u8>)>>,
    forward: Mutex<usize>,
}

impl Desktop for Shell {
    fn open_url(&self, url: &str) -> Result<(), String> {
        self.opened.lock().unwrap().push(url.to_string());
        Ok(())
    }

    fn save_file(&self, suggested_name: &str, contents: &[u8]) -> Result<Option<PathBuf>, String> {
        match suggested_name {
            "closed.txt" => Ok(None), // the person closed the window without saving
            "full.txt" => Err("The disk is full.".to_string()),
            name => {
                self.saved
                    .lock()
                    .unwrap()
                    .push((name.to_string(), contents.to_vec()));
                Ok(Some(PathBuf::from("/a/private/folder").join(name)))
            }
        }
    }

    fn come_forward(&self) {
        *self.forward.lock().unwrap() += 1;
    }
}

/// Stands in for Plaid, for connecting a bank: hands out a page, says at once that the person is done
/// there without connecting anything, and keeps what it was asked.
fn plaid(listener: std::net::TcpListener, asked: Arc<Mutex<Vec<Value>>>) {
    listener.set_nonblocking(true).unwrap();
    let listener = tokio::net::TcpListener::from_std(listener).unwrap();
    let router = axum::Router::new()
        .route(
            "/link/token/create",
            axum::routing::post(move |body: String| async move {
                asked
                    .lock()
                    .unwrap()
                    .push(serde_json::from_str(&body).unwrap());
                r#"{"link_token":"link-test","hosted_link_url":"https://plaid.test/hl/link-test"}"#
            }),
        )
        .route(
            "/link/token/get",
            axum::routing::post(|| async {
                r#"{"link_sessions":[{"finished_at":"2026-12-20T10:01:00Z"}]}"#
            }),
        );
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
}

struct Page {
    http: reqwest::Client,
    url: String,
}

impl Page {
    async fn get(&self, path: &str) -> (u16, Value) {
        let r = self
            .http
            .get(format!("{}{path}", self.url))
            .send()
            .await
            .unwrap();
        (r.status().as_u16(), r.json().await.unwrap())
    }

    async fn post(&self, path: &str, body: Value) -> (u16, Value) {
        let r = self
            .http
            .post(format!("{}{path}", self.url))
            .header("X-Requested-With", "local-app")
            .json(&body)
            .send()
            .await
            .unwrap();
        (r.status().as_u16(), r.json().await.unwrap())
    }
}

#[test]
fn the_library_starts_answers_for_a_desktop_and_stops() {
    // Nothing outside this test is reached: no bank, no command-line tool of Plaid's or of an AI provider's.
    let stand_in = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let plaid_url = format!("http://{}", stand_in.local_addr().unwrap());
    // SAFETY: this is the only test in this program and it has started nothing yet, so no other thread
    // can be reading or writing the environment at the same time.
    unsafe {
        for (name, value) in [
            ("PLAID_CLI", "off"),
            ("AI_CLI", "off"),
            ("PLAID_BASE_URL", plaid_url.as_str()),
            ("PLAID_CLIENT_ID", ""),
            ("PLAID_SECRET", ""),
        ] {
            std::env::set_var(name, value);
        }
    }
    let dir = std::env::temp_dir().join(format!("brooklet-library-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let http = reqwest::Client::builder().no_proxy().build().unwrap();
        let shell = Arc::new(Shell::default());
        let first = brooklet::start(Options {
            port: 0,
            or_any_port: false,
            data_dir: dir.join("one").join("..").join("data"),
            desktop: Some(shell.clone()),
        })
        .await
        .unwrap();
        assert_ne!(first.port, 0);
        assert_eq!(first.url, format!("http://127.0.0.1:{}", first.port));
        assert_eq!(
            first.data_dir,
            dir.join("data"),
            "the folder comes back as a full, tidy path"
        );
        let page = Page {
            http: http.clone(),
            url: first.url.clone(),
        };

        // The page is served, with the headers every answer carries, and it is told it runs in the desktop app.
        let home = http.get(&first.url).send().await.unwrap();
        assert_eq!(home.status().as_u16(), 200);
        assert_eq!(home.headers()["content-type"], "text/html; charset=utf-8");
        assert_eq!(home.headers()["cache-control"], "no-store");
        assert!(
            home.headers()["content-security-policy"]
                .to_str()
                .unwrap()
                .starts_with("default-src 'self'; script-src 'self';")
        );
        assert!(home.text().await.unwrap().contains("<title>"));
        let (status, data) = page.get("/api/data").await;
        assert_eq!(
            (status, &data["app"]),
            (
                200,
                &json!({ "name": brooklet::NAME, "version": brooklet::VERSION, "desktop": true })
            )
        );
        assert_eq!(data["mode"], "empty");
        let (_, settings) = page.get("/api/settings").await;
        assert_eq!(settings["app"]["desktop"], true);
        assert_eq!(
            settings["app"]["dataDir"],
            dir.join("data").to_string_lossy().as_ref()
        );

        // A link is handed to the desktop only when it is a plain web address.
        assert_eq!(
            page.post(
                "/api/desktop/open",
                json!({ "url": "https://example.com/a?b=1#c" })
            )
            .await,
            (200, json!({ "opened": true }))
        );
        assert_eq!(
            page.post(
                "/api/desktop/open",
                json!({ "url": "http://127.0.0.1:4491/hosted" })
            )
            .await
            .0,
            200
        );
        for bad in [
            json!("javascript:alert(1)"),
            json!("file:///etc/hosts"),
            json!("https://someone:secret@example.com/"),
            json!("ftp://example.com/"),
            json!("example.com"),
            json!(""),
            json!(5),
            Value::Null,
        ] {
            assert_eq!(
                page.post("/api/desktop/open", json!({ "url": bad })).await,
                (
                    400,
                    json!({ "error": "That address cannot be opened.", "code": null })
                ),
                "{bad}"
            );
        }
        assert_eq!(
            *shell.opened.lock().unwrap(),
            [
                "https://example.com/a?b=1#c",
                "http://127.0.0.1:4491/hosted"
            ]
        );

        // A file is saved through the desktop, under a plain name; the answer never says where it went.
        assert_eq!(
            page.post(
                "/api/desktop/save",
                json!({ "name": "../../backups/brooklet.json", "text": "{\"a\":1}\n" })
            )
            .await,
            (200, json!({ "saved": true }))
        );
        assert_eq!(
            page.post("/api/desktop/save", json!({ "text": "a,b\n" }))
                .await,
            (200, json!({ "saved": true }))
        );
        assert_eq!(
            page.post(
                "/api/desktop/save",
                json!({ "name": "closed.txt", "text": "x" })
            )
            .await,
            (200, json!({ "saved": false }))
        );
        assert_eq!(
            page.post(
                "/api/desktop/save",
                json!({ "name": "full.txt", "text": "x" })
            )
            .await,
            (
                500,
                json!({ "error": "The disk is full.", "code": "DESKTOP" })
            )
        );
        assert_eq!(
            page.post("/api/desktop/save", json!({ "name": "x.txt" }))
                .await
                .0,
            400
        );
        assert_eq!(
            *shell.saved.lock().unwrap(),
            [
                (
                    "....backupsbrooklet.json".to_string(),
                    b"{\"a\":1}\n".to_vec()
                ),
                ("brooklet.txt".to_string(), b"a,b\n".to_vec())
            ]
        );

        // Still only for this page: without the page's own header nothing is done.
        let stranger = http
            .post(format!("{}/api/desktop/open", first.url))
            .json(&json!({ "url": "https://example.com/" }))
            .send()
            .await
            .unwrap();
        assert_eq!(stranger.status().as_u16(), 403);
        assert_eq!(shell.opened.lock().unwrap().len(), 2);

        // Connecting a bank: Plaid is told to send the person back here, and the window comes to the front
        // when it does. Once for each attempt, and only for an attempt that was started here.
        let asked = Arc::new(Mutex::new(Vec::new()));
        plaid(stand_in, asked.clone());
        let keys = json!({ "plaid": { "env": "sandbox", "countries": ["US"], "clientId": "test-client-id", "secret": "test-secret" } });
        assert_eq!(page.post("/api/settings", keys).await.0, 200);
        let (status, begun) = page.post("/api/link/start", json!({})).await;
        assert_eq!(status, 200, "{begun}");
        let id = begun["id"].as_str().unwrap().to_string();
        let back = format!("{}/linked.html?id={id}&in=app", first.url);
        assert_eq!(
            asked.lock().unwrap()[0]["hosted_link"],
            json!({ "completion_redirect_uri": back })
        );
        let forward = || *shell.forward.lock().unwrap();
        for stranger in ["/linked.html", "/linked.html?id=nope&in=app"] {
            let r = http.get(format!("{}{stranger}", first.url)).send().await;
            assert_eq!(r.unwrap().status().as_u16(), 200);
        }
        assert_eq!(forward(), 0);
        for _ in 0..2 {
            assert_eq!(http.get(&back).send().await.unwrap().status().as_u16(), 200);
        }
        assert_eq!(forward(), 1);
        let check = json!({ "id": id });
        assert_eq!(
            page.post("/api/link/check", check.clone()).await.1,
            json!({ "done": false, "finished": true })
        );
        assert_eq!(forward(), 1, "already in front: not pulled there again");
        assert_eq!(
            page.post("/api/link/check", check).await.1,
            json!({ "done": true, "cancelled": true })
        );
        // Should Plaid not send the person back, its word that they are done brings the window forward.
        let (_, begun) = page.post("/api/link/start", json!({})).await;
        page.post("/api/link/check", json!({ "id": begun["id"] }))
            .await;
        assert_eq!(forward(), 2);

        // A port that is taken is an error, unless any free port will do.
        let taken = brooklet::start(Options {
            port: first.port,
            or_any_port: false,
            data_dir: dir.join("other"),
            desktop: None,
        })
        .await;
        assert_eq!(
            taken.err().map(|e| e.kind()),
            Some(std::io::ErrorKind::AddrInUse)
        );
        let second = brooklet::start(Options {
            port: first.port,
            or_any_port: true,
            data_dir: dir.join("other"),
            desktop: None,
        })
        .await
        .unwrap();
        assert!(second.port != 0 && second.port != first.port);
        let plain = Page {
            http: http.clone(),
            url: second.url.clone(),
        };
        assert_eq!(plain.get("/api/data").await.1["app"]["desktop"], false);
        for route in ["/api/desktop/open", "/api/desktop/save"] {
            assert_eq!(
                plain
                    .post(
                        route,
                        json!({ "url": "https://example.com/", "name": "x.csv", "text": "a,b" })
                    )
                    .await,
                (
                    404,
                    json!({ "error": "Only the desktop app can do that.", "code": "NOT_DESKTOP" })
                )
            );
        }
        second.stop().await;

        // Once stopped, nothing answers there, and the port can be used again.
        let port = first.port;
        first.stop().await;
        assert!(
            http.get(format!("http://127.0.0.1:{port}/api/data"))
                .send()
                .await
                .is_err()
        );
        let again = brooklet::start(Options {
            port,
            or_any_port: false,
            data_dir: dir.join("data"),
            desktop: None,
        })
        .await
        .unwrap();
        assert_eq!(again.port, port);
        again.stop().await;
    });
    let _ = std::fs::remove_dir_all(&dir);
}
