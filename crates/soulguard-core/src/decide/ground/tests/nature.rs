//! What nature may do by itself.

use super::*;

#[test]
fn nature_asks_only_flags_and_a_player_is_no_exception() {
    let rows = |lines: &[&str]| {
        let mut world = world(regions(lines));
        let mut settings = Settings::default();
        settings.regions.high_frequency_flags = true;
        world.settings = Arc::new(settings);
        let answers = answers(&Protection::new(&world, &Nobody), NATURE);
        let refused = answers.into_iter().filter(|(_, answer)| answer != "yes");
        refused.map(|(name, _)| name).collect::<Vec<_>>()
    };
    let underfoot = "water freezes underfoot";
    assert_eq!(rows(&["anna 0..15 +1"]), [underfoot]);
    assert_eq!(
        rows(&[
            "anna 0..15 vine-growth=deny fire-spread=deny lava-fire=deny frosted-ice-form=allow"
        ]),
        [
            "fire spreads",
            "a block burns away",
            "lava lights a fire",
            "kelp grows",
            "vines grow"
        ]
    );

    let world = world(regions(&["town 0..15 *3 leaf-decay=deny:nonmembers"]));
    // Nobody is behind it, whoever the handler names.
    assert!(!may(&world, Action::DecayLeaves, player(KIM), 5));
}

#[test]
fn plants_cross_a_border_unless_the_world_is_strict() {
    let mut world = world(regions(&["town 0..15 *3"]));
    let spreads = |world: &World, from, to| {
        let mut case = Case::new(Action::SpreadGrass, What::Nothing).from(at(from));
        let ground = Protection::new(world, &Nobody);
        let who = || Subject::Place(at(from));
        ask::all(&ground, &mut case, &[at(to)], who).is_ok()
    };
    let ways = [(16, 15), (15, 14), (15, 16), (17, 16)];
    let all = |world: &World| ways.map(|(from, to)| spreads(world, from, to));
    assert_eq!(all(&world), [true; 4]);
    let mut settings = Settings::default();
    settings.strict.spreading = true;
    world.settings = Arc::new(settings);
    assert_eq!(all(&world), [false, true, true, true]);
}
