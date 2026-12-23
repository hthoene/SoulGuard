//! A player for tests: `player <port> <name>`. Does what the lines on stdin say and prints what the
//! server sends, each line with the time in µs since 1970.
//!
//! - `/<command>`
//! - `slot <0-8>`, `look <yaw> <pitch>`
//! - `use main|off`: a right click in the air
//! - `click main|off <dx> <dy> <dz>`: a right click on the block so far from the feet
//! - `against main|off <dx> <dy> <dz> <side>`: the same on another side than the top: 0 bottom, 2 north,
//!   3 south, 4 west, 5 east
//! - `break <dx> <dy> <dz>`: a left click on it
//! - `touch main|off <id>`, `hit <id>`: a right or left click on a being
//! - `sneak on|off`, `respawn`

use std::io::{BufRead as _, ErrorKind};
use std::net::TcpStream;
use std::str::FromStr;
use std::sync::mpsc::{TryRecvError, channel};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use soulshale_protocol::client::{ClientError, TestClient};
use soulshale_protocol::codec::Reader;
use soulshale_protocol::ids::play::clientbound;
use soulshale_protocol::packets::handshake::Intent;
use soulshale_protocol::packets::play::serverbound::{self as to, DigAction, Hand, MoveFlags};
use soulshale_protocol::sets::ClientboundPlay as From;
use soulshale_protocol::types::{BlockPos, LpVec3, Vec3};

/// So long a line may wait while the server sends nothing.
const PATIENCE: Duration = Duration::from_millis(2);

struct Player {
    client: TestClient<TcpStream>,
    at: [f64; 3],
    look: [f32; 2],
    sequence: i32,
    sneaks: bool,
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
            ["respawn"] => self.client.send(&to::ClientCommand {
                action: to::ClientCommandAction::PerformRespawn,
            }),
            ["sneak", how] => {
                self.sneaks = how == "on";
                self.client.send(&to::PlayerInput(to::Input {
                    shift: self.sneaks,
                    ..to::Input::default()
                }))
            }
            _ => {
                let command = line
                    .strip_prefix('/')
                    .expect("a command begins with a slash");
                let command = command.into();
                self.client.send(&to::ChatCommand { command })
            }
        }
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
            Ok(From::Disconnect(why)) => {
                say(&format!("kicked {why:?}"));
                std::process::exit(1);
            }
            _ => match Reader::new(packet).varint() {
                Ok(clientbound::LEVEL_PARTICLES) => say("particles"),
                Ok(clientbound::OPEN_SCREEN | clientbound::OPEN_SIGN_EDITOR) => say("screen"),
                _ => {}
            },
        }
        Ok(())
    }
}

fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    let [_, port, name] = &arguments[..] else {
        panic!("usage: player <port> <name>");
    };
    let port = number(port);
    let stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream.set_nodelay(true).unwrap();
    let mut client = TestClient::new(stream);
    client.handshake("localhost", port, Intent::Login).unwrap();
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
        match player.client.recv_raw() {
            Ok(packet) => player.hear(&packet).unwrap(),
            Err(ClientError::Io(e))
                if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(e) => return say(&format!("lost {e}")),
        }
    }
}
