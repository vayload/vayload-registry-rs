use std::fmt::Debug;

const CACHE_SIZE: usize = 20;

#[derive(Clone, Copy)]
struct Entry<K, V>
where
    K: Copy + PartialEq + Default,
    V: Copy + Default,
{
    key: K,
    value: V,
    used: u32,
}

impl<K, V> Default for Entry<K, V>
where
    K: Copy + PartialEq + Default,
    V: Copy + Default,
{
    fn default() -> Self {
        Entry { key: K::default(), value: V::default(), used: 0 }
    }
}

struct LRUCache<K, V>
where
    K: Copy + PartialEq + Default,
    V: Copy + Default,
{
    entries: [Entry<K, V>; CACHE_SIZE],
    counter: u32,
}

impl<K, V> LRUCache<K, V>
where
    K: Copy + PartialEq + Default + Debug,
    V: Copy + Default + Debug,
{
    fn new() -> Self {
        Self { entries: [Entry::default(); CACHE_SIZE], counter: 0 }
    }

    pub fn get(&mut self, key: K) -> Option<V> {
        for entry in self.entries.iter_mut() {
            if entry.key == key && entry.used != 0 {
                self.counter += 1;
                entry.used = self.counter;
                return Some(entry.value);
            }
        }
        None
    }

    pub fn set(&mut self, key: K, value: V) {
        for entry in self.entries.iter_mut() {
            if entry.key == key || entry.used == 0 {
                self.counter += 1;
                entry.key = key;
                entry.value = value;
                entry.used = self.counter;
                return;
            }
        }

        let mut lru_index = 0;
        let mut min_used = u32::MAX;
        for (i, entry) in self.entries.iter().enumerate() {
            if entry.used < min_used {
                min_used = entry.used;
                lru_index = i;
            }
        }

        self.counter += 1;
        self.entries[lru_index] = Entry { key, value, used: self.counter };
    }

    pub async fn get_or_set<F, Fut>(&mut self, key: K, handler: F) -> V
    where
        F: FnOnce() -> Fut,
        Fut: std::future::Future<Output = V>,
    {
        if let Some(val) = self.get(key) {
            return val;
        }

        let value = handler().await;
        self.set(key, value);
        value
    }

    fn debug(&self) {
        for entry in self.entries.iter() {
            if entry.used != 0 {
                println!("Key: {:?}, Value: {:?}, Used: {}", entry.key, entry.value, entry.used);
            }
        }
        println!("---");
    }
}
