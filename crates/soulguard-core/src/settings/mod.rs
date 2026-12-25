//! The settings of `config.toml`. A new one is an entry here; the file, its comments, its checks
//! and the defaults come from that.
//!
//! A world can have a file of its own with what differs there, [`load_world`]. A setting that
//! exists only for the whole server is named in [`ONLY_SERVER`] as well.

mod access;
mod api;
mod blacklist;
mod blocks;
mod build;
mod extra;
mod life;
mod mobs;
mod nature;
mod players;
mod weather;

use std::collections::BTreeMap;
use std::path::Path;
use std::{fs, io};

use soulkit::config::{self, ChatStyle, Choice, Id, Section as _, Switch, Table, Text, Whole};
use soulkit::files::{self, Problem};
use soulkit::message::Tone;
use soulkit::palette::{Color, Palette, Style};
use soulkit::settings;

use crate::flag::Standing;

pub use access::{HostKeys, Security};
pub use api::Api;
pub use blacklist::{Blacklisted, ConsoleLog, FileLog, Logging};
pub use blocks::{BlockSet, Blocks};
pub use build::BuildPermissionNodes;
pub use extra::{ExtraFlags, Order, Soaked, SwitchedOff};
pub use life::{Gameplay, PlayerDefaults, Trampling};
pub use mobs::Mobs;
pub use nature::{Dynamics, EventHandling, Fire, Ignition, Physics};
pub use players::PlayerDamage;
pub use weather::Weather;

/// The name of the file.
pub const FILE: &str = "config.toml";

/// The settings that exist only for the whole server. In the file of a world they are mistakes.
pub const ONLY_SERVER: &[&str] = &[
    "auto-invincible",
    "auto-invincible-group",
    "op-permissions",
    "auto-no-drowning-group",
    "host-keys",
    "security.deop-everyone-on-join",
    "security.block-in-game-op-command",
    "use-player-move-event",
    "regions.disable-bypass-by-default",
    "regions.announce-bypass-status",
    "regions.uuid-migration.perform-on-next-start",
    "regions.uuid-migration.keep-names-that-lack-uuids",
    "extra-flags.switched-off",
    "extra-flags.check-order",
    "extra-flags.allow-block-place-needs-membership",
    "extra-flags.allow-block-break-needs-membership",
    "extra-flags.waterlogged-check",
    "extra-flags.nether-portals-also-using",
    "extra-flags.max-kept-chunks",
    "extra-flags.godmode-returns",
    "api.enabled",
    "api.denied-plugins",
    "api.max-open-orders",
    "api.log-changes",
    "api.commands-from-sandbox",
    "colors.result",
    "colors.error",
    "colors.hint",
    "colors.heading",
    "colors.heading-line",
    "colors.text",
    "colors.label",
    "colors.value",
    "colors.name",
    "colors.in-answers",
    "colors.command",
    "colors.parent",
];

settings! {
    /// SoulGuard's settings. A wrong value is reported with its line, and its default stays in force.
    ///
    /// They hold for all worlds. What differs in one world goes into worlds/<world>/config.toml below
    /// this folder, under the same names; everything that is not there stays as it is here.
    pub struct Settings {
        /// Whether operators have all permissions of SoulGuard as long as a plugin for permissions says
        /// nothing about them. Only here, not for single worlds. Takes effect after a restart.
        op_permissions: bool = true => Switch,
        /// Whether a player sees a little smoke at the block or being that was refused to them.
        use_particle_effects: bool = true => Switch,
        /// Only here, not for single worlds. Whether everybody with the permission
        /// soulguard.auto-invincible has god mode from joining on.
        auto_invincible: bool = false => Switch,
        /// Only here, not for single worlds. The same for everybody in the group wg-invincible.
        auto_invincible_group: bool = false => Switch,
        /// Whether SoulGuard follows players at all. false: no entry and exit, no greetings, titles, game
        /// modes, healing, time or weather of regions. Only here, not for single worlds.
        use_player_move_event: bool = true => Switch,
        /// Whether the flags entry and exit, and those for ender pearls and chorus fruits, also hold for
        /// teleports to this world.
        use_player_teleports: bool = true => Switch,
        /// Whether everybody in the group wg-amphibious breathes under water. Only here, not for single
        /// worlds.
        auto_no_drowning_group: bool = false => Switch,
        /// Which address somebody has to join with, by name or UUID; from any other one they are sent away.
        /// For admins, so that nobody gets far with a stolen account:
        /// host-keys = { "069a79f4-44e9-4726-a5be-fca90e38aaf5" = "secret.example.com" }
        /// UUIDs are safer, since names change hands. The port does not count. Behind a proxy it is the
        /// address the proxy passes on, with an SRV record the one it leads to. Only here, not for single
        /// worlds.
        host_keys: HostKeys = HostKeys::default() => access::HOST_KEYS,
        security: Security,
        refusals: Refusals,
        protection: Protection,
        event_handling: EventHandling,
        gameplay: Gameplay,
        default: PlayerDefaults,
        physics: Physics,
        ignition: Ignition,
        fire: Fire,
        mobs: Mobs,
        player_damage: PlayerDamage,
        crops: Trampling,
        turtle_egg: Trampling,
        sniffer_egg: Trampling,
        weather: Weather,
        dynamics: Dynamics,
        blacklist: Blacklisted,
        build_permission_nodes: BuildPermissionNodes,
        regions: Regions,
        strict: Strict,
        extra_flags: ExtraFlags,
        api: Api,
        colors: Colors,
    }
    gone {
        "commands.familiar-names" => "SoulGuard answers only to its own name, /soulguard.",
    }
}

/// Where a player reads something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Show {
    /// In the chat.
    Chat,
    /// Above the hotbar.
    ActionBar,
    /// Not at all.
    Nowhere,
}

settings! {
    /// How a player learns that something was refused. The text itself is in the language files, for
    /// single regions in the flag deny-message.
    pub struct Refusals {
        /// Where the text stands: "chat", "action-bar" (above the hotbar) or "nowhere".
        show: Show = Show::Chat => Choice(&[
            ("chat", Show::Chat),
            ("action-bar", Show::ActionBar),
            ("nowhere", Show::Nowhere),
        ]),
        /// After how many thousandths of a second a player is told again at the earliest. 0: every time.
        repeat_after_ms: u32 = 500 => Whole(0, 600_000),
        /// The same for whoever keeps walking against a region they may not enter or leave.
        repeat_entry_after_ms: u32 = 2000 => Whole(0, 600_000),
    }
}

settings! {
    pub struct Protection {
        /// Whether tools, weapons and armour of players wear out.
        item_durability: bool = true => Switch,
        /// Whether nothing gives experience any more: no being, block, furnace, grindstone, bottle,
        /// catch, breeding or trade. A grindstone takes the enchantment all the same.
        disable_xp_orb_drops: bool = false => Switch,
        /// Where regions overlap, only those with the highest priority there say who is a member.
        /// Advisable for plots in a town, whose people shall not count as members of the plots.
        use_max_priority_association: bool = false => Switch,
    }
}

settings! {
    /// What is allowed by default, as admins know it from elsewhere, although it gets around regions.
    pub struct Strict {
        /// Whether a chest beside one in a region is asked there as well, since both become a double
        /// chest. Whoever breaks the half outside takes what is in it. The same for breaking a half.
        double_chests: bool = false => Switch,
        /// Whether a spawn egg aimed at water or lava needs the right to build there, as elsewhere.
        spawn_eggs_on_fluids: bool = false => Switch,
        /// Whether trading with villagers asks the flag interact.
        trading: bool = false => Switch,
        /// Whether a sponge soaks up water only where the place it lies at may break blocks. What it
        /// may not take stays.
        sponges: bool = false => Switch,
        /// Whether hoppers and hopper minecarts take up items lying around only where the place they
        /// stand at may open containers.
        hoppers_taking_items: bool = false => Switch,
        /// Whether a copper golem carries items like a hopper that stands where the golem was built.
        copper_golems: bool = false => Switch,
        /// Whether a jukebox changes its disc like a hopper below the chest above it. Does nothing
        /// yet: Soulshale does not tell when it does.
        jukeboxes: bool = false => Switch,
        /// Whether a dragon egg somebody has touched jumps only to where the place it lay at may place
        /// blocks.
        dragon_eggs: bool = false => Switch,
        /// Whether grass, mycelium, vines, mushrooms, sculk, melons and pumpkins stay on their side of a
        /// border: a region takes only what comes from a place that belongs to it.
        spreading: bool = false => Switch,
        /// Whether lighting a creeper is asked like lighting a fire: the flag lighter.
        lighting_creepers: bool = false => Switch,
        /// Whether walking into a boat or minecart moves it only if one may ride it: the flags
        /// interact and ride.
        pushing_vehicles: bool = false => Switch,
        /// Whether the flags tnt and wind-charge-burst, where they refuse, also keep an explosion from
        /// hurting and pushing anybody, and the flags of other explosions from pushing players in
        /// creative mode. Otherwise they are about blocks alone. Also whether the wind of breezes and
        /// the gust of a mace open doors and pull levers only for those who may use them.
        explosions: bool = false => Switch,
        /// Whether /rg addowner refuses players who own as many regions as they could claim with
        /// regions.max-region-count-per-player. Otherwise others can give them any number.
        limit_added_owners: bool = false => Switch,
    }
}

settings! {
    pub struct Regions {
        /// Whether there are regions. false: none are read and everything they could forbid is permitted.
        /// The files stay as they are.
        enable: bool = true => Switch,
        /// The item with which a right click on a block tells which regions are there. It needs the
        /// permission soulguard.region.wand. "air": none.
        wand: String = "minecraft:leather".to_owned() => Id,
        /// Whether regions also hold up those who have the permission to pass them, such as operators,
        /// until they type /rg bypass. Only here, not for single worlds.
        disable_bypass_by_default: bool = false => Switch,
        /// Whether those who may pass regions are told on joining if regions hold them up. Only here,
        /// not for single worlds.
        announce_bypass_status: bool = false => Switch,
        /// Whether the flags fire-spread, lava-fire, water-flow and lava-flow work. Asking for them
        /// at each step of fire and fluids costs time as soon as a region has one of them.
        high_frequency_flags: bool = false => Switch,
        /// Whether water and lava flow into a region only from places that belong to it, as with
        /// pistons. Works only together with high-frequency-flags.
        protect_against_liquid_flow: bool = false => Switch,
        /// Whether the flag of an explosion also protects beings and things, such as minecarts and
        /// armour stands, where it is deny.
        explosion_flags_block_entity_damage: bool = true => Switch,
        /// Whether a mob that attacks somebody who cannot be hurt because of the flag invincible
        /// disappears.
        invincibility_removes_mobs: bool = false => Switch,
        /// Whether mobs belong to the regions of the place where they came into the world. Otherwise
        /// it is the place where they are, so one that walks into a region counts as a member.
        use_entity_origin: bool = false => Switch,
        /// Whether nobody comes through a nether portal who would make a new one where they may not
        /// build.
        nether_portal_protection: bool = true => Switch,
        /// Whether players change blocks with SoulEdit and other editing tools only inside regions:
        /// "off" (also where no region is), "member" (only in regions they are a member or an owner
        /// of) or "owner" (only in their own). What they do by hand stays as it is.
        edits_only_inside_regions: Option<Standing> = None => Choice(&[
            ("off", None),
            ("member", Some(Standing::Member)),
            ("owner", Some(Standing::Owner)),
        ]),
        /// Whether the places of the flags spawn and teleport must lie in their region. Whoever has
        /// soulguard.region.locationoverride may set others all the same.
        location_flags_only_inside_regions: bool = false => Switch,
        /// Whether a chat message that nobody is left to receive, because of the flag receive-chat, is
        /// not sent at all. Otherwise the console and other plugins still get it.
        cancel_chat_without_recipients: bool = true => Switch,
        /// Whether the titles of regions stay as long as the game shows titles by itself. Otherwise they
        /// keep the times another plugin has set last.
        titles_always_use_default_times: bool = true => Switch,
        /// How many blocks a region can have that a player makes with /rg claim. Whoever has
        /// soulguard.region.unlimited needs to heed neither this nor the number of regions.
        max_claim_volume: u32 = 30_000 => Whole(0, u32::MAX),
        /// Whether /rg claim works only where it touches a region the player owns already.
        claim_only_inside_existing_regions: bool = false => Switch,
        /// How many regions a player can own in a world and still claim another one, by permission
        /// group. Of several groups the largest number counts, "default" for those in none of them.
        max_region_count_per_player: BTreeMap<String, u32> = default_counts()
            => Table(Whole(0, u32::MAX), 1000),
        /// The region that becomes the parent of each claimed one, "" for none. If it does not exist,
        /// nobody can claim.
        set_parent_on_claim: String = String::new() => Text,
        uuid_migration: UuidMigration,
    }
    gone {
        "region-events" => "Players are followed for other plugins whenever one listens.",
    }
}

/// The group of those in no other one.
const DEFAULT: &str = "default";
/// For them, if the settings do not say.
const DEFAULT_COUNT: u32 = 7;

fn default_counts() -> BTreeMap<String, u32> {
    BTreeMap::from([(DEFAULT.to_owned(), DEFAULT_COUNT)])
}

impl Regions {
    /// How many regions a player can own to claim another one; `is_in` says whether they are in
    /// a group, given in lower case.
    pub fn max_region_count(&self, is_in: impl Fn(&str) -> bool) -> u32 {
        let counts = &self.max_region_count_per_player;
        let groups = counts.iter().filter(|(group, _)| *group != DEFAULT);
        let mine = groups.filter(|(group, _)| is_in(&group.to_lowercase()));
        let most = mine.map(|(_, &count)| count).max();
        most.or_else(|| counts.get(DEFAULT).copied())
            .unwrap_or(DEFAULT_COUNT)
    }
}

settings! {
    /// Only here, not for single worlds. Owners and members that regions name by name instead of
    /// UUID, such as those from old files.
    pub struct UuidMigration {
        /// Whether the next start replaces the names by UUIDs, as /rg migrateuuid does. Is false again
        /// afterwards.
        perform_on_next_start: bool = false => Switch,
        /// Whether names stay that no player has. Otherwise they are removed.
        keep_names_that_lack_uuids: bool = true => Switch,
    }
}

settings! {
    /// Only here, not for single worlds. The colours of messages: black, dark_blue, dark_green,
    /// dark_aqua, dark_red, dark_purple, gold, gray, dark_gray, blue, green, aqua, red, light_purple,
    /// yellow, white, any other as "#ffaa00", or "none" for the colour of the message around it. With
    /// " bold" behind it the text is bold, such as "red bold".
    pub struct Colors {
        /// What a command has done or found.
        result: Style = Style::of(Color::LightPurple) => ChatStyle,
        /// What went wrong, warnings, and "none" and "nobody" in /rg info.
        error: Style = Style::of(Color::Red) => ChatStyle,
        /// The word in front of a refusal.
        refusal: Style = Style::of(Color::Red).bold() => ChatStyle,
        /// Hints and explanations.
        hint: Style = Style::of(Color::Gray) => ChatStyle,
        /// Titles of lists.
        heading: Style = Style::of(Color::White) => ChatStyle,
        /// The lines on both sides of a title and of the page number. "none" leaves them out.
        heading_line: Style = Style::of(Color::Yellow) => ChatStyle,
        /// What stands between the values in lists and in /rg info, and descriptions in the help.
        text: Style = Style::of(Color::White) => ChatStyle,
        /// What a value belongs to, such as "Owners" in /rg info.
        label: Style = Style::of(Color::Blue) => ChatStyle,
        /// Values in lists and in /rg info: players, corners, numbers, what a flag is set to.
        value: Style = Style::of(Color::Yellow) => ChatStyle,
        /// Names of regions, flags and commands in lists, most of them to click on.
        name: Style = Style::of(Color::Gold) => ChatStyle,
        /// Names and values in the answer of a command, such as the region that was made.
        in_answers: Style = Style::NONE => ChatStyle,
        /// Commands a message offers to type or click.
        command: Style = Style::of(Color::Aqua) => ChatStyle,
        /// The parents of a region in /rg info.
        parent: Style = Style::of(Color::Green) => ChatStyle,
    }
}

impl Colors {
    /// Which tone has which colour.
    pub const fn palette(&self) -> Palette {
        Palette::new()
            .with_style(Tone::Plain, self.result)
            .with_style(Tone::Error, self.error)
            .with_style(Tone::Alert, self.refusal)
            .with_style(Tone::Marked, self.error)
            .with_style(Tone::Quiet, self.hint)
            .with_style(Tone::Heading, self.heading)
            .with_style(Tone::Line, self.heading_line)
            .with_style(Tone::Neutral, self.text)
            .with_style(Tone::Label, self.label)
            .with_style(Tone::Value, self.value)
            .with_style(Tone::Accent, self.name)
            .with_style(Tone::Saved, self.in_answers)
            .with_style(Tone::Command, self.command)
            .with_style(Tone::Place, self.parent)
    }
}

/// Settings that count from the next start on: the server asks for commands and their permissions
/// only then.
pub const AT_START: &[&str] = &["op-permissions"];

impl Settings {
    /// Puts back what [`AT_START`] names to how it was at the start, and answers what somebody
    /// has changed of it.
    pub fn keep_from_start(&mut self, start: &Self) -> Vec<&'static str> {
        let permissions = std::mem::replace(&mut self.op_permissions, start.op_permissions);
        let changed = [permissions != start.op_permissions]
            .into_iter()
            .zip(AT_START);
        changed
            .filter(|(is_changed, _)| *is_changed)
            .map(|(_, name)| *name)
            .collect()
    }
}

/// The settings of the whole server as the file has them now. Unlike [`load`] it leaves the file
/// alone, because somebody may be editing it. Touches files.
pub fn load_again(folder: &Path) -> (Settings, Vec<Problem>) {
    config::load_part(&Settings::default(), &folder.join(FILE), FILE, &[])
}

/// The settings of the whole server from the plugin's folder; writes the file if there is none.
/// Touches files.
pub fn load(folder: &Path) -> (Settings, Vec<Problem>) {
    config::load(&folder.join(FILE), FILE)
}

/// The settings that are switched on and do nothing yet, because the server does not tell what
/// they would need.
pub fn waiting(settings: &Settings) -> impl Iterator<Item = &'static str> {
    let waiting = [(settings.strict.jukeboxes, "strict.jukeboxes")];
    waiting
        .into_iter()
        .filter(|(is_on, _)| *is_on)
        .map(|(_, name)| name)
}

/// The settings of a world from its folder. What its file does not name is as in `server`, also
/// without a file. `name` is the folder as problems name it. Touches files.
pub fn load_world(server: &Settings, folder: &Path, name: &str) -> (Settings, Vec<Problem>) {
    let name = format!("{name}/{FILE}");
    config::load_part(server, &folder.join(FILE), &name, ONLY_SERVER)
}

/// Sets `perform-on-next-start` to false in the file, since it has been performed. Answers
/// whether it is false now: a file that writes it in an unusual way is left alone. Touches files.
pub fn end_uuid_migration(folder: &Path) -> io::Result<bool> {
    const NAME: &str = "perform-on-next-start";
    let path = folder.join(FILE);
    let text = fs::read_to_string(&path)?;
    let mut new = String::with_capacity(text.len() + 1);
    for line in text.split_inclusive('\n') {
        match line.split_once('=') {
            Some((key, value))
                if key.trim_end().ends_with(NAME) && value.trim_start().starts_with("true") =>
            {
                new.extend([key, "=", &value.replacen("true", "false", 1)]);
            }
            _ => new.push_str(line),
        }
    }
    let performs = |text: &str| {
        let (settings, _) = Settings::parse(FILE, text);
        settings.regions.uuid_migration.perform_on_next_start
    };
    if performs(&new) {
        return Ok(false);
    }
    if new != text {
        // Otherwise a link would be replaced instead of the file it leads to.
        files::write(&fs::canonicalize(&path)?, new.as_bytes())?;
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use soulkit::testing::{check_settings, folder};

    use super::*;

    #[test]
    fn every_setting_is_explained_and_reads_its_own_default() {
        check_settings::<Settings>();
    }

    #[test]
    fn settings_only_for_the_server_exist() {
        let mut names = Vec::new();
        for part in Settings::default().parts("") {
            names.extend(part.entries.iter().map(|entry| {
                let name = format!("{}.{}", part.path, entry.name);
                name.trim_start_matches('.').to_owned()
            }));
        }
        for name in ONLY_SERVER.iter().chain(AT_START) {
            assert!(names.iter().any(|known| known == name), "{name}");
        }
    }

    #[test]
    fn what_is_read_at_the_start_waits_for_the_next_one() {
        let start = Settings::default();
        let mut new = start.clone();
        new.regions.high_frequency_flags = true;
        let expected = new.clone();
        assert_eq!(new.keep_from_start(&start), [""; 0]);
        new.op_permissions = false;
        assert_eq!(new.keep_from_start(&start), ["op-permissions"]);
        assert_eq!(new, expected);
    }

    #[test]
    fn the_largest_number_of_all_groups_counts() {
        let mut regions = Settings::default().regions;
        let count = |regions: &Regions, mine: &[&str]| {
            regions.max_region_count(|group| mine.contains(&group))
        };
        assert_eq!(count(&regions, &["default"]), 7);
        let counts = &mut regions.max_region_count_per_player;
        counts.extend([("Builder".to_owned(), 20), ("guest".to_owned(), 1)]);
        assert_eq!(count(&regions, &["builder", "guest"]), 20);
        // Fewer than others is possible, too.
        assert_eq!(count(&regions, &["guest"]), 1);
        regions.max_region_count_per_player.remove("default");
        assert_eq!(count(&regions, &[]), 7);
    }

    #[test]
    fn a_migration_is_performed_once() {
        let folder = folder("settings-migration");
        let (_, problems) = load(&folder);
        assert_eq!(problems, []);
        let path = folder.join(FILE);
        let text = fs::read_to_string(&path).unwrap();
        let on = text.replace("next-start = false", "next-start = true # soon");
        assert_ne!(on, text);
        fs::write(&path, &on).unwrap();
        assert!(end_uuid_migration(&folder).unwrap());
        let off = fs::read_to_string(&path).unwrap();
        assert_eq!(off, on.replace("true # soon", "false # soon"));

        let unusual = "regions = { uuid-migration = { perform-on-next-start = true } }";
        fs::write(&path, unusual).unwrap();
        assert!(!end_uuid_migration(&folder).unwrap());
        assert_eq!(fs::read_to_string(&path).unwrap(), unusual);
    }

    #[test]
    fn a_setting_that_is_gone_is_only_noted() {
        for value in ["true", "false"] {
            let folder = folder(&format!("settings-gone-{value}"));
            let text = Settings::default().text();
            let line = format!("[regions]\nregion-events = {value}\nwand = \"minecraft:stick\"");
            let old = text
                .replace("wand = \"minecraft:leather\"\n", "")
                .replace("[regions]", &line);
            fs::write(folder.join(FILE), &old).unwrap();
            let world = folder.join("worlds/world");
            fs::create_dir_all(&world).unwrap();
            fs::write(world.join(FILE), &line).unwrap();

            let (server, at_start) = load(&folder);
            let (again, at_reload) = load_again(&folder);
            let (_, in_world) = load_world(&server, &world, "worlds/world");
            assert_eq!((&server, &at_start), (&again, &at_reload));
            assert_eq!(server.regions.wand, "minecraft:stick");
            for problems in [at_start, in_world] {
                assert_eq!(problems.len(), 1, "{problems:?}");
                assert!(problems[0].is_notice() && problems[0].line.is_some());
                assert_eq!(problems[0].key, "regions.region-events");
            }
            assert_eq!(fs::read_to_string(folder.join(FILE)).unwrap(), old);
        }
    }

    #[test]
    fn the_switch_for_other_names_is_only_noted() {
        let folder = folder("settings-names");
        let text = Settings::default().text();
        let old = format!("{text}\n[commands]\nfamiliar-names = false\n");
        fs::write(folder.join(FILE), &old).unwrap();
        let (server, problems) = load(&folder);
        assert_eq!((server, problems.len()), (Settings::default(), 1));
        assert!(problems[0].is_notice() && problems[0].line.is_some());
        assert_eq!(problems[0].key, "commands.familiar-names");
        assert_eq!(fs::read_to_string(folder.join(FILE)).unwrap(), old);
    }

    #[test]
    fn a_world_differs_only_in_what_its_file_names() {
        let folder = folder("settings-world");
        fs::write(folder.join(FILE), "op-permissions = false").unwrap();
        let (server, problems) = load(&folder);
        // The setting the file lacks is added, which is no mistake.
        assert!(problems.iter().all(Problem::is_notice) && !server.op_permissions);
        let world = folder.join("worlds/world");
        assert_eq!(load_world(&server, &world, ""), (server.clone(), vec![]));

        fs::create_dir_all(&world).unwrap();
        let text = "protection.use-max-priority-association = true\nop-permissions = true";
        fs::write(world.join(FILE), text).unwrap();
        let (here, problems) = load_world(&server, &world, "worlds/world");
        assert!(here.protection.use_max_priority_association && !here.op_permissions);
        assert_eq!(problems.len(), 1);
        assert_eq!(
            (problems[0].file.as_str(), problems[0].line),
            ("worlds/world/config.toml", Some(2))
        );
    }
}
