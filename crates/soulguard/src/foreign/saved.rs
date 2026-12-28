//! Whether changes are on the disk.

use soulguard_api::{Kept, MOST_CHANGES, Seen, Stored, Version};
use soulguard_core::set::RegionSet;
use soulkit_api::{Fault, Wrong};

use super::change::field;
use super::limit;
use super::values::Values;
use crate::worlds::Written;

/// What has become of values with these versions, from the regions as they count and as the file
/// has them.
pub fn are_saved(now: Values<'_>, written: Written, asked: &[Seen]) -> Result<Kept, Fault> {
    if asked.len() > MOST_CHANGES {
        let text = format!("one call is about at most {MOST_CHANGES} regions");
        return Err(limit(MOST_CHANGES, text).into());
    }
    let Written {
        regions, problem, ..
    } = written;
    let in_file = Values {
        regions: &regions,
        ..now
    };
    let states = asked.iter().enumerate().map(|(index, seen)| {
        let wrong = |wrong: Wrong| Fault::from(wrong.at(index).within("regions"));
        let id = soulguard_core::region::RegionId::parse(&seen.name);
        let id = id.map_err(|_| wrong(Wrong::new("no region has this name").within("name")))?;
        let mut versions = Vec::with_capacity(seen.versions.len());
        for (name, version) in &seen.versions {
            let field = field(name).map_err(|bad| bad.within(index, "regions", "versions"))?;
            versions.push((field, version));
        }
        let have = |values: Values<'_>| {
            let number = values.regions.find(&id);
            let is_so =
                |&(field, version): &(_, &Version)| values.version(number, field) == *version;
            versions.iter().all(is_so)
        };
        Ok(Stored::of(have(now), have(in_file), problem.is_some()))
    });
    let states = states.collect::<Result<_, Fault>>()?;
    let all = RegionSet::is_same(now.regions, &regions);
    let text = problem.filter(|_| !all);
    Ok(Kept::new(all, text.map(|text| text.to_string()), states))
}
