use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

type Entry = (Instant, String);

fn map() -> &'static Mutex<HashMap<String, Entry>> {
    static CACHE: OnceLock<Mutex<HashMap<String, Entry>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Достаёт значение из кэша, если оно не старше ttl.
pub fn get_fresh(key: &str, ttl: Duration) -> Option<String> {
    let guard = map().lock().ok()?;
    let (at, value) = guard.get(key)?;
    if at.elapsed() <= ttl {
        Some(value.clone())
    } else {
        None
    }
}

pub fn put(key: &str, value: &str) {
    if let Ok(mut guard) = map().lock() {
        if guard.len() > 5000 {
            guard.retain(|_, (at, _)| at.elapsed() < Duration::from_secs(6 * 3600));
        }
        guard.insert(key.to_string(), (Instant::now(), value.to_string()));
    }
}

pub fn remove(key: &str) {
    if let Ok(mut guard) = map().lock() {
        guard.remove(key);
    }
}
