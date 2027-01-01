//! The bridge over a real loopback WebSocket, with a fake desk: who may join, and what goes each
//! way once a program has.
#![cfg(test)]

mod fake;
#[cfg(windows)]
#[path = "../support/mod.rs"]
mod support;

use futures_util::SinkExt as _;
#[cfg(windows)]
use qordia_core::AppId;
use qordia_core::{ErrorCode, InstanceId, Limit};
#[cfg(windows)]
use qordia_manifest::{Native, NativePath, Takes};
#[cfg(windows)]
use qordia_runtime::{Became, News, Processes as _};
use qordia_runtime::{Bridge as _, Event, EventSink as _};
use serde_json::{Value, json};
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;
use tokio_tungstenite::tungstenite::{Error, Message};

use fake::{
    Bridge, bridge, call, closed, connect, connect_at, error, greeted, heard_at_least, hello, next,
    text,
};

#[tokio::test]
async fn a_program_with_its_apps_secret_joins_and_talks_to_the_desk_both_ways() {
    let bridge = bridge();
    assert_eq!(bridge.file.url, bridge.server.url());
    assert_eq!(bridge.file.pid, u64::from(std::process::id()));
    let (mut client, welcome) = greeted(&bridge, bridge.secret("prices")).await;
    assert_eq!(welcome["type"], "WSCPDesktopAgentConnect");
    assert_eq!(welcome["meta"]["connectionAttemptUuid"], "a1");
    let me = &welcome["payload"]["implementationMetadata"]["appMetadata"];
    assert_eq!(
        (me["appId"].as_str(), me["instanceId"].as_str()),
        (Some("prices"), Some("p1"))
    );
    for n in 1..=3 {
        let message = json!({ "type": "broadcastRequest", "meta": { "n": n }, "payload": {} });
        client.send(text(&message)).await.unwrap();
    }
    client.send(call("c1", "get_user")).await.unwrap();
    let answer = next(&mut client).await;
    assert_eq!(answer["type"], "qordiaCallResponse");
    assert_eq!(answer["meta"]["requestUuid"], "c1");
    assert_eq!(answer["payload"]["result"], Value::Null);
    let heard = heard_at_least(&bridge.desk, 5).await;
    assert_eq!(heard[0], "join prices");
    let posted: Vec<&str> = heard[1..4].iter().map(|h| &h[..8]).collect();
    assert_eq!(posted, ["post p1 "; 3]);
    assert!(
        heard[1].contains(r#""n":1"#) && heard[3].contains(r#""n":3"#),
        "in order"
    );
    assert_eq!(heard[4], "call p1 get_user");
    client
        .send(text(&json!({ "type": "WSCPGoodbye", "meta": {} })))
        .await
        .unwrap();
    assert_eq!(heard_at_least(&bridge.desk, 6).await[5], "left p1");
}

#[tokio::test]
async fn a_program_that_joins_again_ends_its_connection_before_and_nothing_more_is_taken_from_that()
{
    let bridge = bridge();
    // The desk of this test has each program of `prices` as the same instance.
    let (mut before, _) = greeted(&bridge, bridge.secret("prices")).await;
    let (mut now, _) = greeted(&bridge, bridge.secret("prices")).await;
    assert_eq!(closed(&mut before).await, Some(4409));
    now.send(call("c1", "get_user")).await.unwrap();
    assert_eq!(next(&mut now).await["meta"]["requestUuid"], "c1");
    drop(now);
    let heard = heard_at_least(&bridge.desk, 4).await;
    let expected = ["join prices", "join prices", "call p1 get_user", "left p1"];
    assert_eq!(heard, expected, "only the second one left");
}

/// A program that the desk starts joins it with what its variables say, twice, and ends.
#[cfg(windows)]
#[tokio::test]
async fn a_native_app_that_the_desk_starts_joins_it_as_its_instance_each_time_until_it_ends() {
    const JOINS: &str = "const { QORDIA_BRIDGE_URL: url, QORDIA_BRIDGE_SECRET: sharedSecret } = process.env; \
        if (process.env.QORDIA_APP_ID !== 'sheet') process.exit(1); \
        const join = (then) => { const socket = new WebSocket(url); \
        const meta = { timestamp: new Date().toISOString(), connectionAttemptUuid: 'a1' }; \
        const payload = { protocolVersion: '1.0', sharedSecret }; \
        socket.onopen = () => socket.send(JSON.stringify({ type: 'WSCPApplicationConnect', meta, payload })); \
        socket.onmessage = () => { socket.onmessage = null; socket.close(); then(sharedSecret); }; }; \
        join(() => join((secret) => { \
        require('node:fs').writeFileSync(process.argv[1], secret); process.exit(); }))";
    let bridge = bridge();
    let told = bridge.folder.path().join("secret.txt");
    let native = Native {
        takes: Takes::Fdc3,
        ..support::native(
            NativePath::Absolute(support::node()),
            &["-e", JOINS, told.to_str().unwrap()],
        )
    };
    let (instance, app) = (
        InstanceId::parse("n1").unwrap(),
        AppId::parse("sheet").unwrap(),
    );
    bridge.launcher.begin(&instance, &app, &native);
    let heard = heard_at_least(&bridge.desk, 4).await;
    let joins: Vec<_> = heard.iter().filter(|it| it.starts_with("join")).collect();
    assert_eq!(joins, ["join sheet as n1"; 2], "{heard:?}");
    let ended = News::Native(instance, Became::Ended);
    let mut news = Vec::new();
    for _ in 0..400 {
        news.extend(bridge.launcher.news());
        if news.contains(&ended) {
            break;
        }
        tokio::time::sleep(core::time::Duration::from_millis(25)).await;
    }
    assert!(news.contains(&ended), "{news:?}");
    let secret = std::fs::read_to_string(told).unwrap();
    let (_, refused) = greeted(&bridge, &secret).await;
    assert_eq!(
        refused["type"], "WSCPConnectFailed",
        "its secret went with it"
    );
}

#[tokio::test]
async fn a_program_joins_as_an_agent_at_a_path_of_its_own() {
    let bridge = bridge();
    let url = format!("{}/agent", bridge.server.url());
    let mut client = connect_at(&url, None).await.unwrap();
    client.send(hello(bridge.secret("prices"))).await.unwrap();
    assert_eq!(next(&mut client).await["type"], "WSCPDesktopAgentConnect");
    let heard = heard_at_least(&bridge.desk, 1).await;
    assert_eq!(heard, ["join prices as an agent"]);
}

#[tokio::test]
async fn the_desks_events_reach_a_program_before_the_end_of_its_connection() {
    let bridge = bridge();
    let (mut client, _) = greeted(&bridge, bridge.secret("prices")).await;
    let p1 = InstanceId::parse("p1").unwrap();
    client.send(call("w1", "watch_events")).await.unwrap();
    assert_eq!(next(&mut client).await["meta"]["requestUuid"], "w1");
    let session = json!({ "type": "session.changed", "state": "signedOut" });
    let event = Event::Session(serde_json::from_value(session.clone()).unwrap());
    bridge.clients.publish(&event, core::slice::from_ref(&p1));
    let why = error(ErrorCode::Unauthenticated, "signed out");
    bridge.clients.disconnect(&p1, &why);
    let heard = next(&mut client).await;
    assert_eq!(
        (&heard["type"], &heard["payload"]),
        (&json!("qordiaEvent"), &session)
    );
    assert_eq!(closed(&mut client).await, Some(4401));
}

#[tokio::test]
async fn a_program_without_a_secret_the_desk_gave_is_refused_and_recorded() {
    let bridge = bridge();
    let (mut client, refused) = greeted(&bridge, "guess").await;
    assert_eq!(refused["type"], "WSCPConnectFailed");
    assert_eq!(refused["meta"]["connectionAttemptUuid"], "a1");
    assert!(!refused.to_string().contains("guess"));
    assert_eq!(closed(&mut client).await, Some(4401));
    let heard = heard_at_least(&bridge.desk, 1).await;
    assert!(heard[0].starts_with("refused Unauthenticated"), "{heard:?}");
}

#[tokio::test]
async fn a_program_the_desk_refuses_hears_why_and_never_joins() {
    let bridge = bridge();
    let (mut client, refused) = greeted(&bridge, bridge.secret("risk")).await;
    assert_eq!(refused["type"], "WSCPConnectFailed");
    assert_eq!(refused["payload"]["message"], "the user may not use `risk`");
    assert_eq!(closed(&mut client).await, Some(4403));
    assert_eq!(heard_at_least(&bridge.desk, 1).await, ["join risk"]);
}

#[tokio::test]
async fn a_page_in_a_browser_or_a_rebound_name_cannot_even_upgrade() {
    let bridge = bridge();
    let port = bridge.server.url().rsplit(':').next().unwrap().to_owned();
    let asks = [
        ("origin", "https://evil.example".to_owned()),
        ("host", format!("evil.example:{port}")),
    ];
    for (header, value) in &asks {
        let refused = connect(&bridge, Some((header, value))).await;
        let Err(Error::Http(response)) = refused else {
            panic!("{header} upgraded");
        };
        assert_eq!(response.status(), 403);
    }
    let heard = heard_at_least(&bridge.desk, 2).await;
    assert!(
        heard
            .iter()
            .all(|h| h.starts_with("refused PermissionDenied")),
        "{heard:?}"
    );
}

#[tokio::test]
async fn connections_that_never_greet_are_capped_apart_from_programs() {
    let bridge = bridge();
    let mut waiting = Vec::new();
    for _ in 0..Limit::BridgeClients.max() {
        waiting.push(connect(&bridge, None).await.unwrap());
    }
    let refused = connect(&bridge, None).await;
    assert!(refused.is_err(), "closed unread past the cap");
    drop(waiting);
    let mut joined = None;
    for _ in 0..200 {
        if let Ok(client) = connect(&bridge, None).await {
            joined = Some(client);
            break;
        }
        tokio::time::sleep(core::time::Duration::from_millis(10)).await;
    }
    let mut client = joined.expect("room again once they went");
    client.send(hello(bridge.secret("prices"))).await.unwrap();
    assert_eq!(next(&mut client).await["type"], "WSCPDesktopAgentConnect");
}

#[tokio::test]
async fn a_call_that_cannot_be_read_is_answered_with_why() {
    let bridge = bridge();
    let (mut client, _) = greeted(&bridge, bridge.secret("prices")).await;
    let meta = json!({ "requestUuid": "c1", "timestamp": "2026-12-15T10:00:00Z", "source": {} });
    let call =
        json!({ "type": "qordiaCallRequest", "meta": meta, "payload": { "command": "get_user" } });
    client.send(text(&call)).await.unwrap();
    let answer = next(&mut client).await;
    assert_eq!(answer["meta"]["requestUuid"], "c1");
    assert_eq!(answer["payload"]["error"]["code"], "invalid_input");
    let why = answer["payload"]["error"]["message"].as_str().unwrap();
    assert!(
        why.starts_with("the call cannot be read: unknown field `source`"),
        "{why}"
    );
}

#[tokio::test]
async fn a_message_past_the_cap_ends_the_connection() {
    let bridge = bridge();
    let (mut client, _) = greeted(&bridge, bridge.secret("prices")).await;
    let huge = "x".repeat(Limit::MessageBytes.max() + 1);
    // The bridge may close before the whole message has gone.
    client.send(Message::text(huge)).await.ok();
    assert_ne!(
        closed(&mut client).await,
        Some(u16::from(CloseCode::Normal))
    );
}

#[tokio::test]
async fn the_bridge_file_goes_when_the_bridge_closes() {
    let bridge = bridge();
    let file = bridge.folder.path().join("acme.json");
    assert!(file.exists());
    let Bridge { server, folder, .. } = bridge;
    drop(server);
    assert!(!file.exists());
    drop(folder);
}
