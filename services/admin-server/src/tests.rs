//! Requests as a desk, a directory's reader, an admin and a desk's runtime send them.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write as _;
use std::sync::Arc;
use std::time::{Duration, Instant};

use flate2::Compression;
use flate2::write::GzEncoder;
use qordia_adapter_http::fakes::{ISSUER, MADE, signed};
use qordia_adapter_http::{Network, Readings, metrics_exporter};
use qordia_audit::fakes::{MemoryFleet, heartbeat};
use qordia_audit::{Attribute, Fleet, Installation, Measure, Metric, ROUND};
use qordia_auth::SecretStore;
use qordia_auth::fakes::MemorySecrets;
use qordia_core::fakes::FakeClock;
use qordia_core::{Clock, Limit};
use qordia_policy::fakes::Signer;
use qordia_policy::{TelemetryMode, TelemetryPolicy};
use reqwest::{Client, StatusCode};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use crate::api::{Heartbeats, Service, router};
use crate::desks::Desks;

/// Where the desks load from, by their manifests' signatures.
const PLACE: &str = "https://desks.acme.example/desks/";

/// What desks send heartbeats with.
const INGEST: &str = "for-telemetry";

/// The manifest of a desk whose users sign in at `issuer`, with an app for everyone and one for a
/// role.
fn manifest(issuer: &str) -> String {
    let app = |id: &str, rest: Value| {
        let mut app = json!({
            "appId": id,
            "title": id,
            "type": "web",
            "details": { "url": format!("apps/{id}/") },
        });
        app.as_object_mut()
            .unwrap()
            .extend(rest.as_object().unwrap().clone());
        app
    };
    let icons = json!([{ "src": "apps/chart.png" }]);
    let price = json!({ "description": "Gives a price.", "risk": "read" });
    let price = json!({ "GetPrice": { "contexts": ["fdc3.instrument"], "agent": price } });
    let price = json!({ "intents": { "listensFor": price } });
    let manifest = json!({
        "$schema": "https://qordia.app/schemas/platform-manifest.v1.json",
        "platform": { "id": "trading", "name": "Trading" },
        "auth": {
            "issuer": issuer,
            "clientId": "desk",
            "roles": {
                "grants": { "risk": ["g-traders"], "desk-team": ["g-desk-team"] },
                "admins": ["desk-team"],
            },
        },
        "apps": [
            app("chart", json!({ "icons": icons, "window": { "width": 800 }, "interop": price })),
            app("limits", json!({ "roles": ["risk"] })),
        ],
    });
    manifest.to_string()
}

/// The service, its desks and those who send it requests.
struct Running {
    url: String,
    client: Client,
    tokens: BTreeMap<String, String>,
    fleet: Arc<MemoryFleet>,
    desks: TempDir,
}

impl Running {
    /// The service with the desk `trading`.
    #[expect(clippy::disallowed_methods, reason = "a client of the tests alone")]
    async fn start() -> Self {
        let desks = TempDir::new().unwrap();
        let signer = Signer::new("acme-2026", 5).unwrap();
        let clock: Arc<dyn Clock> = Arc::new(FakeClock::new(MADE));
        let (access, tokens) = signed(Arc::clone(&clock)).unwrap();
        let fleet = Arc::new(MemoryFleet::default());
        let url = "https://desks.acme.example".parse().unwrap();
        let keys = format!("\n{}\n", signer.public_key());
        let service = router(Service {
            desks: Desks::new(desks.path().to_owned(), &url, &keys).unwrap(),
            access: Arc::new(access),
            clock,
            fleet: Some(Heartbeats {
                store: Arc::clone(&fleet) as Arc<dyn Fleet>,
                token: INGEST.to_owned(),
            }),
        });
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async { axum::serve(listener, service).await });
        let running = Self {
            url,
            client: Client::new(),
            tokens,
            fleet,
            desks,
        };
        running.desk("trading", &manifest(ISSUER), &signer);
        running
    }

    /// Puts a desk in the folder `name`, signed by `signer`.
    fn desk(&self, name: &str, manifest: &str, signer: &Signer) {
        self.file(&format!("{name}/qordia.json"), manifest.as_bytes());
        let jws = signer.sign(manifest.as_bytes(), PLACE);
        self.file(&format!("{name}/qordia.json.jws"), &jws);
    }

    fn file(&self, path: &str, bytes: &[u8]) {
        let file = self.desks.path().join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, bytes).unwrap();
    }

    /// What it answers to a `GET` of `path`, with the token of `user` if there is one.
    async fn get(&self, path: &str, user: Option<&str>) -> (StatusCode, String) {
        let mut request = self.client.get(format!("{}{path}", self.url));
        if let Some(user) = user {
            request = request.bearer_auth(&self.tokens[user]);
        }
        let answer = request.send().await.unwrap();
        (answer.status(), answer.text().await.unwrap())
    }

    /// What it answers to a `GET` of `path` as it is spelled, which a client would tidy.
    async fn ask(&self, path: &str) -> String {
        let address = self.url.strip_prefix("http://").unwrap();
        let mut stream = TcpStream::connect(address).await.unwrap();
        let request =
            format!("GET {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n");
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).await.unwrap();
        answer
    }

    /// What [`Self::get`] answers, when that is JSON.
    async fn json(&self, path: &str, user: Option<&str>) -> Value {
        let (status, body) = self.get(path, user).await;
        assert_eq!(status, StatusCode::OK, "{path}: {body}");
        serde_json::from_str(&body).unwrap()
    }

    /// The ids of the apps that `user` finds in the directory of the desk `name`.
    async fn apps(&self, name: &str, user: Option<&str>) -> Vec<String> {
        let found = self.json(&format!("/desks/{name}/v2/apps"), user).await;
        let apps = found["applications"].as_array().unwrap().iter();
        apps.map(|app| app["appId"].as_str().unwrap().to_owned())
            .collect()
    }
}

#[tokio::test]
async fn a_signed_desk_is_served_with_its_files() {
    let service = Running::start().await;
    service.file("trading/modules/dock 1.tgz", b"a module");
    let found = service.get("/desks/trading/qordia.json", None).await;
    assert_eq!(found, (StatusCode::OK, manifest(ISSUER)));
    let path = "/desks/trading/modules/dock%201.tgz";
    let found = service.get(path, None).await;
    assert_eq!(found, (StatusCode::OK, "a module".to_owned()));
    let jws = service.get("/desks/trading/qordia.json.jws", None).await;
    assert_eq!(jws.0, StatusCode::OK);
    service.file("trading/apps/chart/index.html", b"a page");
    let found = service.get("/desks/trading/apps/chart/", None).await;
    assert_eq!(found, (StatusCode::OK, "a page".to_owned()));
}

#[tokio::test]
async fn a_desk_that_it_did_not_sign_is_not_served() {
    let service = Running::start().await;
    let changed = manifest(ISSUER).replace("\"Trading\"", "\"Treading\"");
    service.file("trading/qordia.json", changed.as_bytes());
    service.desk(
        "theirs",
        &manifest(ISSUER),
        &Signer::new("acme-2026", 6).unwrap(),
    );
    service.file("unsigned/qordia.json", manifest(ISSUER).as_bytes());
    for desk in ["trading", "theirs", "unsigned"] {
        for path in ["qordia.json", "v2/apps", "v1/fleet"] {
            let path = format!("/desks/{desk}/{path}");
            let (status, body) = service.get(&path, Some("admin")).await;
            assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{path}");
            assert!(body.contains("the service has a problem"), "{body}");
        }
    }
}

#[tokio::test]
async fn nothing_outside_a_desk_and_nothing_hidden_is_served() {
    let service = Running::start().await;
    service.file("secret.txt", b"secret");
    service.file("trading/.git/config", b"secret");
    service.file("trading/apps/page.html", b"a page");
    for path in [
        "/desks/trading/none.json",
        "/desks/trading/apps",
        "/desks/trading/apps/",
        "/desks/trading/.git/config",
        "/desks/trading/GIT~1/config",
        "/desks/trading/%2Egit/config",
        "/desks/trading/%2E%2E/secret.txt",
        "/desks/trading/..%2Fsecret.txt",
        "/desks/trading/..%5Csecret.txt",
        "/desks/trading/qordia.json%3A%3A$DATA",
        "/desks/%2E/trading/qordia.json",
        "/desks/none/qordia.json",
        "/desks/secret.txt/v2/apps",
    ] {
        let answer = service.ask(path).await;
        assert!(answer.starts_with("HTTP/1.1 404 "), "{path}: {answer}");
    }
}

#[tokio::test]
async fn the_directory_has_the_apps_for_a_users_roles() {
    let service = Running::start().await;
    assert_eq!(service.apps("trading", None).await, ["chart"]);
    assert_eq!(service.apps("trading", Some("alice")).await, ["chart"]);
    let theirs = service.apps("trading", Some("trader")).await;
    assert_eq!(theirs, ["chart", "limits"]);

    let path = "/desks/trading/v2/apps/limits";
    let hidden = service.get(path, Some("alice")).await;
    let none = service.get("/desks/trading/v2/apps/none", Some("alice"));
    assert_eq!(hidden.0, StatusCode::NOT_FOUND);
    assert_eq!(hidden, none.await, "as an app that is not there");
    let limits = service.json(path, Some("trader")).await;
    assert_eq!(limits["title"], "limits");

    for wrong in ["other audience", "other issuer"] {
        let refused = service.get("/desks/trading/v2/apps", Some(wrong)).await;
        assert_eq!(refused.0, StatusCode::UNAUTHORIZED, "{wrong}");
    }
}

#[tokio::test]
async fn the_directory_says_what_fdc3_knows_of_an_app() {
    let service = Running::start().await;
    let chart = service.json("/desks/trading/v2/apps/chart", None).await;
    let known = json!({
        "appId": "chart",
        "title": "chart",
        "type": "web",
        "details": { "url": format!("{PLACE}trading/apps/chart/") },
        "icons": [{ "src": format!("{PLACE}trading/apps/chart.png") }],
        "interop": {
            "intents": { "listensFor": { "GetPrice": { "contexts": ["fdc3.instrument"] } } },
        },
    });
    assert_eq!(chart, known);
}

#[tokio::test]
async fn users_of_another_provider_have_no_roles() {
    let service = Running::start().await;
    let signer = Signer::new("acme-2026", 5).unwrap();
    let elsewhere = manifest("https://login.other.example");
    service.desk("sales", &elsewhere, &signer);
    assert_eq!(service.apps("sales", Some("trader")).await, ["chart"]);
    let fleet = service.get("/desks/sales/v1/fleet", Some("admin")).await;
    assert_eq!(fleet.0, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn admins_see_what_the_installations_run() {
    let service = Running::start().await;
    let installation = |id: u8, version| Installation {
        desk: "trading.https.desks.acme.example-3a443".to_owned(),
        id: format!("{id:032x}"),
        runs: heartbeat(version),
    };
    let hour = Duration::from_hours(1);
    let before = |time| MADE.saturating_sub(time);
    let month = 30 * 24 * hour;
    let keep = |heard: &[Installation], at| service.fleet.keep(heard, at).unwrap();
    keep(&[installation(1, "0.3.0")], before(month + hour));
    keep(&[installation(2, "0.4.0")], before(hour));
    keep(&[installation(3, "0.4.0")], MADE);

    let path = "/desks/trading/v1/fleet";
    let report = service.json(path, Some("admin")).await;
    let groups = json!([{
        "version": "0.4.0",
        "webview": "143.0.3650.75",
        "channel": "stable",
        "ring": "pilot",
        "installations": 2,
        "running": 1,
    }]);
    let desk = "trading.https.desks.acme.example-3a443";
    assert_eq!(report, json!({ "desk": desk, "groups": groups }));
    assert_eq!(service.get(path, None).await.0, StatusCode::UNAUTHORIZED);
    let alice = service.get(path, Some("alice")).await;
    assert_eq!(alice.0, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn only_metrics_with_the_token_are_taken() {
    let service = Running::start().await;
    let post = async |token: &str, encoding: &str, body: Vec<u8>| {
        let request = service.client.post(format!("{}/v1/metrics", service.url));
        let request = request.header("content-encoding", encoding);
        let answer = request.bearer_auth(token).body(body).send().await;
        answer.unwrap().status()
    };
    // A field that metrics do not have, of 3 MiB.
    let mut large = vec![0x7a, 0x80, 0x80, 0xc0, 0x01];
    large.resize(5 + (3 << 20), b' ');
    let mut gzip = GzEncoder::new(Vec::new(), Compression::fast());
    gzip.write_all(&large).unwrap();
    let gzip = gzip.finish().unwrap();
    let too_large = vec![0; Limit::MetricsBytes.max() + 1];
    for (token, encoding, body, status) in [
        ("a guess", "identity", Vec::new(), StatusCode::UNAUTHORIZED),
        (INGEST, "identity", Vec::new(), StatusCode::OK),
        (INGEST, "identity", large, StatusCode::OK),
        (INGEST, "gzip", gzip.clone(), StatusCode::OK),
        (INGEST, "identity", gzip, StatusCode::BAD_REQUEST),
        (INGEST, "identity", too_large, StatusCode::PAYLOAD_TOO_LARGE),
    ] {
        let size = body.len();
        assert_eq!(post(token, encoding, body).await, status, "{size}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn it_hears_the_heartbeats_that_desks_send() {
    let service = Running::start().await;
    let secrets = Arc::new(MemorySecrets::default());
    let entry = format!("endpoint:{}", service.url);
    secrets.save(&entry, &INGEST.into()).unwrap();
    let secrets: Arc<dyn SecretStore> = secrets;
    let policy = TelemetryPolicy {
        mode: TelemetryMode::Metrics,
        endpoint: service.url.parse().unwrap(),
    };
    let of = |at| {
        let of = Attribute::queue("saves");
        vec![Metric::count(Measure::Queued, 2, at, of)]
    };
    let readings = Readings {
        desk: "trading".to_owned(),
        installation: Some(format!("{:032x}", 1)),
        heartbeat: heartbeat("0.4.0"),
        sample: Box::new(of),
        clock: Arc::new(FakeClock::new(MADE)),
        every: ROUND,
    };
    let network = Network::new(&[], &[]).unwrap();
    let exporting = metrics_exporter(&policy, &network, Some(&secrets), readings).unwrap();
    let heard = || service.fleet.groups("trading", MADE, MADE).unwrap();
    let started = Instant::now();
    while heard().is_empty() {
        assert!(started.elapsed() < Duration::from_secs(10), "not heard");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    drop(exporting);
    let [group] = &heard()[..] else {
        panic!("{:?}", heard());
    };
    assert_eq!((&*group.version, group.installations), ("0.4.0", 1));
}
