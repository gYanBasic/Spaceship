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
//! is the host's game, in `Shared::mirror`. What the player does reaches the host through `NetInput`: the input module
//! fills it (until it does, what `Game::held[me]` holds is sent, without the parts it points at).
use std::net::{SocketAddr, ToSocketAddrs, UdpSocket};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use bevy::prelude::*;
use bevy_renet::netcode::{
    ClientAuthentication, NetcodeClientPlugin, NetcodeClientTransport, NetcodeServerPlugin, NetcodeServerTransport,
    ServerAuthentication, ServerConfig,
};
use bevy_renet::renet::{ChannelConfig, ClientId, ConnectionConfig, SendType};
use bevy_renet::{RenetClient, RenetClientPlugin, RenetReceive, RenetServer, RenetServerPlugin};
use sim::drive::Held;
use sim::net::{Intent, Mirror, Seen, ToHost, by_id, command, encode_state, read_intent};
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
    /// how many of `sim.events` were already there at the end of the last frame (so each is passed on once, whether
    /// or not something else drains them)
    pub mark: usize,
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
        host.mark = 0;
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
    let sim = &mut game.sim;
    if sim.events.len() < h.mark {
        h.mark = 0; // drained (or the sim was reset) since
    }
    let fresh = &sim.events[h.mark..];
    for s in h.slots.iter_mut().flatten() {
        s.events.extend_from_slice(fresh);
    }
    h.mark = sim.events.len();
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

/// The end of the frame: whatever is in `sim.events` now has been passed on.
fn host_mark(mut host: ResMut<Hosting>, game: Res<Game>) {
    host.mark = game.sim.events.len();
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

// ================================================================ the plugin
pub struct NetPlugin;

impl Plugin for NetPlugin {
    fn build(&self, app: &mut App) {
        let mode = app.world().get_resource::<NetMode>().cloned().unwrap_or_default();
        app.insert_resource(mode.clone());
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
                    )
                    .add_systems(Last, host_mark.run_if(resource_exists::<Game>));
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
                    .add_systems(Last, client_retry);
            }
        }
    }
}
