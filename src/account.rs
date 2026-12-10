//! The player's jokogames.com account: optional, guests play too.
//!
//! At start the game picks up the session from last time (Windows: saved on disk; browser: the
//! sign-in that just came back, or the one saved in this browser). L signs in: Windows opens the
//! browser on jokogames.com, the browser build goes to the sign-in page and comes back. Once
//! signed in and connected, the game sends the access token to the match server, which shows the
//! player's name to both sides.

use std::sync::Mutex;
use std::sync::mpsc::Receiver;

use bevy::prelude::*;
use joko_auth::{Config, Error, Tokens};
use red_skirmish::net::{AUTH_CLIENT_ID, ClientMsg};

use crate::Game;
use crate::lang::t;

type Outcome = Result<Option<Tokens>, Error>;

/// A sign-in running in the background.
#[derive(Resource, Default)]
pub struct AuthTask(Mutex<Option<Receiver<Outcome>>>);

#[derive(Default)]
pub struct Account {
    /// The player's name on jokogames.com, once signed in.
    pub name: Option<String>,
    token: Option<String>,
    /// Whether the match server has this connection's token.
    pub sent: bool,
    pub busy: bool,
    pub note: String,
}

impl Account {
    /// Queues the token for the server once per connection.
    pub fn hello(&mut self) -> Option<ClientMsg> {
        if self.sent {
            return None;
        }
        let token = self.token.clone()?;
        self.sent = true;
        Some(ClientMsg::Hello { token })
    }
}

fn config() -> Config {
    #[cfg(target_arch = "wasm32")]
    {
        // The page is served by jokogames.com itself (or a local copy of the site).
        let origin = web_sys::window().and_then(|w| w.location().origin().ok());
        match origin {
            Some(origin) => Config::new(AUTH_CLIENT_ID).with_issuer(origin),
            None => Config::new(AUTH_CLIENT_ID),
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let args: Vec<String> = std::env::args().collect();
        let issuer = args
            .iter()
            .position(|a| a == "--issuer")
            .and_then(|i| args.get(i + 1));
        match issuer {
            Some(issuer) => Config::new(AUTH_CLIENT_ID).with_issuer(issuer.as_str()),
            None => Config::new(AUTH_CLIENT_ID),
        }
    }
}

/// The game page's own address: where jokogames.com sends the player back.
#[cfg(target_arch = "wasm32")]
fn redirect_uri() -> String {
    let Some(loc) = web_sys::window().map(|w| w.location()) else {
        return String::new();
    };
    let mut path = loc.pathname().unwrap_or_default();
    if let Some(i) = path.rfind('/') {
        path.truncate(i + 1); // drop "index.html" if present
    }
    format!("{}{path}", loc.origin().unwrap_or_default())
}

/// At start: the session from last time, if any.
pub fn resume() -> AuthTask {
    #[cfg(target_arch = "wasm32")]
    let rx = joko_auth::web::spawn_finish_or_resume(config(), redirect_uri());
    #[cfg(not(target_arch = "wasm32"))]
    let rx = {
        let config = config();
        joko_auth::native::spawn(move || Ok(joko_auth::native::resume(&config)))
    };
    AuthTask(Mutex::new(Some(rx)))
}

/// L: sign in with the jokogames.com account.
pub fn sign_in(task: &AuthTask, game: &mut Game) {
    if game.account.busy || game.account.name.is_some() {
        return;
    }
    #[cfg(target_arch = "wasm32")]
    {
        // Leaves the page; the game starts again on the way back.
        if let Err(e) = joko_auth::web::sign_in(&config(), &redirect_uri()) {
            game.account.note = format!("{} {e}", t("Sign-in failed:", "Échec de la connexion :"));
        }
        let _ = task;
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let config = config();
        let rx = joko_auth::native::spawn(move || joko_auth::native::sign_in(&config).map(Some));
        *lock(task) = Some(rx);
        game.account.busy = true;
        game.account.note = t(
            "Finish signing in in your browser...",
            "Termine la connexion dans ton navigateur...",
        )
        .into();
    }
}

fn lock(task: &AuthTask) -> std::sync::MutexGuard<'_, Option<Receiver<Outcome>>> {
    task.0
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Picks up the result of a background sign-in.
pub fn auth_system(task: Res<AuthTask>, mut game: ResMut<Game>) {
    let mut slot = lock(&task);
    let Some(rx) = slot.as_ref() else { return };
    let Ok(outcome) = rx.try_recv() else { return };
    *slot = None;
    game.account.busy = false;
    game.account.note.clear();
    match outcome {
        Ok(Some(tokens)) => match tokens.claims() {
            Ok(claims) => {
                game.account.name = Some(claims.preferred_username);
                game.account.token = Some(tokens.access_token);
                game.account.sent = false;
            }
            Err(e) => {
                game.account.note =
                    format!("{} {e}", t("Sign-in failed:", "Échec de la connexion :"))
            }
        },
        Ok(None) => {}
        Err(Error::Cancelled) => {
            game.account.note = t("Sign-in cancelled", "Connexion annulée").into()
        }
        Err(e) => {
            game.account.note = format!("{} {e}", t("Sign-in failed:", "Échec de la connexion :"))
        }
    }
}
