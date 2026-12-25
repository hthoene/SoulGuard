//! What wind does at doors.

use super::*;

/// Which of a door in the region and one beside it stay as they are, with the wind between them.
#[test]
fn wind_moves_what_the_flags_at_each_door_permit() {
    let stay = |flags: &str, is_strict: bool, blast, who: Subject| {
        let mut world = world(regions(&[&format!("home 0..9 +3 {flags}")]));
        let mut settings = Settings::default();
        settings.strict.explosions = is_strict;
        world.settings = Arc::new(settings);
        let mut case = Case::new(Action::Explode(blast), What::Nothing).from(at(10));
        let mut stay = Vec::new();
        let ground = Protection::new(&world, &Nobody);
        let answer = ask::each(
            &ground,
            &mut case,
            &[at(9), at(11)],
            || who,
            |i| stay.push(i),
        );
        assert_eq!(answer, Ok(()));
        assert!(!stay.contains(&1), "{flags} {blast:?}");
        !stay.is_empty()
    };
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
