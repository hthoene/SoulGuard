//! `/soulguard why`: what SoulGuard would decide about the block or being in the crosshairs, and
//! which region and flag decide it. The plugin asks the same questions its handlers ask; here
//! the answers become text.

use soulguard_core::decide::{Step, Why};
use soulguard_core::set::RegionNo;
use soulguard_core::view::World;
use soulkit::arguments;
use soulkit::command::caller::OnlinePlayer;
use soulkit::command::kind::Choice;
use soulkit::command::{Optional, Outcome, Sender, Switch};
use soulkit::message::Message;
use soulkit::pos::BlockPos;

use super::SOULGUARD;
use crate::player::{Whom, myself};
use crate::{Answer, Call, Command, Effect, SoulGuard, look};

/// What somebody could do to what they see.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    /// Breaking the block.
    Break,
    /// Placing a block against it.
    Place,
    /// A right click with what is in the hand.
    Use,
    /// Hitting the being.
    Hurt,
}

impl Asked {
    /// All of them, in the order of the answer.
    pub const ALL: [Self; 4] = [Self::Break, Self::Place, Self::Use, Self::Hurt];

    fn name(self) -> Message {
        Message::new(match self {
            Self::Break => "admin.why.break",
            Self::Place => "admin.why.place",
            Self::Use => "admin.why.use",
            Self::Hurt => "admin.why.hurt",
        })
    }
}

/// What to explain.
#[derive(Clone, Debug, PartialEq)]
pub struct Question {
    /// Whether this player may do it.
    pub player: OnlinePlayer,
    /// Whose crosshairs count, by UUID.
    pub eyes: u128,
    /// What; `None`: everything that can be done to what is there.
    pub asked: Option<Asked>,
}

/// What is in the crosshairs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sight {
    /// The name of the block or being, such as `minecraft:stone`.
    pub what: String,
    /// Where it is.
    pub at: BlockPos,
}

/// The answer to one question.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    /// What was asked.
    pub asked: Asked,
    /// What was decided; `None` if it does nothing anybody asks for.
    pub decided: Option<Decided>,
    /// The build permission the player lacks for it.
    pub lacks: Option<String>,
}

/// A decision with the way to it.
#[derive(Clone, Debug, PartialEq)]
pub struct Decided {
    /// Everything that was looked at, one after the other.
    pub steps: Vec<Step>,
    /// Whether it may be.
    pub answer: Result<(), Why>,
    /// Whether the player may all the same: by a permission, or because a setting excepts it.
    pub is_excepted: bool,
}

arguments! {
    struct Input for SoulGuard {
        player: Option<Vec<OnlinePlayer>> = Optional(Whom),
        action: Option<Asked> = Optional(ACTION),
        through_them: bool = Switch('t'),
    }
}

const ACTION: Choice<Asked> = Choice(&[
    (&["break"], Asked::Break),
    (&["place"], Asked::Place),
    (&["use", "interact"], Asked::Use),
    (&["hurt", "damage"], Asked::Hurt),
]);

pub const COMMAND: Command = Command::new(&["why"], "soulguard.debug", |given, call| {
    let input = Input::read(given)?;
    ask(call, input.player.as_deref(), input.action, input.through_them)
})
.within(&SOULGUARD)
.text("admin.why")
.takes(Input::PARAMS);

/// Without a player the sender asks about themselves. With `through_them` the crosshairs are
/// those of the player.
pub(super) fn ask(
    call: &Call<'_>,
    named: Option<&[OnlinePlayer]>,
    asked: Option<Asked>,
    through_them: bool,
) -> Answer {
    let player = match named {
        None => myself(call)?,
        Some([only]) => only.clone(),
        Some(several) => {
            let names = several.iter().map(|player| look::said(&*player.name));
            let names = look::list(names, "player.nobody");
            return Err(Message::new("admin.why.several").arg(names).into());
        }
    };
    let eyes = match call.sender() {
        _ if through_them => player.id,
        Sender::Player(own) => own,
        _ => return Err(Message::new("admin.why.needs-eyes").into()),
    };
    Ok(Outcome::Own(Effect::Why(Question {
        player,
        eyes,
        asked,
    })))
}

/// The answers as text.
pub fn explain(world: &World, player: &str, sight: &Sight, found: &[Found]) -> Vec<Message> {
    let at = format!("{}, {}, {}", sight.at.x, sight.at.y, sight.at.z);
    let title = Message::new("admin.why.title")
        .arg(&*sight.what)
        .arg(at)
        .arg(&*world.name)
        .arg(player);
    let mut lines = vec![look::heading(title)];
    for Found {
        asked,
        decided,
        lacks,
    } in found
    {
        let lack = lacks.as_ref().map(|node| {
            let line = Message::new("admin.why.lacks").arg(player).arg(look::said(&**node));
            look::warning(Message::join([Message::text("  "), line]))
        });
        let label = look::label(asked.name());
        let Some(decided) = decided else {
            lines.push(Message::new("admin.why.line").arg(label).arg(Message::new("admin.why.nothing-to-ask")));
            lines.extend(lack);
            continue;
        };
        let mut reasons: Vec<_> = decided
            .steps
            .iter()
            .filter_map(|step| reason(world, *step))
            .collect();
        let last = match (reasons.pop(), decided.answer) {
            (_, Err(Why::Closed)) => Message::new("admin.why.closed"),
            (Some(last), _) => last,
            (None, _) => Message::new("admin.why.unset"),
        };
        let answer = match decided.answer {
            Ok(()) => look::value(Message::new("admin.why.yes")),
            Err(_) => look::warning(Message::new("admin.why.no")),
        };
        let answer = Message::join([answer, Message::text(" "), last]);
        lines.push(Message::new("admin.why.line").arg(label).arg(answer));
        // What was looked at before says why nothing else decided.
        let before = reasons.into_iter().map(|reason| {
            look::hint(Message::join([Message::text("  "), reason]))
        });
        lines.extend(before);
        if decided.answer.is_err() && decided.is_excepted {
            let line = Message::new("admin.why.excepted").arg(player);
            lines.push(look::hint(Message::join([Message::text("  "), line])));
        }
        lines.extend(lack);
    }
    lines
}

/// What a step says; `None` for a flag nobody has set.
fn reason(world: &World, step: Step) -> Option<Message> {
    let region = |number: RegionNo| {
        let region = world.regions.get(number);
        let id = region.map_or("?", |region| region.id.as_str());
        let priority = region.map_or(0, |region| region.priority);
        Message::new("admin.why.region")
            .arg(look::said(id))
            .arg(priority)
    };
    Some(match step {
        Step::Unset(_) => return None,
        Step::Setting => Message::new("admin.why.setting"),
        Step::Unprotected => Message::new("admin.why.unprotected"),
        Step::Passthrough(number) => Message::new("admin.why.passthrough").arg(region(number)),
        Step::Member(number) => Message::new("admin.why.member").arg(region(number)),
        Step::NotMember(number) => Message::new("admin.why.not-member").arg(region(number)),
        Step::Flag {
            flag,
            state,
            region: here,
            from,
        } => {
            let line = |key| {
                Message::new(key)
                    .arg(look::said(flag.name()))
                    .arg(look::value(state.name()))
                    .arg(region(here))
            };
            if here == from {
                line("admin.why.flag")
            } else {
                line("admin.why.flag-from").arg(region(from))
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use soulguard_core::decide::Protection;
    use soulkit::command::Caller as _;
    use soulkit_protect::{Action, Case, Subject, What};

    use super::*;
    use crate::testing::{Town, effect, english, lines};

    fn question(line: &str, town: &Town) -> Question {
        match effect(line, &town.anna()) {
            Some(Effect::Why(question)) => question,
            other => panic!("{line}: {other:?}"),
        }
    }

    #[test]
    fn it_asks_for_a_player_and_an_action() {
        let town = Town::new();
        let [anna, ben] = town.anna().players().try_into().unwrap();
        let expected = |player: &OnlinePlayer, eyes, asked| Question {
            player: player.clone(),
            eyes,
            asked,
        };
        let use_it = Some(Asked::Use);
        for (line, question_of) in [
            ("why", expected(&anna, 1, None)),
            ("why break", expected(&anna, 1, Some(Asked::Break))),
            ("why ben", expected(&ben, 1, None)),
            ("why ben interact -t", expected(&ben, 2, use_it)),
            ("debug testinteract", expected(&anna, 1, use_it)),
            ("debug testdamage Ben", expected(&ben, 1, Some(Asked::Hurt))),
            ("debug testplace -t ben", expected(&ben, 2, Some(Asked::Place))),
        ] {
            assert_eq!(question(&format!("/soulguard {line}"), &town), question_of, "{line}");
        }
        assert_eq!(
            lines("/soulguard why *", &town.anna()),
            ["One player at a time, not Anna, Ben."]
        );
        assert_eq!(
            lines("/soulguard why Ben", &town.console()),
            ["Only players have crosshairs. -t takes those of the player named."]
        );
    }

    #[test]
    fn it_names_region_flag_and_priority() {
        let town = Town::new();
        town.region("town", 0, 9);
        town.region("inn", 0, 5);
        for line in ["setpriority inn 5", "setparent inn town", "flag town pvp deny"] {
            lines(&format!("/rg {line}"), &town.anna());
        }
        let explained = |action, is_excepted| {
            town.look(|world| {
                let at = BlockPos::new(1, 1, 1);
                let mut case = Case::new(action, What::Nothing);
                case.subject = Subject::Player(2);
                let (steps, answer) = Protection::new(world, &town).explain(&case, at);
                let what = "minecraft:stone".to_owned();
                let decided = Some(Decided { steps, answer, is_excepted });
                let found = [Found { asked: Asked::Break, decided, lacks: None }];
                let lines = explain(world, "Ben", &Sight { what, at }, &found);
                lines.iter().map(|line| english().text(line)).collect::<Vec<_>>()
            })
        };
        assert_eq!(
            explained(Action::Break, false),
            [
                "minecraft:stone at 1, 1, 1 in world, for Ben",
                "Break: no. Not a member of inn (priority 5).",
            ]
        );
        assert_eq!(
            explained(Action::HurtPlayer, false)[1],
            "Break: no. pvp is deny in inn (priority 5), which has it from town (priority 0)."
        );
        assert_eq!(
            explained(Action::Break, true)[2],
            "  It happens all the same: regions do not hold Ben up here, or a setting makes an exception."
        );
        lines("/rg addmember inn Ben", &town.anna());
        assert_eq!(explained(Action::Break, false)[1], "Break: yes. A member of inn (priority 5).");
        lines("/rg flag inn block-break deny", &town.anna());
        assert_eq!(
            explained(Action::Break, false)[1],
            "Break: no. block-break is deny in inn (priority 5)."
        );
        town.close();
        assert_eq!(
            explained(Action::Break, false)[1],
            "Break: no. The regions of this world could not be read, so everything is refused."
        );
    }
}
