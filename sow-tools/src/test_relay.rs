//! test-relay: End-to-end integration test for the orchestrator → relay handoff.
//!
//! Simulates a real player:
//!   1. Connect to orchestrator WS
//!   2. Send authenticated JoinWithAuth, receive JoinAck
//!   3. Send MapDownloadProgress(100) + LobbyReady
//!   4. Wait for ServerMessage::Start with relay_port + relay_host
//!   5. Connect to the relay using the route advertised by Start
//!   6. Send ReadyWithTicket to relay
//!   7. Receive at least one Turn
//!   8. Send Leave, disconnect
//!
//! Usage: cargo run --bin test-relay -- --url wss://shadowsofwar.io/ws/

use clap::Parser;
use futures_util::{SinkExt, StreamExt};
use reqwest::Url;
use sow_core::protocol::{AuthProof, ClientMessage, ServerMessage};
use sow_net::relay_url;
use tokio_tungstenite::tungstenite::protocol::Message;

fn parse_websocket_url(value: &str) -> Result<Url, String> {
    let url = Url::parse(value).map_err(|error| format!("invalid WebSocket URL: {error}"))?;

    if !matches!(url.scheme(), "ws" | "wss") {
        return Err(format!(
            "unsupported URL scheme {:?}; expected ws:// or wss://",
            url.scheme()
        ));
    }
    let authority = value
        .split_once("://")
        .map(|(_, remainder)| remainder.split(['/', '?', '#']).next().unwrap_or_default())
        .unwrap_or_default();
    if authority.is_empty() {
        return Err("WebSocket URL must include an authority".to_string());
    }
    if url.host_str().is_none() {
        return Err("WebSocket URL must include a host".to_string());
    }
    if url.fragment().is_some() {
        return Err("WebSocket URL must not include a fragment".to_string());
    }

    Ok(url)
}

fn step(n: u8, label: &str) {
    eprintln!("\n\x1b[1;36m[STEP {n}]\x1b[0m {label}");
}

fn pass(msg: &str) {
    eprintln!("  \x1b[1;32m✅ {msg}\x1b[0m");
}

fn fail(msg: &str) -> ! {
    eprintln!("  \x1b[1;31m❌ {msg}\x1b[0m");
    std::process::exit(1);
}

async fn ws_send(
    ws: &mut futures_util::stream::SplitSink<
        tokio_tungstenite::WebSocketStream<
            tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
        >,
        Message,
    >,
    msg: &ClientMessage,
) {
    let bytes = bincode::serialize(msg).unwrap();
    ws.send(Message::Binary(bytes)).await.unwrap();
}

#[track_caller]
fn recv<'a>(
    read: &'a mut futures_util::stream::SplitStream<
        tokio_tungstenite::WebSocketStream<
            tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
        >,
    >,
    timeout_secs: u64,
) -> impl std::future::Future<Output = ServerMessage> + 'a {
    let caller = std::panic::Location::caller();
    async move {
        let deadline = tokio::time::timeout(std::time::Duration::from_secs(timeout_secs), async {
            loop {
                match read.next().await {
                    Some(Ok(Message::Binary(data))) => {
                        if let Ok(msg) = bincode::deserialize::<ServerMessage>(&data) {
                            return msg;
                        }
                    }
                    Some(Ok(_)) => continue,
                    Some(Err(e)) => fail(&format!("WS read error at {caller}: {e}")),
                    None => fail(&format!("WS stream ended unexpectedly at {caller}")),
                }
            }
        });
        match deadline.await {
            Ok(msg) => msg,
            Err(_) => fail(&format!(
                "Timed out after {timeout_secs}s waiting for server message at {caller}"
            )),
        }
    }
}

#[derive(Parser, Debug)]
#[command(
    about = "End-to-end integration test for orchestrator → relay handoff",
    long_about = "Simulates a player joining via the orchestrator WebSocket, waiting for Start, \
        connecting to the relay, receiving a Turn, then leaving.\n\n\
        Example:\n  cargo run --bin test-relay -- --url wss://shadowsofwar.io/ws/"
)]
struct Args {
    /// Orchestrator WebSocket URL
    #[arg(
        long,
        default_value = "wss://shadowsofwar.io/ws/",
        value_parser = parse_websocket_url
    )]
    url: Url,

    /// Authentication provider used by the join proof
    #[arg(long, required_unless_present = "smoke")]
    auth_provider: Option<String>,

    /// Account ID for providers that use an explicit account identity
    #[arg(long)]
    auth_account_id: Option<String>,

    /// Provider token or anonymous account secret
    #[arg(long, required_unless_present = "smoke")]
    auth_token: Option<String>,
    /// Deploy smoke: the saved audit account opens a private lobby and must get JoinAck.
    #[arg(long, requires_all = ["database_url", "audit_accounts_file"])]
    smoke: bool,
    #[arg(long)]
    database_url: Option<Url>,
    #[arg(long)]
    audit_accounts_file: Option<std::path::PathBuf>,
}

#[tokio::main]
async fn main() {
    let args = Args::parse();
    let url = args.url;
    if args.smoke {
        smoke(&url, args.database_url.as_ref().unwrap(), args.audit_accounts_file.as_deref().unwrap()).await;
        return;
    }
    let auth = AuthProof {
        provider: args.auth_provider.expect("--auth-provider is required"),
        account_id: args.auth_account_id,
        token: args.auth_token.expect("--auth-token is required"),
    };

    let version = std::fs::read_to_string(".version")
        .unwrap_or_else(|_| "unknown".to_string())
        .trim()
        .to_string();

    eprintln!("\x1b[1;33m═══ SOW Relay Integration Test ═══\x1b[0m");
    eprintln!("  Orchestrator: {url}");
    eprintln!("  Build version: {version}");

    // ── Step 1: Connect to orchestrator ─────────────────────────────────────
    step(1, "Connecting to orchestrator...");
    let (ws, _) = tokio_tungstenite::connect_async(url.as_str())
        .await
        .unwrap_or_else(|e| fail(&format!("Connect failed: {e}")));
    let (mut write, mut read) = ws.split();
    pass("Connected to orchestrator");

    // ── Step 2: Join ────────────────────────────────────────────────────────
    step(2, "Sending authenticated JoinWithAuth...");
    let join = ClientMessage::JoinWithAuth {
        join: Box::new(sow_core::protocol::JoinPayload {
            name: "TestBot".to_string(),
            target_lobby_id: None,
            host_private: false,
            build_version: sow_core::protocol::gameplay_build_identity(),
            clan_tag: "".to_string(),
            leader: sow_core::player::Leader::of("caesar"),
            random_leader: false,
            host_config: None,
            password: None,
            ranked_1v1: false,
            ranked_ffa: false,
        }),
        auth,
    };
    ws_send(&mut write, &join).await;

    let lobby_id: u64;
    let player_id: u16;

    // Drain messages until we get JoinAck
    loop {
        let msg = recv(&mut read, 10).await;
        match msg {
            ServerMessage::JoinAck(ack) => {
                lobby_id = ack.lobby_id;
                player_id = ack.player_id;
                pass(&format!(
                    "JoinAck: lobby={lobby_id}, player={player_id}, map={}",
                    ack.map_name
                ));
                break;
            }
            ServerMessage::JoinFailed(f) => fail(&format!("JoinFailed: {}", f.reason)),
            ServerMessage::LobbiesBroadcast(_) => continue, // ignore broadcasts
            other => {
                eprintln!("  (ignoring {:?})", std::mem::discriminant(&other));
                continue;
            }
        }
    }

    // ── Step 3: Send LobbyReady (skip map download) ─────────────────────────
    step(
        3,
        "Sending MapDownloadProgress(100) + LobbyReady to orchestrator...",
    );
    ws_send(
        &mut write,
        &ClientMessage::MapDownloadProgress {
            lobby_id,
            player_id,
            progress: 100,
        },
    )
    .await;
    ws_send(
        &mut write,
        &ClientMessage::LobbyReady {
            lobby_id,
            player_id,
        },
    )
    .await;
    pass("Sent LobbyReady to orchestrator");

    // ── Step 4: Wait for Start ──────────────────────────────────────────────
    step(
        4,
        "Waiting for ServerMessage::Start (up to 30s for countdown)...",
    );
    let relay_port: u16;
    let relay_host: Option<String>;
    let mut relay_ticket: Option<String> = None;
    let start_deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(30);

    loop {
        let remaining = start_deadline.duration_since(tokio::time::Instant::now());
        if remaining.is_zero() {
            fail("Timed out waiting for Start message");
        }

        let msg = tokio::time::timeout(remaining, async {
            loop {
                match read.next().await {
                    Some(Ok(Message::Binary(data))) => {
                        if let Ok(m) = bincode::deserialize::<ServerMessage>(&data) {
                            return m;
                        }
                    }
                    Some(Ok(_)) => continue,
                    Some(Err(e)) => fail(&format!("WS error: {e}")),
                    None => fail("WS closed before Start"),
                }
            }
        })
        .await;

        match msg {
            Ok(ServerMessage::RelayTicket {
                lobby_id: ticket_lobby,
                player_id: ticket_player,
                ticket,
            }) if ticket_lobby == lobby_id && ticket_player == player_id => {
                relay_ticket = Some(ticket);
                continue;
            }
            Ok(ServerMessage::Start(start)) => {
                relay_port = start.relay_port.unwrap_or(0);
                relay_host = start.relay_host.clone();
                pass(&format!(
                    "Start received! relay_host={:?}, relay_port={}, my_id={:?}, players={}, seed={}",
                    relay_host,
                    relay_port,
                    start.my_player_id,
                    start.players.len(),
                    start.seed
                ));
                if relay_port == 0 {
                    fail("Start message has no relay_port!");
                }
                break;
            }
            Ok(ServerMessage::SyncState(s)) => {
                eprintln!(
                    "  ⏳ SyncState: time_remaining={:.1}s, is_starting={}",
                    s.time_remaining, s.is_starting
                );
                continue;
            }
            Ok(ServerMessage::LobbiesBroadcast(_)) => continue,
            Ok(other) => {
                eprintln!("  (ignoring {:?})", std::mem::discriminant(&other));
                continue;
            }
            Err(_) => fail("Timed out waiting for Start"),
        }
    }

    // Drop orchestrator connection
    drop(write);
    drop(read);
    pass("Dropped orchestrator connection");

    // ── Step 5: Connect to relay ────────────────────────────────────────────
    step(5, &format!("Connecting to relay on port {relay_port}..."));

    let relay_url = relay_url(&url, relay_host.as_deref(), relay_port)
        .unwrap_or_else(|| fail("Invalid relay URL in Start!"));
    eprintln!("  Relay URL: {relay_url}");

    // Retry connection for up to 5 seconds (relay may still be booting)
    let mut relay_ws = None;
    for attempt in 1..=10 {
        match tokio_tungstenite::connect_async(relay_url.as_str()).await {
            Ok((ws, _)) => {
                relay_ws = Some(ws);
                pass(&format!("Connected to relay (attempt {attempt})"));
                break;
            }
            Err(e) => {
                eprintln!("  ⏳ Attempt {attempt}/10 failed: {e}");
                tokio::time::sleep(std::time::Duration::from_millis(500)).await;
            }
        }
    }
    let relay_ws = relay_ws.unwrap_or_else(|| fail("Could not connect to relay after 10 attempts"));
    let (mut r_write, mut r_read) = relay_ws.split();

    // ── Step 6: Send ReadyWithTicket to relay ───────────────────────────────
    step(6, "Sending ReadyWithTicket to relay...");
    let ready = ClientMessage::ReadyWithTicket {
        lobby_id,
        player_id,
        ticket: relay_ticket
            .unwrap_or_else(|| fail("No relay ticket was received for this player")),
    };
    let bytes = bincode::serialize(&ready).unwrap();
    r_write.send(Message::Binary(bytes)).await.unwrap();
    pass("Sent ReadyWithTicket to relay");

    // ── Step 7: Receive turns ───────────────────────────────────────────────
    step(7, "Waiting for Turn messages from relay (5s window)...");
    let mut turn_count = 0u64;
    let turn_deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(5);

    loop {
        let remaining = turn_deadline.duration_since(tokio::time::Instant::now());
        if remaining.is_zero() {
            break;
        }

        match tokio::time::timeout(remaining, r_read.next()).await {
            Ok(Some(Ok(Message::Binary(data)))) => {
                if let Ok(ServerMessage::Turn(t)) = bincode::deserialize::<ServerMessage>(&data) {
                    turn_count += 1;
                    if turn_count <= 3 || turn_count.is_multiple_of(20) {
                        eprintln!(
                            "  📦 Turn #{} (intents: {})",
                            t.turn.turn_number,
                            t.turn.intents.len()
                        );
                    }
                }
            }
            Ok(Some(Ok(_))) => continue,
            Ok(Some(Err(e))) => {
                eprintln!("  ⚠️  Read error: {e}");
                break;
            }
            Ok(None) => {
                eprintln!("  ⚠️  Relay stream ended");
                break;
            }
            Err(_) => break, // timeout, that's fine
        }
    }

    if turn_count > 0 {
        pass(&format!("Received {turn_count} turns from relay"));
    } else {
        fail("Received ZERO turns from relay — relay is not sending data!");
    }

    // ── Step 8: Leave ───────────────────────────────────────────────────────
    step(8, "Sending Leave to relay...");
    let leave = bincode::serialize(&ClientMessage::Leave {}).unwrap();
    let _ = r_write.send(Message::Binary(leave)).await;
    pass("Sent Leave");

    // Done
    eprintln!("\n\x1b[1;32m═══ ALL STEPS PASSED ═══\x1b[0m");
    eprintln!("  Orchestrator handoff → Relay connection → Turn receive → Clean exit");
    eprintln!("  {turn_count} turns received in 5 seconds\n");
}

/// Reuses one saved anonymous account per site; creates and saves it on the first run.
async fn smoke(url: &Url, base: &Url, accounts_file: &std::path::Path) {
    use std::os::unix::fs::OpenOptionsExt;
    let saved = std::fs::read(accounts_file)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Vec<serde_json::Value>>(&bytes).ok())
        .and_then(|accounts| accounts.into_iter().next());
    let account = match saved {
        Some(account) => account,
        None => {
            let account: serde_json::Value = reqwest::Client::new()
                .post(format!("{}/profile/anonymous", base.as_str().trim_end_matches('/')))
                .timeout(std::time::Duration::from_secs(20))
                .json(&serde_json::json!({"display_name": "Deploy Smoke"}))
                .send()
                .await
                .and_then(|response| response.error_for_status())
                .unwrap_or_else(|error| fail(&format!("create smoke account: {error}")))
                .json()
                .await
                .unwrap_or_else(|error| fail(&format!("read smoke account: {error}")));
            std::fs::create_dir_all(accounts_file.parent().unwrap()).unwrap();
            std::fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .mode(0o600)
                .open(accounts_file)
                .and_then(|mut file| std::io::Write::write_all(&mut file, serde_json::json!([account]).to_string().as_bytes()))
                .unwrap_or_else(|error| fail(&format!("save smoke account: {error}")));
            account
        }
    };
    let started = std::time::Instant::now();
    let connection = tokio::time::timeout(
        std::time::Duration::from_secs(20),
        tokio_tungstenite::connect_async(url.as_str()),
    )
    .await
    .unwrap_or_else(|_| fail(&format!("connect {url} timed out after 20s")));
    let (socket, _) = connection.unwrap_or_else(|error| fail(&format!("connect {url}: {error}")));
    let (mut write, mut read) = socket.split();
    let config = sow_core::game_config::GameConfig { map_name: "world".into(), bot_count: 0, ..Default::default() };
    ws_send(&mut write, &ClientMessage::JoinWithAuth {
        join: Box::new(sow_core::protocol::JoinPayload {
            name: account["display_name"].as_str().unwrap_or("Deploy Smoke").into(),
            target_lobby_id: None,
            host_private: true,
            build_version: sow_core::protocol::gameplay_build_identity(),
            clan_tag: String::new(),
            leader: sow_core::player::Leader::of("caesar"),
            random_leader: true,
            host_config: Some(Box::new(config)),
            password: None,
            ranked_1v1: false,
            ranked_ffa: false,
        }),
        auth: AuthProof {
            provider: "anonymous".into(),
            account_id: account["account_id"].as_str().map(Into::into),
            token: account["auth_secret"].as_str().unwrap_or_else(|| fail("smoke account has no secret")).into(),
        },
    })
    .await;
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(30);
    let mut ignored_messages = 0usize;
    loop {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        if remaining.is_zero() {
            fail(&format!("timed out after 30s waiting for JoinAck ({ignored_messages} other messages)"));
        }
        match tokio::time::timeout(remaining, read.next()).await {
            Ok(Some(Ok(Message::Binary(data)))) => match bincode::deserialize::<ServerMessage>(&data) {
                Ok(ServerMessage::JoinAck(ack)) => {
                    let _ = write.send(Message::Binary(bincode::serialize(&ClientMessage::Leave {}).unwrap())).await;
                    pass(&format!("joined private lobby {} in {:?}", ack.lobby_id, started.elapsed()));
                    return;
                }
                Ok(ServerMessage::JoinFailed(failure)) => fail(&format!("join rejected: {}", failure.reason)),
                Ok(_) => ignored_messages += 1,
                Err(_) => ignored_messages += 1,
            },
            Ok(Some(Ok(_))) => {}
            Ok(Some(Err(error))) => fail(&format!("websocket read failed before JoinAck: {error}")),
            Ok(None) => fail("websocket closed before JoinAck"),
            Err(_) => fail(&format!("timed out after 30s waiting for JoinAck ({ignored_messages} other messages)")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Args, relay_url, parse_websocket_url};
    use clap::Parser;

    #[test]
    fn rejects_non_websocket_and_hostless_urls() {
        assert!(parse_websocket_url("https://example.test/ws/").is_err());
        assert!(parse_websocket_url("ws:///ws/").is_err());
        assert!(parse_websocket_url("not a url").is_err());
    }

    #[test]
    fn relay_url_uses_start_host_and_port() {
        let orchestrator = parse_websocket_url("wss://shadowsofwar.io/ws/").unwrap();

        assert_eq!(
            relay_url(&orchestrator, Some("relay.shadowsofwar.io"), 25_592)
                .unwrap()
                .as_str(),
            "wss://relay.shadowsofwar.io:25592/ws/"
        );
    }

    #[test]
    fn relay_url_rejects_invalid_host() {
        let orchestrator = parse_websocket_url("wss://shadowsofwar.io/ws/").unwrap();

        assert!(relay_url(&orchestrator, Some("not a host!"), 25_592).is_none());
    }

    #[test]
    fn relay_without_host_uses_the_matchmaking_origin() {
        let orchestrator = parse_websocket_url("wss://ws.shadowsofwar.io/ws/?fixture=1").unwrap();
        let relay = relay_url(&orchestrator, None, 25_592).unwrap();
        assert_eq!(relay.as_str(), "wss://ws.shadowsofwar.io/relay/25592/ws/");
        assert_eq!(relay.port_or_known_default(), Some(443));
    }

    #[test]
    fn auth_arguments_are_required() {
        assert!(Args::try_parse_from(["test-relay"]).is_err());

        let args = Args::try_parse_from([
            "test-relay",
            "--auth-provider",
            "anonymous",
            "--auth-token",
            "secret",
        ])
        .unwrap();
        assert_eq!(args.auth_provider.as_deref(), Some("anonymous"));
        assert_eq!(args.auth_token.as_deref(), Some("secret"));
    }
}
