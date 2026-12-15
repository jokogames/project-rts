//! Client side of the network: one WebSocket to the match server.
//! Same code on Windows (TLS through ewebsock/tungstenite) and in the browser.

use std::sync::Mutex;

use bevy::prelude::*;
use ewebsock::{WsEvent, WsMessage, WsReceiver, WsSender};
use red_skirmish::net::ServerMsg;

use crate::Game;
use crate::lang::t;

struct Conn {
    tx: WsSender,
    rx: WsReceiver,
    open: bool,
}

// The browser build is single-threaded; the socket handles just aren't marked Send there.
#[cfg(target_arch = "wasm32")]
unsafe impl Send for Conn {}

#[derive(Resource)]
pub struct Net(Mutex<Conn>);

pub fn connect(url: &str) -> Result<Net, String> {
    let (tx, rx) = ewebsock::connect(url, ewebsock::Options::default())?;
    Ok(Net(Mutex::new(Conn {
        tx,
        rx,
        open: false,
    })))
}

/// Address of the server: from `--server`; in the browser, from `?server=` in the page's address,
/// else the page's own origin.
pub fn server_url() -> String {
    #[cfg(target_arch = "wasm32")]
    {
        let Some(window) = web_sys::window() else {
            return red_skirmish::net::DEFAULT_SERVER.to_string();
        };
        let loc = window.location();
        if let Ok(search) = loc.search()
            && let Ok(params) = web_sys::UrlSearchParams::new_with_str(&search)
            && let Some(server) = params.get("server")
        {
            return server;
        }
        let proto = if loc.protocol().unwrap_or_default() == "https:" {
            "wss"
        } else {
            "ws"
        };
        let host = loc.host().unwrap_or_default();
        let mut path = loc.pathname().unwrap_or_default();
        if let Some(i) = path.rfind('/') {
            path.truncate(i + 1); // drop "index.html" if present
        }
        format!("{proto}://{host}{path}ws")
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let args: Vec<String> = std::env::args().collect();
        args.iter()
            .position(|a| a == "--server")
            .and_then(|i| args.get(i + 1).cloned())
            .unwrap_or_else(|| red_skirmish::net::DEFAULT_SERVER.to_string())
    }
}

pub fn net_system(net: Res<Net>, mut game: ResMut<Game>) {
    let mut conn = net
        .0
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    while let Some(event) = conn.rx.try_recv() {
        match event {
            WsEvent::Opened => {
                game.status = t("Connected", "Connecté").into();
                game.account.sent = false;
                conn.open = true;
            }
            WsEvent::Message(WsMessage::Text(text)) => {
                match serde_json::from_str::<ServerMsg>(&text) {
                    Ok(ServerMsg::Welcome { player }) => {
                        game.me = player.unwrap_or(u8::MAX);
                        game.status = match player {
                            Some(0) => t("You are BLUE (left)", "Tu es BLEU (à gauche)").into(),
                            Some(_) => t("You are RED (right)", "Tu es ROUGE (à droite)").into(),
                            None => {
                                t("Room full: spectating", "Partie pleine : tu regardes").into()
                            }
                        };
                    }
                    Ok(ServerMsg::State {
                        sim,
                        connected,
                        names,
                    }) => {
                        game.sim = sim;
                        game.connected = connected;
                        game.names = names;
                    }
                    Err(e) => warn!("bad server message: {e}"),
                }
            }
            WsEvent::Message(_) => {}
            WsEvent::Error(e) => {
                game.status = format!("{} {e}", t("Network error:", "Erreur réseau :"))
            }
            WsEvent::Closed => {
                game.status = t(
                    "Disconnected from server (restart the game)",
                    "Déconnecté du serveur (relance le jeu)",
                )
                .into();
                conn.open = false;
            }
        }
    }
    // Once signed in and connected, the server gets the token (once per connection).
    if conn.open
        && let Some(hello) = game.account.hello()
    {
        game.outbox.push(hello);
    }
    for msg in std::mem::take(&mut game.outbox) {
        match serde_json::to_string(&msg) {
            Ok(text) => conn.tx.send(WsMessage::Text(text)),
            Err(e) => warn!("cannot encode a command: {e}"),
        }
    }
}
