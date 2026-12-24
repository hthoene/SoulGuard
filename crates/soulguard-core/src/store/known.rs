//! Which extra flags the version before knew. A flag it did not know stayed in the file of the
//! regions and did nothing; whoever set it long ago hears that it begins to.

use std::fs;
use std::path::Path;

use soulkit::files::{self, Problem};

use crate::flag::{Flag, FlagSet};

const FILE: &str = "known-flags.txt";
const HEAD: &str = "# The extra flags SoulGuard knew at its last start. New ones are named on the \
                    console where regions have them already.\n";

/// The extra flags that are new since the last start, and notes those of this version. Touches
/// files.
pub fn begun(folder: &Path) -> (FlagSet, Option<Problem>) {
    let path = folder.join(FILE);
    // Without the file the version before had none of them.
    let before = fs::read_to_string(&path).unwrap_or_default();
    let present: Vec<_> = Flag::ours().filter(|flag| flag.is_extra()).collect();
    let is_new = |flag: &Flag| !before.lines().any(|line| line.trim() == flag.name());
    let new = present.iter().copied().filter(is_new).collect();
    let now = present
        .iter()
        .fold(HEAD.to_owned(), |text, flag| text + flag.name() + "\n");
    let written = if now == before {
        Ok(())
    } else {
        files::write(&path, now.as_bytes())
    };
    let problem = written.err().map(|error| Problem::failed(FILE, &error));
    (new, problem)
}

#[cfg(test)]
mod tests {
    use soulkit::testing::folder;

    use super::*;
    use crate::flag::{FROSTWALKER, GODMODE};

    #[test]
    fn a_flag_begins_only_once() {
        let folder = folder("known-flags");
        let (all, problem) = begun(&folder);
        assert!(all.has(GODMODE) && all.has(FROSTWALKER) && problem.is_none());
        assert_eq!(begun(&folder), (FlagSet::EMPTY, None));
        let text = fs::read_to_string(folder.join(FILE)).unwrap();
        fs::write(folder.join(FILE), text.replace("godmode\n", "")).unwrap();
        assert_eq!(begun(&folder).0, FlagSet::of(&[GODMODE]));
    }
}
