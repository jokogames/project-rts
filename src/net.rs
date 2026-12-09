//! Wire protocol between game clients and the match server (JSON over WebSocket).
//!
//! The server (`red-server`, on jokogames.com) owns the only real `Sim`. The
//! first two clients to connect get player slots 0 (blue) and 1 (red); later
//! ones watch. Clients send `ClientMsg`, the server streams `ServerMsg::State`.
//! A player signed in to jokogames.com sends `Hello` with their access token; the server checks
//! it and shows their name to everyone. Players who don't sign in play as guests.

use serde::{Deserialize, Serialize};

use crate::sim::{Command, Sim};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub enum ClientMsg {
    Command(Command),
    /// Start a new match once the current one is won.
    Restart,
    /// The player's jokogames.com access token, sent once connected and signed in.
    Hello {
        token: String,
    },
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub enum ServerMsg {
    /// Sent once on connection. `player` is None for spectators.
    Welcome { player: Option<u8> },
    State {
        sim: Sim,
        /// Which slots currently have someone connected.
        connected: [bool; 2],
        /// The jokogames.com names of the players in each slot (None = guest).
        #[serde(default)]
        names: [Option<String>; 2],
    },
}

/// Simulation steps per second on the server.
pub const TICK_HZ: u32 = 20;
/// State messages per second sent to clients.
pub const SEND_HZ: u32 = 10;
/// The game's client id on jokogames.com.
pub const AUTH_CLIENT_ID: &str = "red-skirmish";

/// Default public endpoint, used by the Windows build.
pub const DEFAULT_SERVER: &str = "wss://jokogames.com/project-rts/play/ws";
