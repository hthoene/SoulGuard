//! `docs/reference.md`: written from the descriptions of everything, and compared with them.

use soulguard_core::flag::{Default, Entries, Flag, Group, Kind, Note, State};
use soulguard_core::settings::Settings;
use soulkit::testing::{Reference, code};

use crate::testing::english;
use crate::{COMMANDS, Command, admin, player, region};

/// The areas of [`COMMANDS`] in the order of the page.
const AREAS: [(&str, &str, &[&Command]); 5] = [
    (
        "Regions",
        "`-w <world>` names another world than one's own.",
        region::COMMANDS,
    ),
    (
        "Players",
        "Each of them exists below `/soulguard` as well, such as `/soulguard heal`, in case another \
         plugin has the word.",
        player::COMMANDS,
    ),
    ("Fire", "These, too, exist below `/soulguard`.", admin::FIRE),
    ("Lag", "It exists below `/soulguard`, too.", admin::LAG),
    ("SoulGuard itself", "", admin::COMMANDS),
];

/// The permissions that belong to no command.
const EXTRA: &[(&str, &str)] = &[
    (
        "soulguard.auto-invincible",
        "God mode from joining on, with the setting `auto-invincible`.",
    ),
    (
        "soulguard.build",
        "With `.block.place.<block>` and the like behind it: placing, breaking, using and hurting \
         where `build-permission-nodes.enable` is true. See [below](#build-permissions).",
    ),
    (
        "soulguard.god.other",
        "`/god` and `/ungod` for other players.",
    ),
    (
        "soulguard.god.override-regions",
        "Keeping god mode where the flag `invincible` or `godmode` is deny.",
    ),
    ("soulguard.heal.other", "`/heal` for other players."),
    (
        "soulguard.notify",
        "Hearing who enters and leaves regions with `notify-enter` and `notify-leave`, and what \
         blacklists note with `notify`.",
    ),
    (
        "soulguard.override.lighter",
        "Lighting fires in spite of `ignition.block-lighter`.",
    ),
    (
        "soulguard.override.potions",
        "The potions of `gameplay.block-potions`.",
    ),
    (
        "soulguard.region.bypass.<world>",
        "Not being held up by the regions of this world. `/rg bypass` switches it off and on.",
    ),
    (
        "soulguard.region.flag.flags",
        "With `.<flag>.<value>` behind it, such as `soulguard.region.flag.flags.use.deny`, and \
         together with the next one: giving regions only this value of this flag. The value is in \
         lower case, without spaces, dots and commas, and `unset` for taking the flag away. A \
         region's name can follow. Flags that run commands always need it, also for whoever may \
         change all flags of the region; for them `.<flag>` is enough.",
    ),
    (
        "soulguard.region.flag.regions",
        "Changing the flags for which one has the permission above.",
    ),
    (
        "soulguard.region.list.own",
        "`/rg list` for one's own regions.",
    ),
    (
        "soulguard.region.locationoverride",
        "Places outside of the region for the flags `spawn` and `teleport`, in spite of \
         `regions.location-flags-only-inside-regions`.",
    ),
    ("soulguard.region.teleportcenter", "`/rg teleport -c`."),
    (
        "soulguard.region.unlimited",
        "Claims of any size and number.",
    ),
    (
        "soulguard.region.wand",
        "Asking with the region wand which regions are at a block.",
    ),
    ("soulguard.slay.other", "`/slay` for other players."),
    (
        "soulguard.worldedit.bypass",
        "Changing blocks with SoulEdit and other editing tools where the flag `worldedit` is deny. \
         `/rg bypass` switches it off and on as well.",
    ),
];

const ABOUT: &str = "\
Every command, permission, flag and setting of SoulGuard. How they work together is in the
[specification](specification.md).

`<name>` has to be typed, `[name]` can be left out, `[name=2]` counts as 2 then, and of `[name…]`
there can be several. Switches such as `-w` can stand anywhere, several together as `-ab`.";

const PERMISSIONS: &str = "\
Operators have all of them, unless `op-permissions` is false; nobody else has any.

A permission for a command that is about one region holds for all regions. For a single one, put its
name behind it: `soulguard.region.info.inn`, `soulguard.region.info.own.inn` if it shall hold only
for owners of the region, `soulguard.region.info.member.inn` for its members and owners. Whether
`soulguard.*` or `soulguard.region.info.own.*` give everything below depends on the plugin for
permissions.

### Build permissions

With `build-permission-nodes.enable = true` players need a permission for each kind of block, being
and item, whether a region is there or not. Names are those of the game, without `minecraft:`.

| Permission | For |
|---|---|
| `soulguard.build.block.place.<block>` | Placing it. Lava, water and fire are blocks, too: `lava`, `water`, `fire`. |
| `soulguard.build.block.remove.<block>` | Breaking it, or taking it away with a bucket. |
| `soulguard.build.block.interact.<block>` | Clicking a block that reacts, changing it with an item, such as a hoe or bone meal, and stepping on plates and the like. |
| `soulguard.build.entity.place.<type>` | Placing boats, minecarts, armour stands, frames, paintings and the like, and letting a being out of a spawn egg. |
| `soulguard.build.entity.remove.<type>` | Breaking frames, paintings and leash knots. |
| `soulguard.build.entity.interact.<type>` | A right click on it that does something, also getting on. |
| `soulguard.build.entity.damage.<type>` | Hurting it, also with arrows and potions, and hitting boats, minecarts and armour stands. Other players are `player`. |
| `soulguard.build.item.use.<item>` | A right click with an item that is no block, unless it opens or switches what was clicked. |

The last two words can change places: `soulguard.build.block.stone.place` is the same as
`soulguard.build.block.place.stone`. Some deeds are two: lighting a fire needs `item.use.flint_and_steel`
and `block.place.fire`, placing a boat `item.use.oak_boat` and `entity.place.oak_boat`.
`/soulguard why` names the permission that is missing.";

const FLAGS: &str = "\
`/rg flag <region> <flag> <value>` sets one, without a value it is taken away. `-g` says for whom it
holds: `all`, `members`, `owners`, `nonmembers` or `nonowners`.

\"Members\" as the default means: members and owners may do it in a region, everybody outside of
regions.";

const SETTINGS: &str = "\
They are in `plugins/soulguard/config.toml`; `/soulguard reload` reads them again. What differs in
one world goes into `plugins/soulguard/worlds/<world>/config.toml`, under the same names.";

fn value(flag: Flag) -> &'static str {
    match flag.kind() {
        Kind::Place if flag.is_extra() => "`here`, `x,y,z` or `world,x,y,z`",
        Kind::State => "`allow`, `deny`",
        Kind::Switch => "`true`, `false`",
        Kind::Whole => "a whole number",
        Kind::Decimal => "a number",
        Kind::Text => "a text",
        Kind::Time => "`0` to `24000`, or `+n` and `-n` from the world's time",
        Kind::GameMode => "a game mode",
        Kind::Weather => "`clear`, `rain`",
        Kind::Place => "`here`, or `x,y,z`",
        Kind::Glide => "`allow`, `deny`, `force`",
        Kind::List(Entries::Effects) => {
            "`<effect> [strength] [particles]`, several with commas between them; strength 0 is level I"
        }
        Kind::List(Entries::EffectNames) => "status effects, with commas",
        Kind::Level => "`<number> XP`, or `<number> %placeholder%`",
        Kind::Permission => "a permission",
        Kind::Count => "a whole number from 0 on",
        Kind::List(Entries::Names) => "names, with commas",
        Kind::List(Entries::Beings) => "types of beings, with commas",
        Kind::List(Entries::Mobs) => {
            "types of beings, `ALL`, `ALL_HOSTILE`, `ALL_NEUTRAL` or `ALL_PEACEFUL`, with commas"
        }
        Kind::List(Entries::Blocks) => "blocks and tags such as `#logs`, with commas",
        Kind::List(Entries::Items) => "items and tags such as `#swords`, with commas",
        Kind::List(Entries::Disabled) => {
            "`MACE`, `FIREWORK_ROCKET`, `WIND_CHARGE`, `TOTEM_OF_UNDYING`, `TRIDENT`, `GOAT_HORN`, `SPEAR` for all spears or a single one such as `IRON_SPEAR`, with commas"
        }
        Kind::List(Entries::Thrown) => {
            "`EGG`, `SNOWBALL`, `ENDER_PEARL`, `EXPERIENCE_BOTTLE`, with commas"
        }
        Kind::List(Entries::Benches) => {
            "`ALL`, `ANVIL`, `CARTOGRAPHY`, `CRAFT`, `ENDER`, `GRINDSTONE`, `LOOM`, `SMITHING`, `STONECUTTER`, with commas"
        }
        Kind::List(Entries::Commands) => "commands, with commas",
        Kind::List(Entries::Lines) => {
            "commands, with commas; one with a comma in it in double quotes"
        }
        Kind::List(Entries::Repeats { .. }) => {
            "`<seconds> <command>`, several with commas between them"
        }
        Kind::List(Entries::Sounds) => {
            "`<sound> <ticks> [source] [volume] [pitch]`, several with commas between them; `-1` plays it once"
        }
    }
}

fn default(flag: Flag) -> String {
    match flag.default() {
        Default::Build => "members".to_owned(),
        Default::State(State::Allow) => code("allow"),
        Default::State(State::Deny) => code("deny"),
        Default::Switch(value) => code(&value.to_string()),
        Default::Whole(value) => code(&value.to_string()),
        Default::Decimal(value) => code(&value.to_string()),
        Default::OurText => "SoulGuard's text".to_owned(),
        Default::Text(text) => code(text),
        Default::Nothing => "none".to_owned(),
    }
}

fn about(flag: Flag) -> String {
    let group = match flag.group() {
        Group::All => String::new(),
        group => format!(
            " Holds for {} unless `-g` says otherwise.",
            code(group.name())
        ),
    };
    let note = match flag.note() {
        Some(Note::HighFrequency) => " Only with `regions.high-frequency-flags`.",
        Some(Note::Waits) => " **Does nothing yet:** Soulshale does not tell plugins about it.",
        None => "",
    };
    format!("{}{group}{note}", flag.help())
}

#[test]
fn the_reference_is_up_to_date() {
    let listed: usize = AREAS.iter().map(|(_, _, commands)| commands.len()).sum();
    assert_eq!(listed, COMMANDS.concat().len(), "an area is missing");

    let english = english();
    let mut page = Reference::new("Reference", ABOUT, &english);
    for (title, about, commands) in AREAS {
        page.section(title, about);
        // A second way to type a command is told in the sentence above.
        let only_way = |command: &&Command| {
            command.group != Some(&admin::SOULGUARD) || title == "SoulGuard itself"
        };
        page.commands(commands.iter().copied().filter(only_way));
    }

    page.section("Permissions", PERMISSIONS);
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    page.permissions(COMMANDS, EXTRA, "soulguard", format!("{root}/crates"));

    page.section("Flags", FLAGS);
    let rows = Flag::ours().map(|flag| {
        let values = value(flag).to_owned();
        [code(flag.name()), values, default(flag), about(flag)]
    });
    page.table(["Flag", "Values", "Default", "What it is about"], rows);

    page.section("Settings", SETTINGS);
    page.settings::<Settings>();
    page.check(format!("{root}/docs/reference.md"));
}
