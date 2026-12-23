//! A player for tests: `player <port> <name> [<address>]`. Does what the lines on stdin say and
//! prints what the server sends, each line with the time in µs since 1970. The address is what the
//! player says to have connected to.
//!
//! - `/<command>`
//! - `slot <0-8>`, `look <yaw> <pitch>`
//! - `use main|off`: a right click in the air
//! - `click main|off <dx> <dy> <dz>`: a right click on the block so far from the feet
//! - `against main|off <dx> <dy> <dz> <side>`: the same on another side than the top: 0 bottom, 2 north,
//!   3 south, 4 west, 5 east
//! - `break <dx> <dy> <dz>`: a left click on it
//! - `touch main|off <id>`, `hit <id>`: a right or left click on a being
//! - `sneak on|off`
//! - `drop`: throws one of what the hand holds
//! - `smash <blocks> <id>`: a left click on a being while falling from so far above
//! - `fall <blocks>`: from so far above to the feet
//! - `walk <dx> <dz> <steps>`: so far with each step, one per tick
//! - `drive <x> <y> <z>`: the vehicle the player steers is there now
//! - `say <text>`, `respawn`

use std::io::{BufRead as _, ErrorKind};
use std::net::TcpStream;
use std::str::FromStr;
use std::sync::mpsc::{TryRecvError, channel};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use soulshale_protocol::chat::LastSeenUpdate;
use soulshale_protocol::client::{ClientError, TestClient};
use soulshale_protocol::codec::{DecodeLimited as _, Reader};
use soulshale_protocol::ids::play::clientbound;
use soulshale_protocol::packets::handshake::Intent;
use soulshale_protocol::packets::play::serverbound::{self as to, DigAction, Hand, MoveFlags};
use soulshale_protocol::sets::ClientboundPlay as From;
use soulshale_protocol::text::Component;
use soulshale_protocol::types::{BlockPos, LpVec3, Vec3};

/// So long a line may wait while the server sends nothing.
const PATIENCE: Duration = Duration::from_millis(2);
const TICK: Duration = Duration::from_millis(50);

struct Player {
    client: TestClient<TcpStream>,
    at: [f64; 3],
    look: [f32; 2],
    sequence: i32,
    sneaks: bool,
    walk: Walk,
}

/// The steps a player still has to take.
struct Walk {
    step: [f64; 2],
    left: u32,
    next: Instant,
}

fn say(what: &str) {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    println!("{} {what}", now.as_micros());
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
            ["walk", dx, dz, steps] => {
                self.walk = Walk {
                    step: [number(dx), number(dz)],
                    left: number(steps),
                    next: Instant::now(),
                };
                Ok(())
            }
            ["drive", x, y, z] => {
                self.client.send(&to::MoveVehicle {
                    x: number(x),
                    y: number(y),
                    z: number(z),
                    y_rot,
                    x_rot,
                    on_ground: true,
                })?;
                self.client.send(&to::ClientTickEnd)
            }
            ["say", ..] => self.client.send(&to::Chat {
                message: line["say ".len()..].into(),
                timestamp: 0,
                salt: 0,
                signature: None,
                last_seen: LastSeenUpdate::default(),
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
            Ok(From::BlockChangedAck(_)) => say("done"),
            Ok(From::AddEntity(being)) => {
                say(&format!("being {} {:032x}", being.entity_id, being.uuid.0));
            }
            Ok(From::PlayerChat(message)) => say(&format!("heard {}", message.content)),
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
                let mut text = |kind: &str| {
                    let text = Component::decode_limited(&mut rest, 1 << 21).unwrap();
                    say(&format!("{kind} {}", text.plain()));
                };
                match id {
                    Ok(clientbound::LEVEL_PARTICLES) => say("particles"),
                    Ok(clientbound::OPEN_SCREEN | clientbound::OPEN_SIGN_EDITOR) => say("screen"),
                    Ok(clientbound::SET_TITLE_TEXT) => text("title"),
                    Ok(clientbound::SET_SUBTITLE_TEXT) => text("subtitle"),
                    _ => {}
                }
            }
        }
        Ok(())
    }
}

fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    let (port, name, address) = match &arguments[..] {
        [_, port, name] => (port, name, "localhost"),
        [_, port, name, address] => (port, name, &**address),
        _ => panic!("usage: player <port> <name> [<address>]"),
    };
    let port = number(port);
    let stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream.set_nodelay(true).unwrap();
    let mut client = TestClient::new(stream);
    client.handshake(address, port, Intent::Login).unwrap();
    client.login(name, None).unwrap();
    client.configure().unwrap();
    let stream = client.stream_mut();
    stream.set_read_timeout(Some(PATIENCE)).unwrap();
    let mut player = Player {
        client,
        at: [0.0; 3],
        look: [0.0; 2],
        sequence: 0,
        sneaks: false,
        walk: Walk {
            step: [0.0; 2],
            left: 0,
            next: Instant::now(),
        },
    };

    let (sender, lines) = channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            sender.send(line.unwrap()).unwrap();
        }
    });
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
