//! Red Skirmish match server: one room, two player slots, authoritative sim.
//!
//!   red-server [--host 127.0.0.1] [--port 8090]
//!              [--keys-url http://127.0.0.1:3010/oauth/discovery/keys] [--issuer https://jokogames.com]
//!
//! Behind Apache, which carries wss://<site>/project-rts/play/ws to it. The match only runs
//! while both slots are filled; when everyone leaves, a fresh match is set up.
//!
//! Players signed in to jokogames.com send their access token; it is checked with the site's
//! public keys (read over loopback, refreshed every few hours) and their name shown to everyone.

use std::net::SocketAddr;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use joko_auth::verify::Verifier;
use red_skirmish::net::{AUTH_CLIENT_ID, ClientMsg, SEND_HZ, ServerMsg, TICK_HZ};
use red_skirmish::sim::Sim;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message;

struct Client {
    id: u64,
    tx: mpsc::UnboundedSender<String>,
}

struct Room {
    sim: Sim,
    slots: [Option<u64>; 2],
    /// jokogames.com names of the players in each slot (None = guest).
    names: [Option<String>; 2],
    clients: Vec<Client>,
    next_id: u64,
    /// jokogames.com's public keys; None until fetched (tokens are then ignored).
    verifier: Option<Verifier>,
}

impl Room {
    fn connected(&self) -> [bool; 2] {
        [self.slots[0].is_some(), self.slots[1].is_some()]
    }
    fn state_json(&self) -> Option<String> {
        encode(&ServerMsg::State {
            sim: self.sim.clone(),
            connected: self.connected(),
            names: self.names.clone(),
        })
    }
    fn broadcast(&mut self, text: String) {
        self.clients.retain(|c| c.tx.send(text.clone()).is_ok());
    }
}

type Shared = Arc<Mutex<Room>>;

fn encode(msg: &ServerMsg) -> Option<String> {
    serde_json::to_string(msg)
        .inspect_err(|e| eprintln!("cannot encode a server message: {e}"))
        .ok()
}

/// A panic while holding the room leaves the data usable, so a poisoned lock is not fatal.
fn lock(room: &Shared) -> MutexGuard<'_, Room> {
    room.lock().unwrap_or_else(PoisonError::into_inner)
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let arg = |name: &str, default: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
            .unwrap_or(default.to_string())
    };
    let addr: SocketAddr = format!("{}:{}", arg("--host", "127.0.0.1"), arg("--port", "8090"))
        .parse()
        .map_err(|e| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!("bad --host/--port: {e}"),
            )
        })?;

    let room: Shared = Arc::new(Mutex::new(Room {
        sim: Sim::new(),
        slots: [None, None],
        names: [None, None],
        clients: vec![],
        next_id: 1,
        verifier: None,
    }));
    let auth =
        joko_auth::Config::new(AUTH_CLIENT_ID).with_issuer(arg("--issuer", joko_auth::ISSUER));
    tokio::spawn(fetch_keys(
        room.clone(),
        auth,
        arg("--keys-url", "http://127.0.0.1:3010/oauth/discovery/keys"),
    ));
    let listener = TcpListener::bind(addr).await?;
    println!("red-server listening on {addr}");

    tokio::spawn(game_loop(room.clone()));
    loop {
        let (stream, peer) = listener.accept().await?;
        tokio::spawn(handle(stream, peer, room.clone()));
    }
}

/// Keeps jokogames.com's public keys fresh: every 6 hours, or every minute until it works.
async fn fetch_keys(room: Shared, auth: joko_auth::Config, url: String) {
    loop {
        let (auth2, url2) = (auth.clone(), url.clone());
        let fetched =
            tokio::task::spawn_blocking(move || Verifier::fetch_from(&url2, &auth2)).await;
        let wait = match fetched {
            Ok(Ok(verifier)) => {
                lock(&room).verifier = Some(verifier);
                Duration::from_secs(6 * 3600)
            }
            Ok(Err(e)) => {
                eprintln!("cannot read the sign-in keys from {url}: {e}");
                Duration::from_secs(60)
            }
            Err(e) => {
                eprintln!("key fetch task failed: {e}");
                Duration::from_secs(60)
            }
        };
        tokio::time::sleep(wait).await;
    }
}

async fn game_loop(room: Shared) {
    let dt = 1.0 / TICK_HZ as f32;
    let mut tick = tokio::time::interval(Duration::from_secs_f32(dt));
    let mut n: u32 = 0;
    loop {
        tick.tick().await;
        n += 1;
        let mut r = lock(&room);
        if r.slots.iter().all(Option::is_some) {
            r.sim.step(dt);
        }
        if n.is_multiple_of(TICK_HZ / SEND_HZ)
            && !r.clients.is_empty()
            && let Some(text) = r.state_json()
        {
            r.broadcast(text);
        }
    }
}

async fn handle(stream: TcpStream, peer: SocketAddr, room: Shared) {
    let ws = match tokio_tungstenite::accept_async(stream).await {
        Ok(ws) => ws,
        Err(e) => {
            eprintln!("{peer}: handshake failed: {e}");
            return;
        }
    };
    let (mut sink, mut source) = ws.split();
    let (tx, mut rx) = mpsc::unbounded_channel::<String>();

    let (id, player) = {
        let mut r = lock(&room);
        let id = r.next_id;
        r.next_id += 1;
        let player = r.slots.iter().position(Option::is_none).map(|p| p as u8);
        if let Some(p) = player {
            r.slots[p as usize] = Some(id);
        }
        for text in [encode(&ServerMsg::Welcome { player }), r.state_json()]
            .into_iter()
            .flatten()
        {
            let _ = tx.send(text);
        }
        r.clients.push(Client { id, tx });
        (id, player)
    };
    println!("{peer}: joined as {player:?}");

    let writer = tokio::spawn(async move {
        while let Some(text) = rx.recv().await {
            if sink.send(Message::text(text)).await.is_err() {
                break;
            }
        }
    });

    while let Some(Ok(msg)) = source.next().await {
        let Message::Text(text) = msg else { continue };
        let Some(p) = player else { continue }; // spectators can't act
        let Ok(cmd) = serde_json::from_str::<ClientMsg>(text.as_str()) else {
            continue;
        };
        let mut r = lock(&room);
        match cmd {
            ClientMsg::Hello { token } => {
                let checked = r.verifier.as_ref().map(|v| v.verify(&token));
                match checked {
                    Some(Ok(claims)) => {
                        println!("{peer}: signed in as {}", claims.preferred_username);
                        r.names[p as usize] = Some(claims.preferred_username);
                    }
                    Some(Err(e)) => eprintln!("{peer}: token refused: {e}"),
                    None => eprintln!("{peer}: token ignored, sign-in keys not loaded yet"),
                }
            }
            ClientMsg::Command(c) => r.sim.apply(p, &c),
            ClientMsg::Restart => {
                if r.sim.winner.is_some() {
                    r.sim = Sim::new();
                }
            }
        }
    }

    writer.abort();
    let mut r = lock(&room);
    r.clients.retain(|c| c.id != id);
    if let Some(p) = player {
        r.slots[p as usize] = None;
        r.names[p as usize] = None;
    }
    if r.slots.iter().all(Option::is_none) {
        r.sim = Sim::new(); // empty room: next players start fresh
    }
    println!("{peer}: left");
}
