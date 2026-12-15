//! Red Skirmish: a tiny Red-Alert-like RTS. All visuals are drawn from code.
//!
//! Controls (mouse): left click / drag = select, right click = move.
//! Controls (touch): tap your unit = toggle selection, tap ground = move.
//! Keys: Q = train infantry, W = train tank, A = select all army, Esc = deselect,
//! L = sign in with a jokogames.com account (online; optional, guests play too).
//!
//! Online by default (wss://jokogames.com/rts/play/ws, or `--server <url>`);
//! `--solo` plays offline against a simple AI.

mod account;
mod lang;
mod online;
#[cfg(not(target_arch = "wasm32"))]
mod update;
#[cfg(not(target_arch = "wasm32"))]
mod window_icon;

use lang::t;

use bevy::camera::ScalingMode;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::Pressed;
use bevy::ui_widgets::{Activate, Button};
use red_skirmish::net::ClientMsg;
use red_skirmish::sim::{self, Command, Kind, MAP_H, MAP_W, Pos, Sim};

const TEAM_COLORS: [Color; 2] = [Color::srgb(0.25, 0.55, 1.0), Color::srgb(0.95, 0.2, 0.15)];

#[derive(Resource)]
pub struct Game {
    sim: Sim,
    /// Which side this machine controls (u8::MAX = spectator).
    me: u8,
    selected: Vec<u32>,
    drag_start: Option<Vec2>,
    online: bool,
    /// Online: which player slots are filled on the server.
    connected: [bool; 2],
    /// Online: messages waiting to be sent to the server.
    outbox: Vec<ClientMsg>,
    /// Online: jokogames.com names of the players in each slot (None = guest).
    names: [Option<String>; 2],
    /// Online: this player's jokogames.com account.
    account: account::Account,
    status: String,
    /// A UI button took this pointer press; don't also treat it as a map click.
    ui_consumed: bool,
}

impl Game {
    /// Give an order: applied locally offline, sent to the server online.
    fn order(&mut self, cmd: Command) {
        if self.online {
            self.outbox.push(ClientMsg::Command(cmd));
        } else {
            let me = self.me;
            self.sim.apply(me, &cmd);
        }
    }
    fn running(&self) -> bool {
        !self.online || self.connected.iter().all(|c| *c)
    }
}

/// Offline opponent (`--solo`).
#[derive(Resource, Default)]
struct Ai {
    train_timer: f32,
    attack_timer: f32,
}

#[derive(Component)]
struct Hud;

#[derive(Component)]
struct TrainButton(Kind);

fn main() {
    #[cfg(not(target_arch = "wasm32"))]
    update::on_launch();
    let solo = std::env::args().any(|a| a == "--solo");
    let mut app = App::new();
    #[cfg(not(target_arch = "wasm32"))]
    app.add_plugins(window_icon::WindowIconPlugin);
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "Red Skirmish".into(),
            resolution: (1280, 800).into(),
            fit_canvas_to_parent: true,
            ..default()
        }),
        ..default()
    }))
    .insert_resource(ClearColor(Color::srgb(0.18, 0.22, 0.14)))
    .add_systems(Startup, setup)
    .add_systems(
        Update,
        (ui_buttons, keyboard, pointer, step_sim, draw, hud).chain(),
    );

    let mut game = Game {
        sim: Sim::new(),
        me: 0,
        selected: vec![],
        drag_start: None,
        online: !solo,
        connected: [false; 2],
        outbox: vec![],
        names: [None, None],
        account: account::Account::default(),
        status: String::new(),
        ui_consumed: false,
    };
    if solo {
        game.status = t("Solo vs AI", "Solo contre l'IA").into();
        app.init_resource::<Ai>()
            .add_systems(Update, ai.before(step_sim));
    } else {
        let url = online::server_url();
        match online::connect(&url) {
            Ok(net) => {
                game.status = format!("{} {url}...", t("Connecting to", "Connexion à"));
                app.insert_resource(net)
                    .insert_resource(account::resume())
                    .add_systems(
                        Update,
                        (account::auth_system, online::net_system, sign_in_key)
                            .chain()
                            .before(keyboard),
                    );
            }
            Err(e) => {
                game.status = format!(
                    "{} {url} : {e}",
                    t("Cannot connect to", "Connexion impossible à")
                )
            }
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    update::look_in_background();
    app.insert_resource(game).run();
}

fn setup(mut commands: Commands) {
    commands.spawn((
        Camera2d,
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::AutoMin {
                min_width: MAP_W + 40.0,
                min_height: MAP_H + 40.0,
            },
            ..OrthographicProjection::default_2d()
        }),
        Transform::from_xyz(MAP_W / 2.0, MAP_H / 2.0, 0.0),
    ));

    commands.spawn((
        Hud,
        Text::new(""),
        TextFont {
            font_size: FontSize::Px(22.0),
            ..default()
        },
        Node {
            position_type: PositionType::Absolute,
            top: px(8.0),
            left: px(12.0),
            ..default()
        },
    ));

    // Big touch-friendly build buttons, bottom-left.
    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            bottom: px(12.0),
            left: px(12.0),
            column_gap: px(12.0),
            ..default()
        })
        .with_children(|bar| {
            for (kind, label) in [
                (Kind::Infantry, t("Infantry 100 (Q)", "Infanterie 100 (Q)")),
                (Kind::Tank, "Tank 300 (W)"),
            ] {
                bar.spawn((
                    Button,
                    Hovered::default(),
                    TrainButton(kind),
                    Node {
                        padding: UiRect::axes(px(18.0), px(14.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.35, 0.1, 0.1)),
                ))
                .observe(on_train)
                .with_children(|b| {
                    b.spawn((
                        Text::new(label),
                        TextFont {
                            font_size: FontSize::Px(20.0),
                            ..default()
                        },
                    ));
                });
            }
        });
}

fn on_train(ev: On<Activate>, q: Query<&TrainButton>, mut game: ResMut<Game>) {
    if let Ok(btn) = q.get(ev.entity) {
        game.order(Command::Train { kind: btn.0 });
        game.ui_consumed = true;
    }
}

fn ui_buttons(mut q: Query<(&Hovered, Has<Pressed>, &mut BackgroundColor), With<TrainButton>>) {
    for (hovered, pressed, mut bg) in &mut q {
        bg.0 = if pressed {
            Color::srgb(0.7, 0.2, 0.2)
        } else if hovered.0 {
            Color::srgb(0.5, 0.15, 0.15)
        } else {
            Color::srgb(0.35, 0.1, 0.1)
        };
    }
}

fn keyboard(keys: Res<ButtonInput<KeyCode>>, mut game: ResMut<Game>) {
    let me = game.me;
    if keys.just_pressed(KeyCode::KeyQ) {
        game.order(Command::Train {
            kind: Kind::Infantry,
        });
    }
    if keys.just_pressed(KeyCode::KeyW) {
        game.order(Command::Train { kind: Kind::Tank });
    }
    if keys.just_pressed(KeyCode::KeyA) {
        game.selected = game
            .sim
            .units
            .iter()
            .filter(|u| u.owner == me && u.kind != Kind::Hq)
            .map(|u| u.id)
            .collect();
    }
    if keys.just_pressed(KeyCode::Escape) {
        game.selected.clear();
    }
    if keys.just_pressed(KeyCode::KeyR) && game.sim.winner.is_some() {
        if game.online {
            game.outbox.push(ClientMsg::Restart);
        } else {
            game.sim = Sim::new();
        }
        game.selected.clear();
    }
}

/// L: sign in with the jokogames.com account (online only).
fn sign_in_key(
    keys: Res<ButtonInput<KeyCode>>,
    task: Res<account::AuthTask>,
    mut game: ResMut<Game>,
) {
    if keys.just_pressed(KeyCode::KeyL) {
        account::sign_in(&task, &mut game);
    }
}

/// Own unit under a world point, if any.
fn pick(game: &Game, p: Vec2) -> Option<u32> {
    game.sim
        .units
        .iter()
        .filter(|u| u.owner == game.me && u.kind != Kind::Hq)
        .map(|u| (u.id, Vec2::new(u.pos.x, u.pos.y).distance(p)))
        .filter(|(_, d)| *d < 28.0) // generous radius for fingers
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id)
}

fn pointer(
    mouse: Res<ButtonInput<MouseButton>>,
    touches: Res<Touches>,
    windows: Query<&Window>,
    cam: Query<(&Camera, &GlobalTransform)>,
    buttons: Query<(&Hovered, Has<Pressed>), With<TrainButton>>,
    mut game: ResMut<Game>,
) {
    // Don't treat clicks on the build buttons as world clicks.
    if std::mem::take(&mut game.ui_consumed) || buttons.iter().any(|(h, pressed)| h.0 || pressed) {
        game.drag_start = None;
        return;
    }
    let Ok(window) = windows.single() else { return };
    let Ok((camera, cam_tf)) = cam.single() else {
        return;
    };
    let to_world = |p: Vec2| camera.viewport_to_world_2d(cam_tf, p).ok();
    let me = game.me;

    // Match over: any tap or click starts the next one.
    if game.sim.winner.is_some() {
        if touches.any_just_released() || mouse.just_pressed(MouseButton::Left) {
            if game.online {
                game.outbox.push(ClientMsg::Restart);
            } else {
                game.sim = Sim::new();
            }
        }
        return;
    }

    // --- Touch: tap-based controls.
    for t in touches.iter_just_released() {
        let Some(w) = to_world(t.position()) else {
            continue;
        };
        if let Some(id) = pick(&game, w) {
            if let Some(i) = game.selected.iter().position(|s| *s == id) {
                game.selected.remove(i);
            } else {
                game.selected.push(id);
            }
        } else if !game.selected.is_empty() {
            let ids = game.selected.clone();
            game.order(Command::Move {
                ids,
                to: Pos::new(w.x, w.y),
            });
        }
    }
    if touches.iter().next().is_some() || touches.iter_just_released().next().is_some() {
        return;
    }

    // --- Mouse.
    let Some(cursor) = window.cursor_position().and_then(to_world) else {
        return;
    };
    if mouse.just_pressed(MouseButton::Left) {
        game.drag_start = Some(cursor);
    }
    if mouse.just_released(MouseButton::Left)
        && let Some(start) = game.drag_start.take()
    {
        if start.distance(cursor) < 8.0 {
            game.selected = pick(&game, cursor).into_iter().collect();
        } else {
            let (min, max) = (start.min(cursor), start.max(cursor));
            game.selected = game
                .sim
                .units
                .iter()
                .filter(|u| u.owner == me && u.kind != Kind::Hq)
                .filter(|u| {
                    u.pos.x >= min.x && u.pos.x <= max.x && u.pos.y >= min.y && u.pos.y <= max.y
                })
                .map(|u| u.id)
                .collect();
        }
    }
    if mouse.just_pressed(MouseButton::Right) && !game.selected.is_empty() {
        let ids = game.selected.clone();
        game.order(Command::Move {
            ids,
            to: Pos::new(cursor.x, cursor.y),
        });
    }
}

fn ai(time: Res<Time>, mut ai: ResMut<Ai>, mut game: ResMut<Game>) {
    let dt = time.delta_secs();
    ai.train_timer += dt;
    ai.attack_timer += dt;
    if ai.train_timer > 4.0 {
        ai.train_timer = 0.0;
        let kind = if game.sim.credits[1] >= 300.0 {
            Kind::Tank
        } else {
            Kind::Infantry
        };
        game.sim.apply(1, &Command::Train { kind });
    }
    if ai.attack_timer > 25.0 {
        ai.attack_timer = 0.0;
        let ids = game
            .sim
            .units
            .iter()
            .filter(|u| u.owner == 1 && u.kind != Kind::Hq)
            .map(|u| u.id)
            .collect();
        let target = sim::hq_pos(0);
        game.sim.apply(1, &Command::Move { ids, to: target });
    }
}

fn step_sim(time: Res<Time>, mut game: ResMut<Game>) {
    // Online, this predicts between server states (10/s) so motion stays smooth;
    // each state from the server then overwrites the prediction.
    let dt = time.delta_secs().min(0.1);
    if game.running() {
        game.sim.step(dt);
    }
    let alive: Vec<u32> = game.sim.units.iter().map(|u| u.id).collect();
    game.selected.retain(|id| alive.contains(id));
}

fn draw(
    mut gizmos: Gizmos,
    game: Res<Game>,
    mouse: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window>,
    cam: Query<(&Camera, &GlobalTransform)>,
) {
    // Map border and a dotted "river" in the middle for flavour.
    gizmos.rect_2d(
        Vec2::new(MAP_W / 2.0, MAP_H / 2.0),
        Vec2::new(MAP_W, MAP_H),
        Color::srgb(0.4, 0.45, 0.3),
    );
    for i in 0..20 {
        let y = i as f32 * MAP_H / 20.0;
        gizmos.line_2d(
            Vec2::new(MAP_W / 2.0, y),
            Vec2::new(MAP_W / 2.0, y + 25.0),
            Color::srgb(0.2, 0.4, 0.7),
        );
    }

    for u in &game.sim.units {
        let p = Vec2::new(u.pos.x, u.pos.y);
        let c = TEAM_COLORS[u.owner as usize];
        let st = u.kind.stats();
        let s = st.size;
        match u.kind {
            Kind::Hq => {
                // Concentric squares fake a filled building.
                for k in 0..6 {
                    gizmos.rect_2d(p, Vec2::splat(s - k as f32 * 6.0), c);
                }
                gizmos.circle_2d(p, 10.0, Color::WHITE);
            }
            Kind::Infantry => {
                gizmos.circle_2d(p, s / 2.0, c);
                gizmos.circle_2d(p, s / 4.0, c);
            }
            Kind::Tank => {
                gizmos.rect_2d(p, Vec2::splat(s), c);
                gizmos.rect_2d(p, Vec2::splat(s * 0.6), c);
                let dir = if u.owner == 0 { 1.0 } else { -1.0 };
                gizmos.line_2d(p, p + Vec2::new(dir * s * 0.8, 0.0), c);
            }
        }
        // Health bar.
        let frac = (u.hp / st.hp).clamp(0.0, 1.0);
        let left = p + Vec2::new(-s / 2.0, s / 2.0 + 6.0);
        gizmos.line_2d(left, left + Vec2::new(s, 0.0), Color::srgb(0.3, 0.0, 0.0));
        gizmos.line_2d(
            left,
            left + Vec2::new(s * frac, 0.0),
            Color::srgb(0.2, 1.0, 0.2),
        );

        if game.selected.contains(&u.id) {
            gizmos.circle_2d(p, s * 0.8 + 4.0, Color::srgb(1.0, 1.0, 0.3));
            if let Some(d) = u.move_to {
                gizmos.line_2d(p, Vec2::new(d.x, d.y), Color::srgba(1.0, 1.0, 0.3, 0.3));
            }
        }
        if let Some(t) = u.firing_at {
            gizmos.line_2d(p, Vec2::new(t.x, t.y), Color::srgb(1.0, 0.85, 0.3));
        }
    }

    // Selection box while dragging.
    if let (Some(start), true) = (game.drag_start, mouse.pressed(MouseButton::Left)) {
        let (Ok(window), Ok((camera, cam_tf))) = (windows.single(), cam.single()) else {
            return;
        };
        if let Some(cur) = window
            .cursor_position()
            .and_then(|p| camera.viewport_to_world_2d(cam_tf, p).ok())
        {
            gizmos.rect_2d(
                (start + cur) / 2.0,
                (cur - start).abs(),
                Color::srgb(1.0, 1.0, 0.3),
            );
        }
    }
}

fn hud(game: Res<Game>, mut q: Query<&mut Text, With<Hud>>) {
    let Ok(mut text) = q.single_mut() else { return };
    let me = game.me as usize;
    let mut line = game.status.clone();
    if me < 2 {
        let army = game
            .sim
            .units
            .iter()
            .filter(|u| u.owner as usize == me && u.kind != Kind::Hq)
            .count();
        line += &format!(
            "   {} {}   {} {}   {} {}",
            t("Credits:", "Crédits :"),
            game.sim.credits[me] as i32,
            t("Army:", "Armée :"),
            army,
            t("Selected:", "Sélection :"),
            game.selected.len()
        );
    }
    if game.online {
        let name = |slot: usize| match (&game.names[slot], game.connected[slot]) {
            (Some(name), _) => name.clone(),
            (None, true) => t("guest", "invité").to_string(),
            (None, false) => "-".to_string(),
        };
        line += &format!(
            "
{}: {}   vs   {}: {}",
            t("BLUE", "BLEU"),
            name(0),
            t("RED", "ROUGE"),
            name(1)
        );
        let account = &game.account;
        line += &match (&account.name, account.note.is_empty()) {
            (_, false) => format!(
                "
{}",
                account.note
            ),
            (Some(name), true) => format!("\n{} {name}", t("Signed in as", "Connecté en tant que")),
            (None, true) if !account.busy => format!(
                "\n{}",
                t(
                    "Press L to sign in with your Joko Games account",
                    "Appuie sur L pour te connecter avec ton compte Joko Games"
                )
            ),
            _ => String::new(),
        };
    }
    if game.online && !game.running() {
        line += "\n";
        line += t(
            "Waiting for the other player... (paused)",
            "En attente de l'autre joueur... (en pause)",
        );
    }
    match game.sim.winner {
        Some(w) if w as usize == me => {
            line += "\n";
            line += t(
                "VICTORY! Tap or press R to play again",
                "VICTOIRE ! Touche l'écran ou appuie sur R pour rejouer",
            );
        }
        Some(_) => {
            line += "\n";
            line += t(
                "DEFEAT. Tap or press R to play again",
                "DÉFAITE. Touche l'écran ou appuie sur R pour rejouer",
            );
        }
        None => {}
    }
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(version) = update::ready() {
        line += &format!(
            "\n{} {version} {}",
            t("Version", "La version"),
            t(
                "is ready: it starts next time",
                "est prête : elle démarre la prochaine fois"
            )
        );
    }
    **text = line;
}
