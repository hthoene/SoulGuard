//! Who has changed which value of a region, for plugins that ask for versions and for a panel. Rests
//! until one does.

use std::fmt;
use std::sync::{Arc, OnceLock};

use soulguard_core::flag::FlagSet;
use soulguard_core::region::{Region, RegionId};
use soulguard_core::set::{Change, RegionNo, RegionSet};
use soulguard_core::view::WorldKey;
use soulkit::command::Sender;
use soulkit_api::By;
use soulkit_api::panel::News;
use soulkit_server::api::{self, by};
use soulkit_server::panel::{Asker, Pages};

use crate::foreign::{Field, REGIONS_PAGE, SETTINGS_PAGE, WORLDS_PAGE};

/// So many regions of one change are looked at.
const MOST: usize = 1000;

/// So many of them are told one by one to whoever shows a page.
const MOST_TOLD: usize = 100;

/// Somebody who changes regions.
#[derive(Clone, Copy, Debug)]
pub enum Changer<'a> {
    /// The plugin with this id.
    Plugin(&'a str),
    /// Somebody with a command.
    Sender(Sender),
    /// Somebody on a page of a panel, which tells about it itself.
    Page(&'a Asker),
    /// Somebody who has edited the file.
    File,
}

impl<'a> Changer<'a> {
    /// The plugin, if it is one.
    pub fn plugin(self) -> Option<&'a str> {
        match self {
            Self::Plugin(plugin) => Some(plugin),
            Self::Page(asker) => Some(&asker.plugin),
            Self::Sender(_) | Self::File => None,
        }
    }

    fn by(self) -> By {
        match self {
            Self::Plugin(plugin) => By::plugin(plugin),
            Self::Sender(sender) => by(sender),
            Self::Page(asker) => asker.by(),
            Self::File => By::file(),
        }
    }
}

/// What a change has made different about a region.
#[derive(Debug)]
struct Touched {
    world: WorldKey,
    id: RegionId,
    fields: Vec<Field>,
    /// It has come or gone.
    is_whole: bool,
}

/// A region among the others.
type Placed<'a> = (&'a RegionSet, RegionNo, &'a Region);

fn placed(regions: &RegionSet, number: RegionNo) -> Option<Placed<'_>> {
    Some((regions, number, regions.get(number)?))
}

fn parent((regions, number, _): Placed<'_>) -> Option<&RegionId> {
    Some(&regions.get(regions.parent(number)?)?.id)
}

impl Touched {
    /// `None` if nothing is different.
    fn between(world: WorldKey, old: Option<Placed<'_>>, new: Option<Placed<'_>>) -> Option<Self> {
        let (_, _, any) = old.or(new)?;
        let both = old.zip(new);
        // Everything about a region that comes or goes is different.
        let differs = |is_other: &dyn Fn(&Region, &Region) -> bool| {
            both.is_none_or(|((.., old), (.., new))| is_other(old, new))
        };
        let parts = [
            (Field::Area, differs(&|old, new| old.shape != new.shape)),
            (
                Field::Priority,
                differs(&|old, new| old.priority != new.priority),
            ),
            (
                Field::Parent,
                both.is_none_or(|(old, new)| parent(old) != parent(new)),
            ),
            (Field::Owners, differs(&|old, new| old.owners != new.owners)),
            (
                Field::Members,
                differs(&|old, new| old.members != new.members),
            ),
        ];
        let parts = parts.into_iter().filter(|(_, is_other)| *is_other);
        let mut fields: Vec<_> = parts.map(|(field, _)| field).collect();
        let told = |region: Option<Placed<'_>>| region.map(|(.., region)| region.flags.told());
        let all = told(old).unwrap_or(FlagSet::EMPTY);
        for flag in all.union(&told(new).unwrap_or(FlagSet::EMPTY)).iter() {
            if differs(&|old, new| old.flags.get(flag) != new.flags.get(flag)) {
                fields.push(Field::Flag(flag));
            }
            if differs(&|old, new| old.flags.own_group(flag) != new.flags.own_group(flag)) {
                fields.push(Field::Group(flag));
            }
        }
        (!fields.is_empty()).then(|| Self {
            world,
            id: any.id.clone(),
            fields,
            is_whole: both.is_none(),
        })
    }

    fn has(&self, field: Field) -> bool {
        self.fields.iter().any(|touched| match field {
            Field::Flags => matches!(touched, Field::Flag(_)),
            Field::Groups => matches!(touched, Field::Group(_)),
            field => *touched == field,
        })
    }
}

/// Who has changed regions lately. Copies share it.
#[derive(Clone, Debug, Default)]
pub struct Changers {
    last: api::Changers<Touched>,
    /// Shows the regions in a panel.
    page: Arc<OnceLock<Page>>,
}

/// The pages, and what a region is called there.
struct Page(Pages, NameOf);

type NameOf = Box<dyn Fn(WorldKey, &RegionId) -> Option<String> + Send + Sync>;

impl fmt::Debug for Page {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

fn news(by: &By) -> News {
    let mut news = News::new(REGIONS_PAGE);
    news.by = Some(by.clone());
    news
}

impl Page {
    fn tell(&self, by: &By, touched: &[Touched]) {
        let Self(pages, name) = self;
        if touched.len() > MOST_TOLD {
            pages.changed(news(by));
            return;
        }
        for one in touched {
            let mut news = news(by);
            news.object = name(one.world, &one.id);
            news.paths = (!one.is_whole).then(|| {
                let paths = one.fields.iter().flat_map(|field| field.paths());
                paths.collect()
            });
            pages.changed(news);
        }
    }
}

impl Changers {
    /// Somebody asks for versions. Before the regions are read.
    pub fn follow(&self) {
        self.last.follow();
    }

    /// Who shows the regions in a panel, and what a region is called there. Once.
    pub fn show_with(
        &self,
        pages: Pages,
        name: impl Fn(WorldKey, &RegionId) -> Option<String> + Send + Sync + 'static,
    ) {
        self.page.get_or_init(|| Page(pages, Box::new(name)));
    }

    /// The settings were read from their files again.
    pub fn settings_read(&self) {
        if let Some(Page(pages, _)) = self.watched() {
            for page in [SETTINGS_PAGE, WORLDS_PAGE] {
                pages.changed(News::new(page));
            }
        }
    }

    /// Those pages, if anybody looks at them.
    fn watched(&self) -> Option<&Page> {
        self.page.get().filter(|page| page.0.is_followed())
    }

    fn is_resting(&self) -> bool {
        !self.last.is_following() && self.watched().is_none()
    }

    fn note(&self, who: Changer<'_>, touched: Vec<Touched>) {
        if let Some(page) = self.watched().filter(|_| !matches!(who, Changer::Page(_))) {
            page.tell(&who.by(), &touched);
        }
        self.last.note(&who.by(), touched);
    }

    /// The regions of a world have changed from one state to another that has come from it.
    pub fn changed(&self, world: WorldKey, old: &RegionSet, new: &RegionSet, who: Changer<'_>) {
        if self.is_resting() {
            return;
        }
        let Some(changes) = old.changes(new, MOST) else {
            self.last.forget();
            if let Some(Page(pages, _)) = self.watched() {
                pages.changed(news(&who.by()));
            }
            return;
        };
        let touched = changes.into_iter().filter_map(|change| match change {
            Change::Made(number) => Touched::between(world, None, placed(new, number)),
            Change::Changed(number) => {
                Touched::between(world, placed(old, number), placed(new, number))
            }
            Change::Removed(number) => Touched::between(world, placed(old, number), None),
        });
        self.note(who, touched.collect());
    }

    /// The regions of a world were read from the file, where each can have another number. In the
    /// background.
    pub fn read(&self, world: WorldKey, old: &RegionSet, new: &RegionSet) {
        if self.is_resting() {
            return;
        }
        let find = |regions, id| RegionSet::find(regions, id).and_then(|at| placed(regions, at));
        let kept = new.iter().filter_map(|(number, region)| {
            Touched::between(world, find(old, &region.id), placed(new, number))
        });
        let gone = old
            .iter()
            .filter(|(_, region)| new.find(&region.id).is_none());
        let gone =
            gone.filter_map(|(number, _)| Touched::between(world, placed(old, number), None));
        self.note(Changer::File, kept.chain(gone).collect());
    }

    /// Who has changed a value last, if that is known.
    pub fn last(&self, world: WorldKey, id: &RegionId, field: Field) -> Option<By> {
        let is_meant =
            |touched: &Touched| touched.world == world && touched.id == *id && touched.has(field);
        self.last.last(is_meant)
    }
}

#[cfg(test)]
mod tests {
    use soulguard_core::region::Shape;
    use soulguard_core::set::Children;

    use super::*;

    #[test]
    fn whoever_has_changed_the_value_last_is_named() {
        let world = WorldKey {
            index: 0,
            generation: 1,
        };
        let id = RegionId::parse("inn").unwrap();
        let mut first = RegionSet::default();
        let number = first.insert(Region::new(id.clone(), Shape::Nowhere));
        let number = number.unwrap();
        let change = |old: &RegionSet, priority: i32| {
            let mut new = old.clone();
            let changed = new.change(number, |region| region.priority = priority);
            changed.unwrap();
            new
        };
        let changers = Changers::default();
        let second = change(&first, 1);
        changers.changed(world, &first, &second, Changer::Plugin("early"));
        let last = |field| changers.last(world, &id, field);
        assert_eq!(last(Field::Priority), None);

        changers.follow();
        let third = change(&second, 2);
        changers.changed(world, &second, &third, Changer::Plugin("jobs"));
        assert_eq!(last(Field::Priority), Some(By::plugin("jobs")));
        assert_eq!(last(Field::Owners), None);
        // Reading the same again is no change, whatever numbers the regions have.
        changers.read(world, &third, &change(&third, 2));
        assert_eq!(last(Field::Priority), Some(By::plugin("jobs")));
        let edited = change(&third, 3);
        changers.read(world, &third, &edited);
        assert_eq!(last(Field::Priority), Some(By::file()));
        let mut gone = edited.clone();
        gone.remove(number, Children::Refuse).unwrap();
        changers.changed(world, &edited, &gone, Changer::Sender(Sender::Console));
        assert_eq!(last(Field::Owners), Some(By::console()));
    }
}
