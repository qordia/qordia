//! What agents ask of models and MCP servers, over real connections.
#![cfg(test)]

use std::collections::BTreeMap;
use std::time::Duration;

use qordia_adapter_http::{HttpOutbound, Network};
use qordia_agents::{Method, OutsideRequest};
use qordia_core::Limit;
use qordia_runtime::{Outbound, OutboundError, OutboundId, OutboundReport, Reported};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, oneshot};
use tokio::time::timeout;
use url::Url;

const ID: OutboundId = OutboundId(7);

/// An adapter, and what it reports.
struct Gate {
    outbound: HttpOutbound,
    reports: mpsc::Receiver<OutboundReport>,
}

impl Gate {
    fn new() -> Self {
        let (sender, reports) = mpsc::channel(1);
        let network = Network::new(&[], &[]).unwrap();
        let tasks = tokio::runtime::Handle::current();
        let outbound = HttpOutbound::new(&network, tasks, sender).unwrap();
        Self { outbound, reports }
    }

    async fn next(&mut self) -> Reported {
        let report = timeout(Duration::from_secs(20), self.reports.recv()).await;
        let report = report.unwrap().unwrap();
        assert_eq!(report.id, ID);
        report.what
    }

    async fn began(&mut self) -> (u16, BTreeMap<String, String>) {
        match self.next().await {
            Reported::Began(status, headers) => (status, headers.into_iter().collect()),
            other => panic!("{other:?} is no start of a reply"),
        }
    }

    /// What has come of the reply since, or its end.
    async fn read(&mut self) -> Reported {
        self.outbound.more(ID);
        self.next().await
    }

    /// Why `request` has no reply.
    async fn refusal(
        &mut self,
        request: OutsideRequest,
        credential: &'static str,
    ) -> OutboundError {
        let credential = Some(("authorization".to_owned(), credential.into()));
        self.outbound.send(ID, request, credential);
        match self.next().await {
            Reported::Over(Err(error)) => error,
            other => panic!("{other:?} is no failure"),
        }
    }
}

fn request(url: Url) -> OutsideRequest {
    OutsideRequest {
        method: Method::Get,
        url,
        headers: BTreeMap::new(),
        body: Vec::new(),
    }
}

async fn loopback() -> (TcpListener, Url) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!(
        "http://{}/v1/messages?beta=true",
        listener.local_addr().unwrap()
    );
    (listener, Url::parse(&url).unwrap())
}

/// A server that reads one request's head and body, then has `answer` write to the connection. Gives
/// the request.
async fn server<F: Future<Output = ()> + Send>(
    answer: impl FnOnce(TcpStream) -> F + Send + 'static,
) -> (Url, oneshot::Receiver<String>) {
    let (listener, url) = loopback().await;
    let (got, request) = oneshot::channel();
    tokio::spawn(async move {
        let (mut connection, _) = listener.accept().await.unwrap();
        let mut bytes = vec![0; 4096];
        let read = connection.read(&mut bytes).await.unwrap();
        bytes.truncate(read);
        got.send(String::from_utf8(bytes).unwrap()).unwrap();
        answer(connection).await;
    });
    (url, request)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_goes_out_signed_and_its_reply_comes_in_parts() {
    let (go_on, wait) = oneshot::channel();
    let (url, got) = server(|mut connection| async move {
        let head =
            "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n";
        connection.write_all(head.as_bytes()).await.unwrap();
        connection.write_all(b"data: 1\n\n").await.unwrap();
        wait.await.unwrap();
        connection.write_all(b"data: 2\n\n").await.unwrap();
    })
    .await;
    let mut gate = Gate::new();
    let headers = [("content-type", "application/json"), ("x-app", "cli")];
    let headers = headers.map(|(name, value)| (name.to_owned(), value.to_owned()));
    let post = OutsideRequest {
        method: Method::Post,
        headers: headers.into(),
        body: b"{\"model\":\"m\"}".to_vec(),
        ..request(url)
    };
    let key = Some(("x-api-key".to_owned(), "k-1".into()));
    gate.outbound.send(ID, post, key);

    let (status, headers) = gate.began().await;
    assert_eq!(
        (status, headers["content-type"].as_str()),
        (200, "text/event-stream")
    );
    let got = got.await.unwrap();
    assert!(
        got.starts_with("POST /v1/messages?beta=true HTTP/1.1\r\n"),
        "{got}"
    );
    for line in [
        "content-type: application/json",
        "x-app: cli",
        "x-api-key: k-1",
        "accept-encoding: identity",
        "content-length: 13",
    ] {
        assert!(got.contains(&format!("\r\n{line}\r\n")), "{line} in {got}");
    }
    assert!(got.contains("\r\nuser-agent: Qordia/"), "{got}");
    assert!(got.ends_with("\r\n\r\n{\"model\":\"m\"}"), "{got}");

    assert_eq!(gate.read().await, Reported::Part(b"data: 1\n\n".to_vec()));
    go_on.send(()).unwrap();
    assert_eq!(gate.read().await, Reported::Part(b"data: 2\n\n".to_vec()));
    assert_eq!(gate.read().await, Reported::Over(Ok(())));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_redirect_is_not_followed() {
    let (url, _got) = server(|mut connection| async move {
        let head = "HTTP/1.1 307 Temporary Redirect\r\nlocation: https://elsewhere.example/\r\ncontent-length: 0\r\n\r\n";
        connection.write_all(head.as_bytes()).await.unwrap();
    })
    .await;
    let mut gate = Gate::new();
    gate.outbound.send(ID, request(url), None);
    let (status, headers) = gate.began().await;
    assert_eq!(
        (status, headers["location"].as_str()),
        (307, "https://elsewhere.example/")
    );
    assert_eq!(gate.read().await, Reported::Over(Ok(())));
}

/// Sends a reply that would be 1 GiB, and tells when the connection is `full` and when it is `gone`.
async fn flood(mut connection: TcpStream, full: oneshot::Sender<()>, gone: oneshot::Sender<()>) {
    let head = "HTTP/1.1 200 OK\r\nconnection: close\r\n\r\n";
    connection.write_all(head.as_bytes()).await.unwrap();
    let (chunk, mut full) = (vec![b'x'; 1024 * 1024], Some(full));
    for _ in 0..1024 {
        let sent = timeout(Duration::from_millis(500), connection.write(&chunk)).await;
        if sent.is_err() {
            let _told = full.take().map(|full| full.send(()));
        } else if sent.is_ok_and(|sent| sent.is_err()) {
            return gone.send(()).unwrap();
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_reply_is_read_only_as_fast_as_its_caller_asks_and_no_more_once_it_ends() {
    let (full, is_full) = oneshot::channel();
    let (gone, is_gone) = oneshot::channel();
    let (url, _got) = server(|connection| flood(connection, full, gone)).await;
    let mut gate = Gate::new();
    gate.outbound.send(ID, request(url), None);
    assert_eq!(gate.began().await.0, 200);
    is_full.await.unwrap();
    for _ in 0..40 {
        let Reported::Part(part) = gate.read().await else {
            panic!("the reply goes on");
        };
        assert!(!part.is_empty() && Limit::GatewayPartBytes.check(part.len()).is_ok());
    }
    gate.outbound.end(ID);
    is_gone.await.unwrap();
    gate.outbound.more(ID);
    assert!(
        gate.reports.try_recv().is_err(),
        "one that ended says nothing"
    );
}

/// What came while nobody asked comes in one part, before the error that ended the reply.
#[tokio::test(flavor = "multi_thread")]
async fn a_reply_that_breaks_off_gives_what_came_first() {
    let (url, _got) = server(|mut connection| async move {
        let head = "HTTP/1.1 200 OK\r\ncontent-length: 100\r\n\r\n";
        connection.write_all(head.as_bytes()).await.unwrap();
        for _ in 0..3 {
            connection.write_all(b"data: 1\n\n").await.unwrap();
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await;
    let mut gate = Gate::new();
    gate.outbound.send(ID, request(url), None);
    assert_eq!(gate.began().await.0, 200);
    tokio::time::sleep(Duration::from_millis(500)).await;
    let all = b"data: 1\n\n".repeat(3);
    assert_eq!(gate.read().await, Reported::Part(all));
    let Reported::Over(Err(OutboundError::Failed(_))) = gate.read().await else {
        panic!("the reply is not whole");
    };
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_that_cannot_go_out_says_why_without_what_signs_in() {
    let mut gate = Gate::new();
    let (listener, mut nobody) = loopback().await;
    drop(listener);
    nobody.set_query(Some("key=secret"));
    let unreachable = gate.refusal(request(nobody.clone()), "Bearer x").await;
    assert!(
        matches!(&unreachable, OutboundError::Failed(why) if !why.contains("secret")),
        "{unreachable}"
    );
    let unusable = gate.refusal(request(nobody), "Bearer sec\nret").await;
    assert_eq!(unusable, OutboundError::Credential);
}
