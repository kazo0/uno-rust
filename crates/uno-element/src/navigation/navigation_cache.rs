//! `NavigationCache`: caches page instances by `NavigationCacheMode` (APP-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/NavigationCache.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Navigation/NavigationCache.mux.cs
//!
//! Two maps keyed by page type descriptor: `Required` pages live in the unbounded permanent
//! map; `Enabled` pages live in the transient map bounded by `Frame.CacheSize` with
//! least-recently-used eviction (the front of `transient` is the LRU entry, the back the most
//! recently used). `Disabled` pages are never cached. A lookup in the transient map moves the
//! entry to the most-recently-used end (`NavigationCache.cpp:147-198`).

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_props::DependencyObject;

/// `Microsoft.UI.Xaml.Navigation.NavigationCacheMode` values.
pub const CACHE_MODE_DISABLED: i64 = 0;
pub const CACHE_MODE_REQUIRED: i64 = 1;
pub const CACHE_MODE_ENABLED: i64 = 2;

/// The frame's page-instance cache (`CNavigationCache`).
pub(crate) struct NavigationCache {
    transient_cache_size: u32,
    /// LRU order: front is the least recently used entry.
    transient: Vec<(TypeIndex, Strong<DependencyObject>)>,
    permanent: Vec<(TypeIndex, Strong<DependencyObject>)>,
}

impl NavigationCache {
    /// `NavigationCache::Create` with the transient cache size (`Frame::InitialTransientCacheSize`
    /// is 10).
    pub(crate) fn new(transient_cache_size: u32) -> NavigationCache {
        NavigationCache {
            transient_cache_size,
            transient: Vec::new(),
            permanent: Vec::new(),
        }
    }

    /// The current transient cache bound (`Frame.CacheSize`).
    pub(crate) fn transient_cache_size(&self) -> u32 {
        self.transient_cache_size
    }

    /// `NavigationCache::ChangeTransientCacheSize` (NavigationCache.cpp:292-321): shrinking the
    /// bound evicts the least-recently-used entries.
    pub(crate) fn change_transient_cache_size(&mut self, size: u32) {
        while self.transient.len() > size as usize {
            self.transient.remove(0);
        }
        self.transient_cache_size = size;
    }

    /// `NavigationCache::GetCachedContent` (NavigationCache.cpp:147-198): permanent first, then
    /// transient (promoted to most recently used).
    pub(crate) fn get_cached(&mut self, key: TypeIndex) -> Option<Strong<DependencyObject>> {
        if let Some((_, page)) = self.permanent.iter().find(|(k, _)| *k == key) {
            return Some(page.clone());
        }
        let position = self.transient.iter().position(|(k, _)| *k == key)?;
        let entry = self.transient.remove(position);
        let page = entry.1.clone();
        self.transient.push(entry);
        Some(page)
    }

    /// `NavigationCache::CacheContent` (NavigationCache.cpp:200-237): `Required` goes to the
    /// permanent map; `Enabled` goes to the transient LRU list, evicting the front when full.
    pub(crate) fn cache_content(
        &mut self,
        mode: i64,
        key: TypeIndex,
        page: &Strong<DependencyObject>,
    ) {
        match mode {
            CACHE_MODE_ENABLED => {
                if self.transient_cache_size == 0 {
                    return;
                }
                if self.transient.len() == self.transient_cache_size as usize {
                    self.transient.remove(0);
                }
                self.transient.push((key, page.clone()));
            }
            CACHE_MODE_REQUIRED => {
                self.permanent.retain(|(k, _)| *k != key);
                self.permanent.push((key, page.clone()));
            }
            _ => {}
        }
    }

    /// `NavigationCache::UncachePageContent` (NavigationCache.cpp:260-290).
    pub(crate) fn uncache_page(&mut self, key: TypeIndex) {
        self.permanent.retain(|(k, _)| *k != key);
        self.transient.retain(|(k, _)| *k != key);
    }

    /// Moves every cached page into the release worklist (class-data drain).
    pub(crate) fn drain(&mut self, out: &mut Vec<Strong<DependencyObject>>) {
        for (_, page) in self.permanent.drain(..) {
            out.push(page);
        }
        for (_, page) in self.transient.drain(..) {
            out.push(page);
        }
    }
}
