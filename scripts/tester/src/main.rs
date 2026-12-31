//! A player for tests: `player <port> <name> [<address> [<count>]]`. Does what the lines on stdin say and
//! prints what the server sends, each line with the time in µs since 1970. The address is what the
//! player says to have connected to. With a count, so many players `<name>0`, `<name>1` … do the
//! same; they only say `ready` once all are there, and `walked`.
//!
//! - `/<command>`
//! - `slot <0-8>`, `look <yaw> <pitch>`
//! - `use main|off`: a right click in the air
//! - `click main|off <dx> <dy> <dz>`: a right click on the block so far from the feet
//! - `against main|off <dx> <dy> <dz> <side>`: the same on another side than the top: 0 bottom, 2 north,
//!   3 south, 4 west, 5 east
//! - `break <dx> <dy> <dz>`: a left click on it
//! - `touch main|off <id>`, `hit <id>`: a right or left click on a being
//! - `jab`: a left click with a spear, at whatever is in its reach
//! - `take <slot>`: a shift click in the menu that was opened last
//! - `swap <slot> <0-8>`: a number key over a slot of the open menu
//! - `sneak on|off`
//! - `drop`: throws one of what the hand holds
//! - `release`: stops using the item, which throws a trident
//! - `smash <blocks> <id>`: a left click on a being while falling from so far above
//! - `fall <blocks>`: from so far above to the feet
//! - `hover <blocks>`: stays so far above the feet; `glide`: opens the elytra there
//! - `walk <dx> <dz> <steps>`: so far with each step, one per tick
//! - `drive <x> <y> <z>`: the vehicle the player steers is there now
//! - `ride <y> <dx> <dz> <steps>`: the same as `walk` with this vehicle, at this height
//! - `pick <slot>`: a left click on a slot of the open menu, -999 for outside of it
//! - `speak <locale>`: the player's language is this one from now on, such as `en_gb`
//! - `close`: closes the menu; the next one is the player's own
//! - `copy <slot>`: puts the item the server gave last into a slot, as the creative inventory does
//! - `say <text>`, `respawn`
//! - `settle`: says `settled` once the server has dealt with everything before
//!
//! Of the items in a menu that opens it prints `name <slot> <JSON>` and `lore <slot> <JSON>`, a line of
//! the lore each, and `items` behind the last one.

use std::io::{BufRead as _, ErrorKind};
use std::net::TcpStream;
use std::str::FromStr;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use soulshale_protocol::chat::LastSeenUpdate;
use soulshale_protocol::client::{ClientError, TestClient};
use soulshale_protocol::codec::{Decode as _, DecodeLimited as _, Reader};
use soulshale_protocol::components::{TYPE_COUNT, ids};
use soulshale_protocol::ids::play::clientbound;
use soulshale_protocol::item::{ItemStack, registry_entry_name};
use soulshale_protocol::packets::common::ClientInfo;
use soulshale_protocol::packets::handshake::Intent;
use soulshale_protocol::packets::play::clientbound::{SetPlayerTeam, TeamAction};
use soulshale_protocol::packets::play::serverbound::{
    self as to, DigAction, Hand, MoveFlags, PlayerAction,
};
use soulshale_protocol::sets::ClientboundPlay as From;
use soulshale_protocol::text::Component;
use soulshale_protocol::types::{BlockPos, Identifier, LpVec3, Vec3};

/// So long a line may wait while the server sends nothing.
const PATIENCE: Duration = Duration::from_millis(2);
/// The same for each of many players.
const PATIENCE_OF_MANY: Duration = Duration::from_millis(25);
const TICK: Duration = Duration::from_millis(50);

struct Player {
    client: TestClient<TcpStream>,
    /// The number the player has for the server.
    id: i32,
    at: [f64; 3],
    look: [f32; 2],
    sequence: i32,
    sneaks: bool,
    walk: Walk,
    /// The number of the menu the server opened last.
    menu: i32,
    /// What the server put into a slot last.
    given: ItemStack,
}

/// The steps a player still has to take.
struct Walk {
    /// The height of the vehicle, for a player who rides.
    ridden: Option<f64>,
    step: [f64; 2],
    left: u32,
    next: Instant,
}

/// Whether one of many speaks here, whose words nobody needs.
static IS_QUIET: AtomicBool = AtomicBool::new(false);

fn say(what: &str) {
    if IS_QUIET.load(Relaxed) && !matches!(what, "ready" | "walked") {
        return;
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    println!("{} {what}", now.as_micros());
}

/// The texts on an item of a menu, as the client gets them.
fn show(slot: usize, item: &ItemStack) {
    let text = |kind: &str, from: &mut Reader<'_>| {
        let text = Component::decode_limited(from, 1 << 21).unwrap();
        say(&format!("{kind} {slot} {}", text.to_json_string()));
    };
    if let Some(name) = item.component(ids::CUSTOM_NAME) {
        text("name", &mut Reader::new(name));
    }
    let is_lore = |id: &u16| {
        registry_entry_name("minecraft:data_component_type", (*id).into()).as_deref()
            == Some("minecraft:lore")
    };
    // The protocol has no constant for it.
    let lore = (0..).take(TYPE_COUNT).find(is_lore).unwrap();
    if let Some(lore) = item.component(lore) {
        let mut lines = Reader::new(lore);
        for _ in 0..lines.varint().unwrap() {
            text("lore", &mut lines);
        }
    }
}

fn number<T: FromStr>(word: &str) -> T {
    word.parse()
        .unwrap_or_else(|_| panic!("not a number: {word}"))
}

fn hand(word: &str) -> Hand {
    match word {
        "main" => Hand::MainHand,
        "off" => Hand::OffHand,
        _ => panic!("not a hand: {word}"),
    }
}

fn moves(LpVec3(Vec3 { x, y, z }): LpVec3) -> bool {
    [x, y, z].iter().any(|part| part.abs() > 0.0)
}

/// A right click on the middle of one side of a block.
fn click(hand: Hand, pos: BlockPos, face: u8, sequence: i32) -> to::UseItemOn {
    let at = |low, high| match face {
        f if f == low => 0.0,
        f if f == high => 1.0,
        _ => 0.5,
    };
    to::UseItemOn {
        hand,
        pos,
        face: face.into(),
        cursor_x: at(4, 5),
        cursor_y: at(0, 1),
        cursor_z: at(2, 3),
        inside: false,
        world_border_hit: false,
        sequence,
    }
}

impl Player {
    fn block(&self, [dx, dy, dz]: [&str; 3]) -> BlockPos {
        let [x, y, z] = self.at.map(|c| c.floor() as i32);
        BlockPos {
            x: x + number::<i32>(dx),
            y: y + number::<i32>(dy),
            z: z + number::<i32>(dz),
        }
    }

    fn obey(&mut self, line: &str) -> Result<(), ClientError> {
        self.sequence += 1;
        let sequence = self.sequence;
        let [y_rot, x_rot] = self.look;
        let words: Vec<&str> = line.split(' ').collect();
        match words[..] {
            ["slot", slot] => self.client.send(&to::SetCarriedItem { slot: number(slot) }),
            ["look", yaw, pitch] => {
                self.look = [number(yaw), number(pitch)];
                let [x, y, z] = self.at;
                self.client.send(&to::MovePlayerPosRot {
                    x,
                    y,
                    z,
                    y_rot: self.look[0],
                    x_rot: self.look[1],
                    flags: MoveFlags {
                        on_ground: true,
                        horizontal_collision: false,
                    },
                })?;
                self.client.send(&to::ClientTickEnd)
            }
            ["use", side] => self.client.send(&to::UseItem {
                hand: hand(side),
                sequence,
                y_rot,
                x_rot,
            }),
            ["click", side, dx, dy, dz] => {
                let on = self.block([dx, dy, dz]);
                self.client.send(&click(hand(side), on, 1, sequence))
            }
            ["against", side, dx, dy, dz, face] => {
                let on = self.block([dx, dy, dz]);
                self.client
                    .send(&click(hand(side), on, number(face), sequence))
            }
            ["break", dx, dy, dz] => self.client.send(&to::PlayerActionPacket {
                action: DigAction::StartDestroyBlock,
                pos: self.block([dx, dy, dz]),
                direction: 1,
                sequence,
            }),
            ["touch", side, id] => self.client.send(&to::Interact {
                entity_id: number(id),
                hand: hand(side),
                location: LpVec3(Vec3::new(0.0, 0.5, 0.0)),
                using_secondary_action: self.sneaks,
            }),
            ["hit", id] => self.client.send(&to::Attack {
                entity_id: number(id),
            }),
            ["jab"] => self.client.send(&to::PlayerActionPacket {
                action: DigAction::Stab,
                pos: BlockPos { x: 0, y: 0, z: 0 },
                direction: 0,
                sequence,
            }),
            ["take", slot] => self.client.send(&to::ContainerClick {
                container_id: self.menu,
                state_id: 0,
                slot: number(slot),
                button: 0,
                input: to::ContainerInput::QuickMove,
                changed: Vec::new(),
                carried: to::HashedStack { item: None },
            }),
            ["swap", slot, key] => self.client.send(&to::ContainerClick {
                container_id: self.menu,
                state_id: 0,
                slot: number(slot),
                button: number(key),
                input: to::ContainerInput::Swap,
                changed: Vec::new(),
                carried: to::HashedStack { item: None },
            }),
            ["sneak", how] => {
                self.sneaks = how == "on";
                self.client.send(&to::PlayerInput(to::Input {
                    shift: self.sneaks,
                    ..to::Input::default()
                }))
            }
            ["drop"] => self.client.send(&to::PlayerActionPacket {
                action: DigAction::DropItem,
                pos: BlockPos { x: 0, y: 0, z: 0 },
                direction: 0,
                sequence,
            }),
            ["release"] => self.client.send(&to::PlayerActionPacket {
                action: DigAction::ReleaseUseItem,
                pos: BlockPos { x: 0, y: 0, z: 0 },
                direction: 0,
                sequence,
            }),
            ["close"] => {
                let container_id = std::mem::take(&mut self.menu);
                self.client.send(&to::ContainerClose { container_id })
            }
            ["smash", height, id] => {
                let [x, y, z] = self.at;
                for up in [number(height), 0.5] {
                    self.client.send(&to::MovePlayerPos {
                        x,
                        y: y + up,
                        z,
                        flags: MoveFlags {
                            on_ground: false,
                            horizontal_collision: false,
                        },
                    })?;
                    self.client.send(&to::ClientTickEnd)?;
                }
                self.client.send(&to::Attack {
                    entity_id: number(id),
                })
            }
            ["fall", height] => {
                let [x, y, z] = self.at;
                for (up, on_ground) in [(number(height), false), (0.0, true)] {
                    self.client.send(&to::MovePlayerPos {
                        x,
                        y: y + up,
                        z,
                        flags: MoveFlags {
                            on_ground,
                            horizontal_collision: false,
                        },
                    })?;
                    self.client.send(&to::ClientTickEnd)?;
                }
                Ok(())
            }
            ["hover", height] => {
                let [x, y, z] = self.at;
                self.client.send(&to::MovePlayerPos {
                    x,
                    y: y + number::<f64>(height),
                    z,
                    flags: MoveFlags {
                        on_ground: false,
                        horizontal_collision: false,
                    },
                })?;
                self.client.send(&to::ClientTickEnd)
            }
            // The server knows by itself whose packet it is.
            ["glide"] => self.client.send(&to::PlayerCommand {
                entity_id: 0,
                action: PlayerAction::StartFallFlying,
                data: 0,
            }),
            ["walk", dx, dz, steps] => {
                self.walk = Walk {
                    ridden: None,
                    step: [number(dx), number(dz)],
                    left: number(steps),
                    next: Instant::now(),
                };
                Ok(())
            }
            ["ride", y, dx, dz, steps] => {
                self.walk = Walk {
                    ridden: Some(number(y)),
                    step: [number(dx), number(dz)],
                    left: number(steps),
                    next: Instant::now(),
                };
                Ok(())
            }
            ["drive", x, y, z] => self.drive([number(x), number(y), number(z)]),
            ["pick", slot] => self.client.send(&to::ContainerClick {
                container_id: self.menu,
                state_id: 0,
                slot: number(slot),
                button: 0,
                input: to::ContainerInput::Pickup,
                changed: Vec::new(),
                carried: to::HashedStack { item: None },
            }),
            ["speak", language] => self.client.send(&to::ClientInformation(ClientInfo {
                language: language.into(),
                ..ClientInfo::default()
            })),
            ["say", ..] => self.client.send(&to::Chat {
                message: line["say ".len()..].into(),
                timestamp: 0,
                salt: 0,
                signature: None,
                last_seen: LastSeenUpdate::default(),
            }),
            ["copy", slot] => self.client.send(&to::SetCreativeModeSlot {
                slot: number(slot),
                item: self.given.clone(),
            }),
            // The server answers it in its turn with the other packets.
            ["settle"] => self.client.send(&to::ClientCommand {
                action: to::ClientCommandAction::RequestStats,
            }),
            ["respawn"] => self.client.send(&to::ClientCommand {
                action: to::ClientCommandAction::PerformRespawn,
            }),
            _ => {
                let command = line
                    .strip_prefix('/')
                    .expect("a command begins with a slash");
                let command = command.into();
                self.client.send(&to::ChatCommand { command })
            }
        }
    }

    fn drive(&mut self, [x, y, z]: [f64; 3]) -> Result<(), ClientError> {
        let [y_rot, x_rot] = self.look;
        self.client.send(&to::MoveVehicle {
            x,
            y,
            z,
            y_rot,
            x_rot,
            on_ground: true,
        })?;
        self.client.send(&to::ClientTickEnd)
    }

    fn walk_on(&mut self) -> Result<(), ClientError> {
        if self.walk.left == 0 || Instant::now() < self.walk.next {
            return Ok(());
        }
        self.walk.left -= 1;
        self.walk.next += TICK;
        let [dx, dz] = self.walk.step;
        self.at[0] += dx;
        self.at[2] += dz;
        let [x, y, z] = self.at;
        if let Some(y) = self.walk.ridden {
            self.drive([x, y, z])?;
        } else {
            self.client.send(&to::MovePlayerPos {
                x,
                y,
                z,
                flags: MoveFlags {
                    on_ground: true,
                    horizontal_collision: false,
                },
            })?;
            self.client.send(&to::ClientTickEnd)?;
        }
        if self.walk.left == 0 {
            say("walked");
        }
        Ok(())
    }

    fn hear(&mut self, packet: &[u8]) -> Result<(), ClientError> {
        match From::decode(packet) {
            // The server sends the next chunks only after this answer.
            Ok(From::ChunkBatchFinished(_)) => self.client.send(&to::ChunkBatchReceived {
                desired_chunks_per_tick: 64.0,
            })?,
            Ok(From::KeepAlive(alive)) => self.client.send(&to::KeepAlive { id: alive.id })?,
            Ok(From::PlayerPosition(new)) => {
                let position = &new.change.position;
                let (x, y, z) = (position.x, position.y, position.z);
                self.at = [x, y, z];
                let [y_rot, x_rot] = self.look;
                self.client.send(&to::AcceptTeleportation {
                    id: new.teleport_id,
                    x,
                    y,
                    z,
                    y_rot,
                    x_rot,
                })?;
                // Without it the server ignores clicks for the first seconds.
                self.client.send(&to::PlayerLoaded {})?;
                say(&format!("at {x} {y} {z}"));
            }
            Ok(From::SystemChat(message)) => {
                for line in message.content.plain().lines() {
                    say(&format!("chat {line}"));
                }
            }
            Ok(From::BlockUpdate(one)) => {
                let BlockPos { x, y, z } = one.pos;
                say(&format!("block {x} {y} {z} {}", one.state));
            }
            Ok(From::SetDefaultSpawnPosition(to)) => {
                let BlockPos { x, y, z } = to.pos.pos;
                say(&format!("compass {} {x} {y} {z}", to.pos.dimension));
            }
            Ok(From::BlockChangedAck(_)) => say("done"),
            Ok(From::AwardStats(_)) => say("settled"),
            Ok(From::ContainerSetSlot(new)) => self.given = new.item,
            Ok(From::ContainerSetContent(new)) if new.container_id != 0 => {
                for (slot, item) in new.items.iter().enumerate() {
                    show(slot, item);
                }
                say("items");
            }
            Ok(From::SetPlayerInventory(new)) => self.given = new.item,
            Ok(From::Login(login)) => self.id = login.entity_id,
            Ok(From::SetEntityMotion(one)) if one.entity_id == self.id && moves(one.movement) => {
                say("pushed");
            }
            Ok(From::AddEntity(being)) => {
                say(&format!("being {} {:032x}", being.entity_id, being.uuid.0));
            }
            Ok(From::RemoveEntities(gone)) => {
                for id in &gone.ids.0 {
                    say(&format!("gone {id}"));
                }
            }
            // The list of players.
            Ok(From::PlayerInfoUpdate(list)) => {
                for one in list.entries.iter().filter(|one| one.profile.is_some()) {
                    say(&format!("listed {:032x}", one.id.0));
                }
            }
            Ok(From::PlayerInfoRemove(list)) => {
                for id in &list.ids {
                    say(&format!("unlisted {:032x}", id.0));
                }
            }
            Ok(From::PlayerChat(message)) => {
                say(&format!("heard {}", message.content));
                let line = message.unsigned_content;
                // What plugins add stands in the names of the type of chat.
                if let Some(after) = message.chat_type.target_name {
                    let line = line.unwrap_or_else(|| Component::text(message.content));
                    let parts = [message.chat_type.name, line, after];
                    let parts = parts.map(|part| part.to_json_string()).join(",");
                    say(&format!(r#"line {{"text":"","extra":[{parts}]}}"#));
                } else if let Some(line) = line {
                    say(&format!("line {}", line.to_json_string()));
                }
            }
            Ok(From::DisguisedChat(message)) => {
                say(&format!("heard {}", message.message.plain()));
            }
            Ok(From::GameEvent(event)) => say(&format!("event {} {}", event.event, event.param)),
            Ok(From::SetHealth(new)) => say(&format!("health {} {}", new.health, new.food)),
            Ok(From::SetTime(time)) => {
                for clock in &time.clocks {
                    say(&format!("time {} {}", clock.total_ticks, clock.rate));
                }
            }
            Ok(From::Disconnect(why)) => {
                say(&format!("kicked {why:?}"));
                std::process::exit(1);
            }
            _ => {
                let mut rest = Reader::new(packet);
                let id = rest.varint();
                if matches!(id, Ok(clientbound::OPEN_SCREEN)) {
                    self.menu = rest.varint().unwrap();
                }
                // Only sounds of a resource pack come with their name.
                if matches!(id, Ok(clientbound::SOUND)) && matches!(rest.varint(), Ok(0)) {
                    let sound = Identifier::decode(&mut rest).unwrap();
                    say(&format!("sound {sound}"));
                }
                // Nothing but the flags of a being: whether it uses what it holds.
                if let (Ok(clientbound::SET_ENTITY_DATA), [.., 8, 0, flags, 0xFF]) = (&id, packet) {
                    say(if flags & 1 == 0 { "idle" } else { "busy" });
                }
                let mut text = |kind: &str| {
                    let text = Component::decode_limited(&mut rest, 1 << 21).unwrap();
                    say(&format!("{kind} {}", text.plain()));
                };
                match id {
                    // By an explosion; one that may not push says zero. Everything else sets the motion.
                    Ok(clientbound::ADD_ENTITY_MOTION) => {
                        rest.varint().unwrap();
                        if moves(LpVec3::decode(&mut rest).unwrap()) {
                            say("pushed");
                        }
                    }
                    Ok(clientbound::LEVEL_PARTICLES) => say("particles"),
                    Ok(clientbound::OPEN_SCREEN | clientbound::OPEN_SIGN_EDITOR) => say("screen"),
                    Ok(clientbound::STOP_SOUND) => say("hush"),
                    // Which players the client has in which team, and its rule about pushing: 1 for never.
                    Ok(clientbound::SET_PLAYER_TEAM) => {
                        let team = SetPlayerTeam::decode(&mut rest).unwrap();
                        let what = match team.action {
                            TeamAction::Add(rules, who) => {
                                format!("add {} {}", rules.collision_rule, who.join(" "))
                            }
                            TeamAction::Change(rules) => format!("change {}", rules.collision_rule),
                            TeamAction::Remove => "remove".to_owned(),
                            TeamAction::Join(who) => format!("join {}", who.join(" ")),
                            TeamAction::Leave(who) => format!("leave {}", who.join(" ")),
                        };
                        say(&format!("team \"{}\" {what}", team.name));
                    }
                    Ok(clientbound::SET_TITLE_TEXT) => text("title"),
                    Ok(clientbound::SET_SUBTITLE_TEXT) => text("subtitle"),
                    _ => {}
                }
            }
        }
        Ok(())
    }
}

fn join(port: u16, name: &str, address: &str, patience: Duration) -> Player {
    let stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream.set_nodelay(true).unwrap();
    let mut client = TestClient::new(stream);
    client.handshake(address, port, Intent::Login).unwrap();
    client.login(name, None).unwrap();
    client.configure().unwrap();
    let stream = client.stream_mut();
    stream.set_read_timeout(Some(patience)).unwrap();
    Player {
        client,
        id: 0,
        at: [0.0; 3],
        look: [0.0; 2],
        sequence: 0,
        sneaks: false,
        walk: Walk {
            ridden: None,
            step: [0.0; 2],
            left: 0,
            next: Instant::now(),
        },
        menu: 0,
        given: ItemStack::EMPTY,
    }
}

/// Until there are no more lines or no server.
fn play(mut player: Player, lines: &Receiver<String>) {
    loop {
        match lines.try_recv() {
            Ok(line) => {
                say(&format!("sent {line}"));
                player.obey(&line).unwrap();
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => return,
        }
        player.walk_on().unwrap();
        match player.client.recv_raw() {
            Ok(packet) => player.hear(&packet).unwrap(),
            Err(ClientError::Io(e))
                if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(e) => return say(&format!("lost {e}")),
        }
    }
}

fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    let (port, name, address, count) = match &arguments[..] {
        [_, port, name] => (port, name, "localhost", None),
        [_, port, name, address] => (port, name, &**address, None),
        [_, port, name, address, count] => (port, name, &**address, Some(number(count))),
        _ => panic!("usage: player <port> <name> [<address> [<count>]]"),
    };
    let port = number(port);
    let mut players = Vec::new();
    let mut senders = Vec::new();
    let mut add = |player| {
        let (sender, lines) = channel();
        senders.push(sender);
        players.push(std::thread::spawn(move || play(player, &lines)));
    };
    if let Some(count) = count {
        IS_QUIET.store(true, Relaxed);
        for one in 0..count {
            add(join(
                port,
                &format!("{name}{one}"),
                address,
                PATIENCE_OF_MANY,
            ));
        }
        say("ready");
    } else {
        add(join(port, name, address, PATIENCE));
    }
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            let line = line.unwrap();
            // Whoever has lost the server hears nothing more.
            senders.retain(|sender| sender.send(line.clone()).is_ok());
        }
    });
    for player in players {
        player.join().unwrap();
    }
}
