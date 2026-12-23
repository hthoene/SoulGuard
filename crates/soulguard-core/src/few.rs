//! A short list that needs memory of its own only when it grows long.

/// A list whose first `N` entries lie in the list itself.
#[derive(Clone, Debug)]
pub(crate) struct Few<T, const N: usize> {
    first: [T; N],
    len: usize,
    /// All entries, as soon as there are more than `N`.
    all: Vec<T>,
}

impl<T: Copy + Default, const N: usize> Few<T, N> {
    #[inline]
    pub(crate) fn new() -> Self {
        Self {
            first: [T::default(); N],
            len: 0,
            all: Vec::new(),
        }
    }

    #[inline]
    pub(crate) fn push(&mut self, entry: T) {
        if let Some(place) = self.first.get_mut(self.len) {
            *place = entry;
            self.len += 1;
        } else {
            self.spill(entry);
        }
    }

    #[cold]
    fn spill(&mut self, entry: T) {
        if self.all.is_empty() {
            self.all.extend(self.first);
        }
        self.all.push(entry);
    }

    #[inline]
    pub(crate) fn as_slice(&self) -> &[T] {
        if self.all.is_empty() {
            &self.first[..self.len]
        } else {
            &self.all
        }
    }

    #[inline]
    pub(crate) fn as_mut_slice(&mut self) -> &mut [T] {
        if self.all.is_empty() {
            &mut self.first[..self.len]
        } else {
            &mut self.all
        }
    }

    #[inline]
    pub(crate) fn is_empty(&self) -> bool {
        self.len == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_goes_on_behind_its_first_entries() {
        let mut few = Few::<u8, 3>::new();
        assert!(few.is_empty());
        for n in 0..5 {
            few.push(n);
            assert_eq!(few.as_slice(), (0..=n).collect::<Vec<_>>());
            assert_eq!(few.all.is_empty(), n < 3);
        }
        few.as_mut_slice().reverse();
        assert_eq!(few.as_slice(), [4, 3, 2, 1, 0]);
    }
}
