//! Flags of what a region does with the players in it, for map makers and chat.

use super::list::{About, Default, flags};
use super::{Entries, Kind};

flags! {
    after super::movement::END;
    /// Picking items up.
    ITEM_PICKUP = About::allow("item-pickup");
    /// Dropping items.
    ITEM_DROP = About::allow("item-drop");
    /// Experience from anything. With `deny` a grindstone still takes the enchantment, without
    /// experience for it.
    EXP_DROPS = About::allow("exp-drops");
    /// What is said when something is refused. `%what%` in it is what, in the reader's language.
    DENY_MESSAGE = About::new("deny-message", Kind::Text, Default::OurText);
    /// Allow: no damage of any kind. Deny: takes `/god` away.
    INVINCIBLE = About::new("invincible", Kind::State, Default::Nothing);
    /// Damage by falling.
    FALL_DAMAGE = About::allow("fall-damage");
    /// The game mode while inside.
    GAME_MODE = About::new("game-mode", Kind::GameMode, Default::Nothing);
    /// The time players see, fixed or relative to the world's.
    TIME_LOCK = About::new("time-lock", Kind::Time, Default::Nothing);
    /// The weather players see.
    WEATHER_LOCK = About::new("weather-lock", Kind::Weather, Default::Nothing);
    /// Healing by a full food bar.
    NATURAL_HEALTH_REGEN = About::allow("natural-health-regen");
    /// Getting hungry.
    NATURAL_HUNGER_DRAIN = About::allow("natural-hunger-drain");
    /// Seconds between two steps of healing, 0 for none.
    HEAL_DELAY = About::new("heal-delay", Kind::Whole, Default::Whole(0));
    /// Half hearts per step; negative hurts.
    HEAL_AMOUNT = About::new("heal-amount", Kind::Whole, Default::Whole(0));
    /// A step hurts down to this health.
    HEAL_MIN_HEALTH = About::new("heal-min-health", Kind::Decimal, Default::Decimal(0.0));
    /// A step heals up to this health, by default the player's maximum.
    HEAL_MAX_HEALTH = About::new("heal-max-health", Kind::Decimal, Default::Nothing);
    /// Seconds between two steps of feeding, 0 for none.
    FEED_DELAY = About::new("feed-delay", Kind::Whole, Default::Whole(0));
    /// Food per step; negative makes hungry.
    FEED_AMOUNT = About::new("feed-amount", Kind::Whole, Default::Whole(0));
    /// A step takes food down to this.
    FEED_MIN_HUNGER = About::new("feed-min-hunger", Kind::Whole, Default::Whole(0));
    /// A step feeds up to this.
    FEED_MAX_HUNGER = About::new("feed-max-hunger", Kind::Whole, Default::Whole(20));
    /// Commands that do not work here.
    BLOCKED_CMDS = About::new("blocked-cmds", Kind::List(Entries::Commands), Default::Nothing);
    /// The only commands that work here.
    ALLOWED_CMDS = About::new("allowed-cmds", Kind::List(Entries::Commands), Default::Nothing);
    /// Pistons that work in the region or into it.
    PISTONS = About::allow("pistons");
    /// Sending chat messages.
    SEND_CHAT = About::allow("send-chat");
    /// Getting chat messages.
    RECEIVE_CHAT = About::allow("receive-chat");
    /// Splash and lingering potions.
    POTION_SPLASH = About::allow("potion-splash");
}
