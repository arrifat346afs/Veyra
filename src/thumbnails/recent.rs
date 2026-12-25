//! Keep decoded previews warm across tab switches, with a bounded FIFO.
use gpui_kit::{Global, Resource};
use std::{
    collections::{HashMap, VecDeque},
    path::{Path, PathBuf},
};

const CAPACITY: usize = 512;

#[derive(Default)]
pub(super) struct Recent {
    previews: HashMap<PathBuf, Resource>,
    order: VecDeque<PathBuf>,
}

impl Global for Recent {}

impl Recent {
    pub(super) fn get(&self, path: &Path) -> Option<&Resource> {
        self.previews.get(path)
    }

    pub(super) fn retain(&mut self, path: &Path, resource: Resource) -> Option<Resource> {
        if let Some(previous) = self.previews.get_mut(path) {
            return (*previous != resource).then(|| std::mem::replace(previous, resource));
        }
        let evicted = if self.order.len() == CAPACITY {
            let oldest = self.order.pop_front().expect("full preview cache");
            self.previews.remove(&oldest)
        } else {
            None
        };
        self.order.push_back(path.to_path_buf());
        self.previews.insert(path.to_path_buf(), resource);
        evicted
    }

    pub(super) fn drain(&mut self) -> impl Iterator<Item = Resource> + '_ {
        self.order.clear();
        self.previews.drain().map(|(_, resource)| resource)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replacing_preview_keeps_the_new_image_until_its_slot_is_evicted() {
        let mut recent = Recent::default();
        let path = Path::new("photo");
        let old = Resource::from(PathBuf::from("old.png"));
        let new = Resource::from(PathBuf::from("new.png"));
        recent.retain(path, old.clone());
        assert_eq!(recent.retain(path, new.clone()), Some(old));
        for i in 1..CAPACITY {
            let path = PathBuf::from(i.to_string());
            assert!(recent.retain(&path, Resource::from(path.clone())).is_none());
        }
        assert_eq!(recent.get(path), Some(&new));
        assert_eq!(recent.retain(Path::new("next"), Resource::from(PathBuf::from("next.png"))), Some(new));
        assert_eq!(recent.get(path), None);
    }
}
