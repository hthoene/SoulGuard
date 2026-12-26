//! What wind does at doors.

use super::*;

/// Whether what lies in the region stays as it is, with the wind between it and another beside it.
fn stays(what: What, flags: &str, is_strict: bool, blast: Blast, who: Subject) -> bool {
    let mut world = world(regions(&[&format!("home 0..9 +3 {flags}")]));
    let mut settings = Settings::default();
    settings.strict.explosions = is_strict;
    world.settings = Arc::new(settings);
    let mut case = Case::new(Action::Explode(blast), what).from(at(10));
    let mut stay = Vec::new();
    let ground = Protection::new(&world, &Nobody);
    let places = [at(9), at(11)];
    let answer = ask::each(&ground, &mut case, &places, || who, |i| stay.push(i));
    assert_eq!(answer, Ok(()));
    assert!(!stay.contains(&1), "{flags} {blast:?}");
    !stay.is_empty()
}

#[test]
fn wind_moves_what_the_flags_at_each_door_permit() {
    let stay =
        |flags: &str, is_strict, blast, who| stays(What::Nothing, flags, is_strict, blast, who);
    let (member, stranger, outside) = (player(KIM), player(LEE), thing(12));
    for (flags, blast, who, by_default, strictly) in [
        ("", Blast::WindCharge, member, false, false),
        ("", Blast::WindCharge, stranger, true, true),
        ("", Blast::WindCharge, outside, true, true),
        (
            "wind-charge-burst=allow",
            Blast::WindCharge,
            stranger,
            false,
            false,
        ),
        ("use=allow", Blast::WindCharge, stranger, false, false),
        (
            "wind-charge-burst=deny use=allow",
            Blast::WindCharge,
            member,
            true,
            true,
        ),
        (
            "wind-charge-burst=allow use=deny",
            Blast::WindCharge,
            member,
            true,
            true,
        ),
        ("", Blast::Breeze, outside, false, true),
        (
            "breeze-charge-explosion=deny",
            Blast::Breeze,
            outside,
            true,
            true,
        ),
        ("use=deny", Blast::Breeze, outside, true, true),
        ("", Blast::Gust, stranger, false, true),
        ("use=deny", Blast::Gust, stranger, false, true),
        ("other-explosion=deny", Blast::Gust, stranger, true, true),
        ("block-break=deny", Blast::Gust, stranger, true, true),
    ] {
        let seen = [false, true].map(|is_strict| stay(flags, is_strict, blast, who));
        assert_eq!(seen, [by_default, strictly], "{flags} {blast:?} {who:?}");
    }
}

#[test]
fn use_and_interact_say_nothing_about_candles_in_wind() {
    let candle = What::Block(BlockState(1));
    let (member, stranger, outside) = (player(KIM), player(LEE), thing(12));
    for (flags, blast, who, by_default, strictly) in [
        ("use=deny", Blast::WindCharge, member, false, false),
        ("use=allow", Blast::WindCharge, stranger, true, true),
        (
            "wind-charge-burst=allow interact=deny",
            Blast::WindCharge,
            stranger,
            false,
            false,
        ),
        (
            "wind-charge-burst=deny",
            Blast::WindCharge,
            member,
            true,
            true,
        ),
        ("use=deny", Blast::Breeze, outside, false, true),
        (
            "breeze-charge-explosion=deny",
            Blast::Breeze,
            outside,
            true,
            true,
        ),
        ("interact=deny", Blast::Gust, member, false, false),
        ("use=allow", Blast::Gust, stranger, false, true),
        ("block-break=deny", Blast::Gust, stranger, true, true),
    ] {
        let seen = [false, true].map(|is_strict| stays(candle, flags, is_strict, blast, who));
        assert_eq!(seen, [by_default, strictly], "{flags} {blast:?} {who:?}");
    }
}
