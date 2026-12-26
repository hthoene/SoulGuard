//! Points the compass of a single player to a place, for `/locate`.

use soulkit::message::Message;
use soulkit_server::Reply;
use soulkit_server::sdk::{
    ErrorCode, Location, Owner, Player, Result, Uuid, World, raw, scheduler,
};

use crate::names;

/// Points the compass of `who` to the block where `to` is now, or to the spawn of the world `who`
/// is in, then answers. The world has to be asked where its spawn is, so that answer can come a
/// tick later.
pub fn point(who: u128, to: Option<u128>, reply: Reply) -> Result<()> {
    let own = Player::new(Uuid::from_u128(who));
    if let Some(to) = to {
        let Ok(at) = Player::new(Uuid::from_u128(to)).position() else {
            reply.send(vec![Message::new("player.locate.gone")]);
            return Ok(());
        };
        let place = Location {
            world: at.world,
            pos: at.pos,
            yaw: at.yaw,
            pitch: at.pitch,
        };
        let done = Message::new("player.locate.done").arg(names::known(to).unwrap_or_default());
        return answer(own.set_compass_target(&place), done, &reply);
    }
    let world = own.position()?.world;
    let spawn = || Message::new("player.locate.spawn");
    if raw::server::respawn_world().is_ok_and(|spawn| World(spawn) == World(world)) {
        return answer(own.reset_compass_target(), spawn(), &reply);
    }
    scheduler::run_on(Owner::World(world), 0, move |ctx| {
        let at = ctx.world(world).spawn_point()?;
        answer(own.set_compass_target(&at), spawn(), &reply)
    })?;
    Ok(())
}

fn answer(pointed: Result<()>, done: Message, reply: &Reply) -> Result<()> {
    let line = match pointed {
        Ok(()) => done,
        Err(error) if error.code() == ErrorCode::Unsupported => {
            Message::new("player.locate.unsupported")
        }
        Err(error) => return Err(error),
    };
    reply.send(vec![line]);
    Ok(())
}
