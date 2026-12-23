//! Flags of coming and going.

use super::list::{About, Default, Note, flags};
use super::{Group, Kind};

flags! {
    after super::nature::END;
    /// Coming in by any means.
    ENTRY = About::allow("entry").group(Group::Nonmembers);
    /// Going out by any means.
    EXIT = About::allow("exit").group(Group::Nonmembers);
    /// Whether a teleport out works although `exit` says no.
    EXIT_VIA_TELEPORT = About::allow("exit-via-teleport");
    /// Whether one may come here from a region that lets nobody out.
    EXIT_OVERRIDE = About::new("exit-override", Kind::Switch, Default::Switch(false));
    /// What is said to whoever may not enter.
    ENTRY_DENY_MESSAGE = About::new("entry-deny-message", Kind::Text, Default::OurText);
    /// What is said to whoever may not leave.
    EXIT_DENY_MESSAGE = About::new("exit-deny-message", Kind::Text, Default::OurText);
    /// Tells the staff who enters.
    NOTIFY_ENTER = About::new("notify-enter", Kind::Switch, Default::Switch(false));
    /// Tells the staff who leaves.
    NOTIFY_LEAVE = About::new("notify-leave", Kind::Switch, Default::Switch(false));
    /// Chat line on entering.
    GREETING = About::new("greeting", Kind::Text, Default::Nothing);
    /// Chat line on leaving.
    FAREWELL = About::new("farewell", Kind::Text, Default::Nothing);
    /// Title on entering.
    GREETING_TITLE = About::new("greeting-title", Kind::Text, Default::Nothing);
    /// Title on leaving.
    FAREWELL_TITLE = About::new("farewell-title", Kind::Text, Default::Nothing);
    /// Ender pearls, asked at both ends.
    ENDERPEARL = About::allow("enderpearl");
    /// Chorus fruit, asked at both ends.
    CHORUS_FRUIT_TELEPORT = About::allow("chorus-fruit-teleport").note(Note::Waits);
    /// Where `/rg teleport` leads.
    TELEPORT = About::new("teleport", Kind::Place, Default::Nothing);
    /// Where players reappear after dying here.
    SPAWN = About::new("spawn", Kind::Place, Default::Nothing).group(Group::Members);
    /// What is said after `/rg teleport`.
    TELEPORT_MESSAGE = About::new("teleport-message", Kind::Text, Default::OurText);
}
