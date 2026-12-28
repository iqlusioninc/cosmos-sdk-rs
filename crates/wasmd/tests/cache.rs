//! Cache bounds, reuse and eviction under nested calls.
use cosmos_sdk_wasmd::ModuleCache;
use std::sync::Arc;

type Cache<const MAX: usize> = ModuleCache<u8, u8, MAX>;
type Load = Result<Option<Arc<u8>>, &'static str>;

fn fetch<const MAX: usize>(cache: &mut Cache<MAX>, key: u8, value: u8) -> Load {
    cache.get_or_load(key, || Ok(value))
}

#[test]
fn hit_refreshes_recency_without_calling_the_loader() {
    let mut cache = Cache::<2>::default();
    assert_eq!(fetch(&mut cache, 1, 10), Ok(Some(Arc::new(10))));
    assert_eq!(fetch(&mut cache, 2, 20), Ok(Some(Arc::new(20))));
    assert_eq!(
        cache.get_or_load(1, || Err("recompiled")),
        Ok(Some(Arc::new(10)))
    );
    assert_eq!(fetch(&mut cache, 3, 30), Ok(Some(Arc::new(30))));
    assert_eq!(fetch(&mut cache, 1, 11), Ok(Some(Arc::new(10))));
    assert_eq!(fetch(&mut cache, 2, 21), Ok(Some(Arc::new(21))));
}

#[test]
fn nested_calls_skip_live_entries_and_can_share_them() {
    let mut cache = Cache::<2>::default();
    let parent = fetch(&mut cache, 1, 10);
    assert_eq!(parent, Ok(Some(Arc::new(10))));
    assert_eq!(fetch(&mut cache, 2, 20), Ok(Some(Arc::new(20))));
    let child = fetch(&mut cache, 3, 30);
    assert_eq!(child, Ok(Some(Arc::new(30))));
    let nested = fetch(&mut cache, 1, 11);
    assert_eq!(nested, Ok(Some(Arc::new(10))));
    drop(parent);
    assert_eq!(
        cache.get_or_load(2, || Err("compiled while full")),
        Ok(None)
    );
    drop(nested);
    assert_eq!(fetch(&mut cache, 2, 22), Ok(Some(Arc::new(22))));
    assert_eq!(fetch(&mut cache, 3, 33), Ok(Some(Arc::new(30))));
}

#[test]
fn eviction_precedes_compilation_and_load_failure_does_not_poison() {
    let mut cache = Cache::<1>::default();
    assert_eq!(fetch(&mut cache, 1, 10), Ok(Some(Arc::new(10))));
    assert_eq!(cache.get_or_load(2, || Err("bad code")), Err("bad code"));
    assert_eq!(fetch(&mut cache, 1, 11), Ok(Some(Arc::new(11))));
    assert_eq!(fetch(&mut cache, 2, 20), Ok(Some(Arc::new(20))));
}

#[test]
fn zero_capacity_never_runs_the_loader() {
    let mut cache = Cache::<0>::default();
    assert_eq!(cache.get_or_load(1, || Err("compiled")), Ok(None));
}

#[test]
fn weak_handles_must_expire_before_an_entry_is_idle() -> Result<(), &'static str> {
    let mut cache = Cache::<1>::default();
    let module = fetch(&mut cache, 1, 10)?.ok_or("missing first module")?;
    let weak = Arc::downgrade(&module);
    drop(module);
    assert_eq!(fetch(&mut cache, 2, 20)?, None);
    drop(weak);
    assert_eq!(fetch(&mut cache, 2, 20)?, Some(Arc::new(20)));
    Ok(())
}
