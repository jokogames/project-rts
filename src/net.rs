//! Wire protocol between game clients and the match server (JSON over WebSocket).
//!
//! The server (`red-server`, on jokogames.com) owns the only real `Sim`. The
//! first two clients to connect get player slots 0 (blue) and 1 (red); later
//! ones watch. Clients send `ClientMsg`, the server streams `ServerMsg::State`.

use serde::{Deserialize, Serialize};

use crate::sim::{Command, Sim};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub enum ClientMsg {
    Command(Command),
    /// Start a new match once the current one is won.
    Restart,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub enum ServerMsg {
    /// Sent once on connection. `player` is None for spectators.
    Welcome { player: Option<u8> },
    State {
        sim: Sim,
        /// Which slots currently have someone connected.
        connected: [bool; 2],
    },
}

/// Simulation steps per second on the server.
pub const TICK_HZ: u32 = 20;
/// State messages per second sent to clients.
pub const SEND_HZ: u32 = 10;
/// Default public endpoint, used by the Windows build.
pub const DEFAULT_SERVER: &str = "wss://jokogames.com/project-rts/play/ws";
