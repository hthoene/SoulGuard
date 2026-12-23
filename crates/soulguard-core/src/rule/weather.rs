//! What the section `weather` makes of rain and thunder.

use crate::settings::Weather;

/// The weather of a world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sky {
    /// Neither rain nor thunder.
    Clear,
    /// Rain.
    Rain,
    /// Rain with thunder.
    Thunder,
}

/// What it has to be instead of `sky`; the same if nothing speaks against it.
pub const fn wanted(settings: &Weather, sky: Sky) -> Sky {
    if settings.disable_weather {
        return Sky::Clear;
    }
    let thunders = !settings.disable_thunderstorm;
    match sky {
        _ if thunders && settings.always_thundering => Sky::Thunder,
        Sky::Thunder if thunders => Sky::Thunder,
        Sky::Clear if !settings.always_raining => Sky::Clear,
        _ => Sky::Rain,
    }
}

/// Whether the settings say anything about it.
pub const fn is_set(settings: &Weather) -> bool {
    settings.disable_weather
        || settings.disable_thunderstorm
        || settings.always_raining
        || settings.always_thundering
}

#[cfg(test)]
mod tests {
    use super::Sky::{Clear, Rain, Thunder};
    use super::*;

    #[test]
    fn what_switches_weather_off_wins() {
        let skies = |edit: fn(&mut Weather)| {
            let mut settings = Weather::default();
            edit(&mut settings);
            [Clear, Rain, Thunder].map(|sky| wanted(&settings, sky))
        };
        assert_eq!(skies(|_| ()), [Clear, Rain, Thunder]);
        assert_eq!(
            skies(|set| set.disable_thunderstorm = true),
            [Clear, Rain, Rain]
        );
        assert_eq!(
            skies(|set| set.always_raining = true),
            [Rain, Rain, Thunder]
        );
        assert_eq!(skies(|set| set.always_thundering = true), [Thunder; 3]);
        let no_thunder = |set: &mut Weather| {
            set.disable_thunderstorm = true;
            set.always_thundering = true;
            set.always_raining = true;
        };
        assert_eq!(skies(no_thunder), [Rain; 3]);
        let nothing = |set: &mut Weather| {
            set.disable_weather = true;
            set.always_thundering = true;
            set.always_raining = true;
        };
        assert_eq!(skies(nothing), [Clear; 3]);
    }
}
