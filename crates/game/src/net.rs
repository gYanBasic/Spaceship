//! A shared game over UDP (renet + bevy_renet), the Rust form of tools/host-run.mjs and main.js's NET path.
//!
//! The host's game is the server: it runs `play::Game` as always (its own player is crew member `Game::me`), and
//! every `EVERY` fixed steps it sends each other player `sim::net::encode_state` for them, on a reliable ordered
//! channel (the state is sent as changes against what each player already has, so nothing may be lost). Each player
//! sends what they hold down every frame on an unreliable channel (the latest wins) and their presses and commands on
//! a reliable one; the host writes them into `Game::held[c]`, `Game::drivers[c].press` and `sim::net::command`.
//! A joining player keeps a `Shared` resource: the `Mirror` the view draws, and the timing to draw it between two
//! messages.
//!
//! As in the JS host, the crew is fixed when the game starts (`Cfg::players`): a player who joins takes the first free
//! crew member, a player who leaves leaves their fighter standing still, and a full game turns newcomers away.
//!
//! Add `NetPlugin` with a `NetMode` resource. In Host mode, add it before `PlayPlugin` so it can make room for a
//! second player (`Start` with fewer than 2 players gets 2). In Join mode the local `Game` is paused: what is drawn
//! is the host's game, in `Shared::mirror` (the view reads it in play::view::sync; the ship, its overlay and the page
//! through `Live`), and the host's events are handed out through `Game::events`, each once, as the local steps' would
//! be. What the player does reaches the host through `NetInput`: play::input fills it (until it does, what
//! `Game::held[me]` holds is sent, without the parts it points at).
//!
//! `NetShots` (main.rs `--shots <dir>` with `--host` or `--join`): pictures of the window from the app itself, then
//! exit, for test runs.
use std::net::{SocketAddr, ToSocketAddrs, UdpSocket};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use bevy_renet::netcode::{
    ClientAuthentication, NetcodeClientPlugin, NetcodeClientTransport, NetcodeServerPlugin, NetcodeServerTransport,
    ServerAuthentication, ServerConfig,
};
use bevy_renet::renet::{ChannelConfig, ClientId, ConnectionConfig, SendType};
use bevy_renet::{RenetClient, RenetClientPlugin, RenetReceive, RenetServer, RenetServerPlugin};
use sim::drive::Held;
use sim::map::{Machine, ShipMap};
use sim::math::V3;
use sim::net::{Intent, Mirror, Seen, ToHost, by_id, command, encode_state, read_intent};
use sim::systems::Systems;
use sim::{Event, Sim};

use crate::play::{Game, Play, Start};

/// The port a host listens on when none is given (the JS host's).
pub const PORT: u16 = 8080;
/// steps between two messages: 120 / 4 = 30 a second
pub const EVERY: u64 = 4;
/// a player this far behind on receiving gets no new message until they catch up
const FULL: usize = 1 << 20;
/// "VoxClash": only this game's players and hosts talk to each other
const PROTOCOL: u64 = 0x566f_7843_6c61_7368;

/// Where a host listens (its port may have been picked by the system: port 0).
#[derive(Resource, Clone, Copy, Debug)]
pub struct HostAt(pub SocketAddr);

/// The channels, host to player and player to host.
pub mod ch {
    /// host to player: the state messages, reliable and in order
    pub const STATE: u8 = 0;
    /// host to player: a line of text (JSON `{ "say": ... }`), as the JS host sent
    pub const SAY: u8 = 1;
    /// player to host: what is held down this moment (JSON `{ "t": "in", ... }`); unreliable, the latest wins
    pub const HELD: u8 = 0;
    /// player to host: presses and commands, reliable and in order
    pub const ORDER: u8 = 1;
}
/// What the state channel may hold unacknowledged before renet gives up on the player.
const STATE_MEMORY: usize = 16 << 20;

/// The channels as renet wants them (both ends must use the same).
pub fn connection_config() -> ConnectionConfig {
    let reliable = SendType::ReliableOrdered {
        resend_time: Duration::from_millis(200),
    };
    ConnectionConfig {
        // the first message carries every part's cubes (100 to 150 KB): let it go out in a frame or two
        available_bytes_per_tick: 256_000,
        server_channels_config: vec![
            ChannelConfig {
                channel_id: ch::STATE,
                max_memory_usage_bytes: STATE_MEMORY,
                send_type: reliable.clone(),
            },
            ChannelConfig {
                channel_id: ch::SAY,
                max_memory_usage_bytes: 1 << 20,
                send_type: reliable.clone(),
            },
        ],
        client_channels_config: vec![
            ChannelConfig {
                channel_id: ch::HELD,
                max_memory_usage_bytes: 1 << 20,
                send_type: SendType::Unreliable,
            },
            ChannelConfig {
                channel_id: ch::ORDER,
                max_memory_usage_bytes: 1 << 20,
                send_type: reliable,
            },
        ],
    }
}

/// How this window plays: alone, hosting a shared game, or in someone else's.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub enum NetMode {
    #[default]
    Solo,
    Host {
        port: u16,
    },
    /// `addr`: host:port, or a bare host (PORT)
    Join {
        addr: String,
    },
}

fn now() -> Duration {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default()
}
/// "host:port" or "host" as a socket address.
pub fn resolve(addr: &str) -> Option<SocketAddr> {
    let with_port = if addr.contains(':') {
        addr.to_string()
    } else {
        format!("{addr}:{PORT}")
    };
    with_port.to_socket_addrs().ok()?.next()
}

// ================================================================ what the window shows
/// The game this window shows, read only: its own sim, or, for a player in someone else's game, the host's as the
/// mirror has it. The ship's rooms, its overlay, its conduits and the page read the game through this, so they work
/// the same on both (main.js did it by making `sim` a Mirror on a player's page).
#[derive(Clone, Copy)]
pub enum Live<'a> {
    Sim(&'a Game),
    Net(&'a Mirror),
}

impl<'a> Live<'a> {
    /// The mirror when this window plays in someone else's game, else the local sim.
    pub fn of(game: &'a Game, shared: Option<&'a Shared>) -> Live<'a> {
        match shared {
            Some(s) => Live::Net(&s.mirror),
            None => Live::Sim(game),
        }
    }
    /// A player in someone else's game.
    pub fn joined(self) -> bool {
        matches!(self, Live::Net(_))
    }
    pub fn map(self) -> Option<&'a ShipMap> {
        match self {
            Live::Sim(g) => g.sim.map.as_ref(),
            Live::Net(m) => m.map.as_ref(),
        }
    }
    pub fn systems(self) -> Option<&'a Systems> {
        match self {
            Live::Sim(g) => g.sim.systems.as_ref(),
            Live::Net(m) => m.systems.as_ref(),
        }
    }
    /// The ship's machines, in data order.
    pub fn machines(self) -> &'a [Machine] {
        match self {
            Live::Sim(g) => &g.sim.machines,
            Live::Net(m) => &m.machines,
        }
    }
    /// The game's clock (on a player's window, between the host's last two messages).
    pub fn time(self) -> f64 {
        match self {
            Live::Sim(g) => g.sim.time,
            Live::Net(m) => m.time,
        }
    }
    /// The crew member this window plays.
    pub fn me(self) -> usize {
        match self {
            Live::Sim(g) => g.me,
            Live::Net(m) => m.me,
        }
    }
    /// arena | ship | deep | hall
    pub fn map_name(self) -> &'a str {
        match self {
            Live::Sim(g) => &g.sim.cfg.map,
            Live::Net(m) => &m.map_name,
        }
    }
    /// Where the fighter this window plays stands.
    pub fn my_pos(self) -> Option<V3> {
        match self {
            Live::Sim(g) => g.sim.crew.get(g.me).map(|c| c.f.pos),
            Live::Net(m) => m.crew.get(m.me).map(|c| c.f.pos),
        }
    }
    /// The weapon of the fighter this window plays.
    pub fn arm(self) -> &'static str {
        match self {
            Live::Sim(g) => g.sim.crew.get(g.me).map_or("sword", |c| c.f.arm),
            Live::Net(m) => m
                .crew
                .get(m.me)
                .and_then(|c| sim::arms::arm_named(&c.f.arm))
                .unwrap_or("sword"),
        }
    }
    /// The stroke in force: the fighter's own, or the setting.
    pub fn stroke(self) -> String {
        match self {
            Live::Sim(g) => g
                .sim
                .crew
                .get(g.me)
                .and_then(|c| c.f.stroke)
                .map(str::to_string)
                .unwrap_or_else(|| g.sim.cfg.stroke.clone()),
            Live::Net(m) => m
                .crew
                .get(m.me)
                .and_then(|c| c.f.stroke.clone())
                .unwrap_or_else(|| m.cfg.stroke.clone()),
        }
    }
    /// How firmly the fighter this window plays is held by robots (1: grabbed).
    pub fn held(self) -> f64 {
        match self {
            Live::Sim(g) => g.sim.crew.get(g.me).map_or(0.0, |c| c.f.held),
            Live::Net(m) => m.crew.get(m.me).map_or(0.0, |c| c.f.held),
        }
    }
    /// The giant: whether it stands, its health and its full health.
    pub fn giant(self) -> (bool, f64, f64) {
        match self {
            Live::Sim(g) => (g.sim.monster.alive, g.sim.monster.hp, g.sim.monster.full),
            Live::Net(m) => (m.monster.alive, m.monster.hp, m.monster.full),
        }
    }
}

// ================================================================ host
/// One connected player: who, which crew member, what they have, and what happened since their last message.
pub struct Slot {
    pub client: ClientId,
    pub seen: Seen,
    pub events: Vec<Event>,
    /// bytes and messages sent since the last report
    pub bytes: usize,
    pub sent: usize,
}

/// The host's side: a slot per crew member (the host's own, `Game::me`, is never given away).
#[derive(Resource, Default)]
pub struct Hosting {
    pub slots: Vec<Option<Slot>>,
    /// the step the last messages went out at
    pub last: u64,
    /// players turned away, and when to let go of them (after the line saying why has had time to arrive)
    pub turned: Vec<(ClientId, f64)>,
    /// steps and their cost since the last report
    pub steps: u64,
    pub since: f64,
}

/// A line of text for a player, as the JS host sent it.
fn say(server: &mut RenetServer, client: ClientId, text: &str) {
    let o = serde_json::json!({ "say": text });
    server.send_message(client, ch::SAY, o.to_string().into_bytes());
}

fn start_host(port: u16, app: &mut App) -> Result<(), String> {
    let socket = UdpSocket::bind(("0.0.0.0", port)).map_err(|e| format!("cannot listen on port {port}: {e}"))?;
    let addr = socket.local_addr().map_err(|e| e.to_string())?;
    let config = ServerConfig {
        current_time: now(),
        max_clients: 16,
        protocol_id: PROTOCOL,
        public_addresses: vec![addr],
        authentication: ServerAuthentication::Unsecure,
    };
    let transport = NetcodeServerTransport::new(config, socket).map_err(|e| e.to_string())?;
    app.insert_resource(RenetServer::new(connection_config()))
        .insert_resource(transport)
        .insert_resource(HostAt(addr));
    info!("VoxelClash host: udp port {}", addr.port());
    Ok(())
}

/// Players come and go; then what each one sends is written into the game, before the fixed steps.
fn host_receive(
    mut server: ResMut<RenetServer>,
    mut host: ResMut<Hosting>,
    mut game: ResMut<Game>,
    time: Res<Time<Real>>,
) {
    let (g, host) = (&mut *game, &mut *host);
    let n = g.sim.crew.len();
    host.slots.resize_with(n.max(host.slots.len()), || None);
    let clock = time.elapsed_secs_f64();
    // let go of the players turned away
    host.turned.retain(|&(c, at)| {
        if clock >= at {
            server.disconnect(c);
            false
        } else {
            true
        }
    });
    // who left
    for i in 0..host.slots.len() {
        let Some(s) = &host.slots[i] else { continue };
        if server.is_connected(s.client) {
            continue;
        }
        host.slots[i] = None;
        info!("player {} left", i + 1);
        // the fighter stays where it is and stops: nobody steers it now
        if i < n {
            g.held[i] = Held {
                aim: g.sim.crew[i].f.aim,
                ..Held::default()
            };
        }
    }
    // who joined
    for client in server.clients_id() {
        let known =
            host.slots.iter().flatten().any(|s| s.client == client) || host.turned.iter().any(|&(c, _)| c == client);
        if known {
            continue;
        }
        let free = (0..n).find(|&i| i != g.me && host.slots[i].is_none());
        let Some(i) = free else {
            say(&mut server, client, &format!("The game is full ({n} players)"));
            host.turned.push((client, clock + 0.5));
            continue;
        };
        host.slots[i] = Some(Slot {
            client,
            seen: Seen::new(),
            events: Vec::new(),
            bytes: 0,
            sent: 0,
        });
        info!("player {} joined (client {client})", i + 1);
        say(&mut server, client, &format!("You are player {}", i + 1));
    }
    // what they send
    let ids = by_id(&g.sim);
    let mut reset = false;
    for i in 0..host.slots.len().min(n) {
        let Some(client) = host.slots[i].as_ref().map(|s| s.client) else {
            continue;
        };
        while let Some(b) = server.receive_message(client, ch::HELD) {
            if let Some(ToHost::In(o)) = ToHost::from_bytes(&b) {
                g.held[i] = read_intent(&o, &ids);
            }
        }
        while let Some(b) = server.receive_message(client, ch::ORDER) {
            match ToHost::from_bytes(&b) {
                Some(ToHost::In(o)) => g.held[i] = read_intent(&o, &ids),
                Some(ToHost::Press { k, rmb }) => {
                    g.sim.bind(i);
                    g.drivers[i].press(&mut g.sim, &k, Some(rmb));
                    g.sim.bind(g.me);
                }
                Some(ToHost::Cmd { k, v }) => reset |= command(&mut g.sim, &mut g.drivers, i, &k, &v),
                None => {}
            }
        }
    }
    if reset {
        // ids start again from 1 after a reset: every player gets everything anew
        for s in host.slots.iter_mut().flatten() {
            s.seen.forget();
        }
        host.last = g.sim.tick;
    }
}

/// After the fixed steps: what happened goes into every player's queue, and every EVERY steps each player is sent
/// what they lack.
fn host_send(
    mut server: ResMut<RenetServer>,
    mut host: ResMut<Hosting>,
    mut game: ResMut<Game>,
    time: Res<Time<Real>>,
) {
    let h = &mut *host;
    let g = &mut *game;
    for s in h.slots.iter_mut().flatten() {
        s.events.extend_from_slice(&g.events);
    }
    let sim = &mut g.sim;
    if sim.tick < h.last {
        h.last = sim.tick;
    }
    if sim.tick < h.last + EVERY {
        report(h, sim, &time);
        return;
    }
    h.steps += sim.tick - h.last;
    h.last = sim.tick;
    for (i, slot) in h.slots.iter_mut().enumerate() {
        let Some(s) = slot else { continue };
        if !server.is_connected(s.client) || server.channel_available_memory(s.client, ch::STATE) + FULL < STATE_MEMORY
        {
            continue;
        }
        let buf = encode_state(sim, i, &mut s.seen, &s.events);
        s.events.clear();
        s.bytes += buf.len();
        s.sent += 1;
        server.send_message(s.client, ch::STATE, buf);
    }
    report(h, sim, &time);
}

/// Every 5 s: steps a second, parts, and what each player is sent.
fn report(h: &mut Hosting, sim: &Sim, time: &Time<Real>) {
    h.since += time.delta_secs_f64();
    if h.since < 5.0 {
        return;
    }
    let secs = h.since;
    h.since = 0.0;
    if h.steps == 0 {
        return;
    }
    let who: Vec<String> = h
        .slots
        .iter()
        .enumerate()
        .filter_map(|(i, s)| {
            let s = s.as_ref()?;
            Some(format!(
                "p{} {:.1} KB/s ({:.1} KB each)",
                i + 1,
                s.bytes as f64 / secs / 1024.0,
                s.bytes as f64 / s.sent.max(1) as f64 / 1024.0
            ))
        })
        .collect();
    info!(
        "{:.0} steps/s, parts {} | {}",
        h.steps as f64 / secs,
        sim.parts.len(),
        who.join(", ")
    );
    h.steps = 0;
    for s in h.slots.iter_mut().flatten() {
        s.bytes = 0;
        s.sent = 0;
    }
}

// ================================================================ player
/// What this player sends the host: what is held down now (sent every frame) and the presses and commands not yet
/// sent. The input module fills it; `own` says it does (otherwise `Game::held[me]` is sent).
#[derive(Resource, Default, Debug)]
pub struct NetInput {
    pub intent: Intent,
    /// attack | q | bash | dodge ..., and whether the right button was down
    pub presses: Vec<(String, bool)>,
    /// equip | stroke | respawn | gravity | foe | reset, and its value
    pub cmds: Vec<(String, serde_json::Value)>,
    pub own: bool,
}

/// The host's game as this player has it, and when its messages came.
#[derive(Resource)]
pub struct Shared {
    pub mirror: Mirror,
    /// when the last message came (real seconds), and the time between two, smoothed
    pub got: f64,
    pub gap: f64,
    pub msgs: usize,
    pub bytes: usize,
    /// the size of the last message
    pub last: usize,
    /// the sizes of the messages that came this frame
    pub came: Vec<usize>,
    /// lines the host said
    pub said: Vec<String>,
    /// where the host is
    pub addr: SocketAddr,
    /// when to try again after losing the host
    pub retry: Option<f64>,
}

fn connect(addr: SocketAddr) -> Result<(RenetClient, NetcodeClientTransport), String> {
    let socket = UdpSocket::bind(("0.0.0.0", 0)).map_err(|e| e.to_string())?;
    let t = now();
    let auth = ClientAuthentication::Unsecure {
        protocol_id: PROTOCOL,
        client_id: t.as_nanos() as u64,
        server_addr: addr,
        user_data: None,
    };
    let transport = NetcodeClientTransport::new(t, auth, socket).map_err(|e| e.to_string())?;
    Ok((RenetClient::new(connection_config()), transport))
}

fn start_join(addr: &str, app: &mut App) -> Result<(), String> {
    let at = resolve(addr).ok_or_else(|| format!("cannot find the host {addr}"))?;
    let (client, transport) = connect(at)?;
    app.insert_resource(client)
        .insert_resource(transport)
        .insert_resource(Shared {
            mirror: Mirror::new(),
            got: 0.0,
            gap: EVERY as f64 * sim::core::DT,
            msgs: 0,
            bytes: 0,
            last: 0,
            came: Vec::new(),
            said: Vec::new(),
            addr: at,
            retry: None,
        });
    info!("joining the host at {at}");
    Ok(())
}

/// The host's messages into the mirror.
fn client_receive(mut client: ResMut<RenetClient>, mut shared: ResMut<Shared>, time: Res<Time<Real>>) {
    while let Some(b) = client.receive_message(ch::SAY) {
        let line = serde_json::from_slice::<serde_json::Value>(&b)
            .ok()
            .and_then(|o| o.get("say").and_then(|s| s.as_str()).map(str::to_string));
        if let Some(line) = line {
            info!("host: {line}");
            shared.said.push(line);
        }
    }
    let now = time.elapsed_secs_f64();
    shared.came.clear();
    while let Some(b) = client.receive_message(ch::STATE) {
        let s = &mut *shared;
        s.came.push(b.len());
        if s.mirror.ready {
            s.gap += ((now - s.got).min(0.2) - s.gap) * 0.1;
        }
        s.got = now;
        s.msgs += 1;
        s.bytes += b.len();
        s.last = b.len();
        if let Err(e) = s.mirror.apply(&b) {
            warn!("a broken message from the host: {e}");
        }
    }
    // where things are between the last two messages
    let s = &mut *shared;
    if s.mirror.ready {
        let a = ((now - s.got) / s.gap.max(1e-3)).min(1.0);
        s.mirror.at(a);
    }
}

/// Until the input module fills NetInput, send what the local game holds for this player (no part ids: they would
/// name the local sim's parts, not the host's).
fn held_to_intent(game: Option<Res<Game>>, mut input: ResMut<NetInput>) {
    let Some(game) = game else { return };
    if input.own {
        return;
    }
    let Some(h) = game.held.get(game.me) else { return };
    input.intent = Intent {
        wish: Some(h.wish.to_array()),
        aim: Some(h.aim.to_array()),
        at: h.at.map(|v| v.to_array()),
        on: 0,
        mark: 0,
        hover: 0,
        rmb: h.rmb,
        lmb: h.lmb,
        held: h.held,
        q: h.q,
    };
}

/// What this player holds, every frame, and their presses and commands, once each.
fn client_send(mut client: ResMut<RenetClient>, mut input: ResMut<NetInput>) {
    if !client.is_connected() {
        return;
    }
    client.send_message(ch::HELD, ToHost::In(input.intent.clone()).to_bytes());
    for (k, rmb) in input.presses.drain(..) {
        client.send_message(ch::ORDER, ToHost::Press { k, rmb }.to_bytes());
    }
    for (k, v) in input.cmds.drain(..) {
        client.send_message(ch::ORDER, ToHost::Cmd { k, v }.to_bytes());
    }
}

/// Lost the host: try again a second later, with a fresh mirror.
fn client_retry(mut commands: Commands, client: Res<RenetClient>, mut shared: ResMut<Shared>, time: Res<Time<Real>>) {
    if !client.is_disconnected() {
        return;
    }
    let now = time.elapsed_secs_f64();
    let Some(at) = shared.retry else {
        warn!("lost the host ({:?}), trying again", client.disconnect_reason());
        shared.retry = Some(now + 1.0);
        return;
    };
    if now < at {
        return;
    }
    shared.retry = None;
    match connect(shared.addr) {
        Ok((c, t)) => {
            commands.insert_resource(c);
            commands.insert_resource(t);
            shared.mirror = Mirror::new();
        }
        Err(e) => {
            warn!("cannot reach the host: {e}");
            shared.retry = Some(now + 1.0);
        }
    }
}

/// A player in someone else's game does not step its own.
fn pause_local(game: Option<ResMut<Game>>) {
    if let Some(mut g) = game {
        g.paused = true;
    }
}

/// What happened in the host's game since the last frame, handed out as the local steps' events are: in
/// `Game::events`, after the (paused) fixed steps have cleared it, so the view, the sound, the lines and the clock each
/// see every event once.
fn mirror_events(game: Option<ResMut<Game>>, mut shared: ResMut<Shared>) {
    let Some(mut game) = game else { return };
    let g = &mut *game;
    g.events.clear();
    g.events.append(&mut shared.mirror.events);
}

/// Pictures of the window for test runs (main.rs `--shots <dir>` with `--host` or `--join`): `count` of them spread
/// over `secs` seconds of play (on a player's window, counted from the host's first message), then the app exits.
#[derive(Resource, Clone, Debug)]
pub struct NetShots {
    pub dir: std::path::PathBuf,
    pub secs: f64,
    pub count: usize,
    /// when play began (real seconds), and how many pictures are taken
    pub from: Option<f64>,
    pub taken: usize,
    /// --burst N: instead of the four pictures, at each of a few zooms N consecutive frames with the camera still and
    /// N with it turning slowly, saved as {who}-{map}-z{zoom}-b{k}.png, to find flicker by diffing them
    pub burst: u32,
}

impl NetShots {
    pub fn new(dir: std::path::PathBuf, secs: f64) -> NetShots {
        NetShots {
            dir,
            secs,
            count: 4,
            from: None,
            taken: 0,
            burst: 0,
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn net_shots(
    mut commands: Commands,
    mut shots: ResMut<NetShots>,
    mode: Res<NetMode>,
    shared: Option<Res<Shared>>,
    time: Res<Time<Real>>,
    mut exit: MessageWriter<AppExit>,
    mut frames: Local<u64>,
    script: Option<Res<crate::play::input::Script>>,
    mut tour_end: Local<f64>,
) {
    let now = time.elapsed_secs_f64();
    if shots.from.is_some() {
        *frames += 1;
    }
    if shots.from.is_none() {
        // a player waits for the host's game to arrive; a host waits for its window to settle
        let ready = shared.as_ref().is_none_or(|s| s.mirror.ready);
        if !ready || now < 1.0 {
            return;
        }
        shots.from = Some(now);
    }
    let t = now - shots.from.unwrap_or(now);
    if shots.burst > 0 {
        return;
    }
    // the bot's tour of the great hall: a picture as it passes each mark on the route, then out
    if let Some(tour) = script.as_ref().and_then(|s| s.tour.clone()) {
        let who = match &*mode {
            NetMode::Join { .. } => "join",
            NetMode::Host { .. } => "host",
            NetMode::Solo => "solo",
        };
        if let Some(&(at, name)) = tour.marks.get(shots.taken) {
            if tour.done >= at {
                let path = shots.dir.join(format!("{who}-tour-{}-{name}.png", shots.taken + 1));
                info!("picture {} ({:.0} m along the route)", path.display(), tour.done);
                commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
                shots.taken += 1;
                *tour_end = now;
            }
            return;
        }
        if now - *tour_end > 1.5 {
            let line = format!("{:.1} fps over {t:.1} s of play (the tour)", *frames as f64 / t.max(1e-3));
            info!("{line}");
            println!("{line}");
            exit.write(AppExit::Success);
        }
        return;
    }
    if shots.taken < shots.count {
        let at = shots.secs * (shots.taken + 1) as f64 / (shots.count + 1) as f64;
        if t < at {
            return;
        }
        let who = match &*mode {
            NetMode::Join { .. } => "join",
            NetMode::Host { .. } => "host",
            NetMode::Solo => "solo",
        };
        let map = shared
            .as_ref()
            .map_or(String::new(), |s| format!("-{}", s.mirror.map_name));
        let path = shots.dir.join(format!("{who}{map}-{}.png", shots.taken + 1));
        info!("picture {}", path.display());
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
        shots.taken += 1;
        return;
    }
    // a second for the last picture to be written
    if t >= shots
        .secs
        .max(shots.secs * shots.count as f64 / (shots.count + 1) as f64 + 1.0)
    {
        // the window runs free while taking pictures, so this is the real frame rate
        let line = format!("{:.1} fps over {t:.1} s of play", *frames as f64 / t.max(1e-3));
        info!("{line}");
        println!("{line}");
        exit.write(AppExit::Success);
    }
}

/// The burst (see NetShots::burst): after 3 s of play, for each zoom: 60 frames to settle, then the frames.
#[allow(clippy::too_many_arguments)]
fn net_burst(
    mut commands: Commands,
    shots: Res<NetShots>,
    mode: Res<NetMode>,
    mut cam: ResMut<crate::play::view::cam::Cam>,
    seen: Res<crate::play::view::Seen>,
    mut exit: MessageWriter<AppExit>,
    mut step: Local<(u32, u32, f32)>,
    mut on: Local<String>,
) {
    if shots.from.is_none() {
        return;
    }
    let n = shots.burst;
    // the map the window shows; a change (the host's map arriving) starts the burst over
    let map = seen.map.clone();
    if *on != map {
        *on = map.clone();
        *step = (0, 0, 0.0);
    }
    let zooms: &[f32] = if map == "hall" { &[40.0, 90.0, 200.0] } else { &[27.0, 46.0] };
    // step: (zoom index, frame within it, the turn it started at)
    let (zi, f, _) = *step;
    // let the place and its reflections settle first; the turn the game gave the camera is the still one
    let settle = if zi == 0 { 180 } else { 60 };
    if zi == 0 && f < settle {
        step.2 = cam.turn;
    }
    if zi as usize >= zooms.len() {
        if f > 30 {
            exit.write(AppExit::Success);
        }
        step.1 += 1;
        return;
    }
    cam.zoom = zooms[zi as usize];
    let k = f.saturating_sub(settle);
    if f >= settle {
        cam.turn = step.2 + if k >= n { 0.0015 * (k - n + 1) as f32 } else { 0.0 };
    }
    if f >= settle && k < 2 * n {
        let who = match &*mode {
            NetMode::Join { .. } => "join",
            NetMode::Host { .. } => "host",
            NetMode::Solo => "solo",
        };
        let path = shots.dir.join(format!("{who}-{map}-z{:.0}-b{k:02}.png", zooms[zi as usize]));
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
    }
    step.1 += 1;
    if k >= 2 * n {
        *step = (zi + 1, 0, step.2);
        cam.turn = step.2;
    }
}

// ================================================================ the plugin
pub struct NetPlugin;

impl Plugin for NetPlugin {
    fn build(&self, app: &mut App) {
        let mode = app.world().get_resource::<NetMode>().cloned().unwrap_or_default();
        app.insert_resource(mode.clone());
        if app.world().contains_resource::<NetShots>() {
            app.add_systems(Last, (net_shots, net_burst.run_if(|s: Res<NetShots>| s.burst > 0)));
        }
        match mode {
            NetMode::Solo => {}
            NetMode::Host { port } => {
                // a shared game needs a crew member for someone else (the JS host started with 2)
                if let Some(mut start) = app.world_mut().get_resource_mut::<Start>()
                    && start.0.players < 2
                {
                    start.0.players = 2;
                }
                if app.world().contains_resource::<Game>() {
                    warn!("NetPlugin added after PlayPlugin: the crew stays as Start made it");
                }
                if let Err(e) = start_host(port, app) {
                    error!("{e}");
                    return;
                }
                app.add_plugins((RenetServerPlugin, NetcodeServerPlugin))
                    .init_resource::<Hosting>()
                    .add_systems(
                        Update,
                        (
                            host_receive.before(Play::Step),
                            host_send.after(Play::Step).before(Play::Sync),
                        )
                            .run_if(resource_exists::<Game>),
                    );
            }
            NetMode::Join { addr } => {
                if let Err(e) = start_join(&addr, app) {
                    error!("{e}");
                    return;
                }
                app.add_plugins((RenetClientPlugin, NetcodeClientPlugin))
                    .init_resource::<NetInput>()
                    .add_systems(Startup, pause_local)
                    .add_systems(PreUpdate, client_receive.after(RenetReceive))
                    .add_systems(
                        Update,
                        (held_to_intent, client_send)
                            .chain()
                            .after(Play::Input)
                            .before(Play::Step),
                    )
                    .add_systems(Update, mirror_events.after(Play::Step).before(Play::Sync))
                    .add_systems(Last, client_retry);
            }
        }
    }
}
