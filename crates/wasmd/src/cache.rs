use alloc::collections::VecDeque;
use alloc::sync::Arc;

/// A small, bounded cache of compiled modules, ordered from oldest to newest.
///
/// Use a key that identifies both the code and the compilation settings, or
/// use separate caches for different engines. Keep the returned handle alive
/// for the entire VM call, including while serving nested queries. This pins
/// the entry without borrowing the cache across the call.
///
/// The limit counts entries. The caller is responsible for limiting bytecode
/// size and the cumulative work of compiling cache misses.
pub struct ModuleCache<K, V, const MAX: usize> {
    modules: VecDeque<(K, Arc<V>)>,
}

impl<K, V, const MAX: usize> Default for ModuleCache<K, V, MAX> {
    fn default() -> Self {
        Self {
            modules: VecDeque::new(),
        }
    }
}

impl<K: Eq, V, const MAX: usize> ModuleCache<K, V, MAX> {
    /// Reuse a compiled module or load it once. When full, discard the
    /// least recently used idle entry **before** invoking the loader.
    /// A failed load leaves that slot empty.
    ///
    /// Returns `Ok(None)` without invoking the loader when all slots are
    /// pinned (including by weak references) or the capacity is zero.
    ///
    /// # Errors
    ///
    /// Returns the loader's error unchanged.
    pub fn get_or_load<E>(
        &mut self,
        key: K,
        load: impl FnOnce() -> Result<V, E>,
    ) -> Result<Option<Arc<V>>, E> {
        let hit = self.modules.iter().position(|(k, _)| k == &key);
        let module = if let Some((_, module)) = hit.and_then(|i| self.modules.remove(i)) {
            module
        } else {
            if self.modules.len() == MAX {
                let idle = self
                    .modules
                    .iter_mut()
                    .position(|(_, v)| Arc::get_mut(v).is_some());
                let Some(index) = idle else {
                    return Ok(None);
                };
                self.modules.remove(index);
            }
            Arc::new(load()?)
        };
        self.modules.push_back((key, Arc::clone(&module)));
        Ok(Some(module))
    }
}
