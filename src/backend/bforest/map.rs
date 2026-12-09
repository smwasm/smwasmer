//! Forest of maps.

use super::{Comparator, Forest, INNER_SIZE, Node, NodeData, NodePool, Path};
use crate::cranelift_bforest::packed_option::PackedOption;
use core::{
    marker::PhantomData,
    mem,
    ops::{Bound, RangeBounds},
};
use crate::wasmtime_core::{alloc::PanicOnOom as _, error::OutOfMemory};

/// Tag type defining forest types for a map.
struct MapTypes<K, V>(PhantomData<(K, V)>);

impl<K, V> Forest for MapTypes<K, V>
where
    K: Copy,
    V: Copy,
{
    type Key = K;
    type Value = V;
    type LeafKeys = [K; INNER_SIZE - 1];
    type LeafValues = [V; INNER_SIZE - 1];

    fn splat_key(key: Self::Key) -> Self::LeafKeys {
        [key; INNER_SIZE - 1]
    }

    fn splat_value(value: Self::Value) -> Self::LeafValues {
        [value; INNER_SIZE - 1]
    }
}

/// Memory pool for a forest of `Map` instances.
pub struct MapForest<K, V>
where
    K: Copy,
    V: Copy,
{
    nodes: NodePool<MapTypes<K, V>>,
}

impl<K, V> MapForest<K, V>
where
    K: Copy,
    V: Copy,
{
    /// Create a new empty forest.
    pub fn new() -> Self {
        Self {
            nodes: NodePool::new(),
        }
    }

    /// Clear all maps in the forest.
    ///
    /// All `Map` instances belong to this forest are invalidated and should no longer be used.
    pub fn clear(&mut self) {
        self.nodes.clear();
    }
}

/// B-tree mapping from `K` to `V`.
///
/// This is not a general-purpose replacement for `BTreeMap`. See the [module
/// documentation](index.html) for more information about design tradeoffs.
///
/// Maps can be cloned, but that operation should only be used as part of cloning the whole forest
/// they belong to. *Cloning a map does not allocate new memory for the clone*. It creates an alias
/// of the same memory.
#[derive(Clone)]
pub struct Map<K, V>
where
    K: Copy,
    V: Copy,
{
    root: PackedOption<Node>,
    unused: PhantomData<(K, V)>,
}

impl<K, V> Map<K, V>
where
    K: Copy,
    V: Copy,
{
    /// Make an empty map.
    pub fn new() -> Self {
        Self {
            root: None.into(),
            unused: PhantomData,
        }
    }

    /// Is this an empty map?
    pub fn is_empty(&self) -> bool {
        self.root.is_none()
    }

    /// Get the value stored for `key`.
    pub fn get<C: Comparator<K>>(&self, key: K, forest: &MapForest<K, V>, comp: &C) -> Option<V> {
        self.root
            .expand()
            .and_then(|root| Path::default().find(key, root, &forest.nodes, comp))
    }

    /// Insert `key, value` into the map and return the old value stored for `key`, if any.
    pub fn insert<C: Comparator<K>>(
        &mut self,
        key: K,
        value: V,
        forest: &mut MapForest<K, V>,
        comp: &C,
    ) -> Option<V> {
        self.cursor_mut(forest, comp).insert(key, value)
    }

    /// Like `insert` but returns an error on allocation failure.
    pub fn try_insert<C: Comparator<K>>(
        &mut self,
        key: K,
        value: V,
        forest: &mut MapForest<K, V>,
        comp: &C,
    ) -> Result<Option<V>, OutOfMemory> {
        self.cursor_mut(forest, comp).try_insert(key, value)
    }

    /// Remove `key` from the map and return the removed value for `key`, if any.
    pub fn remove<C: Comparator<K>>(
        &mut self,
        key: K,
        forest: &mut MapForest<K, V>,
        comp: &C,
    ) -> Option<V> {
        let mut c = self.cursor_mut(forest, comp);
        if c.goto(key).is_some() {
            c.remove()
        } else {
            None
        }
    }

    /// Retains only the elements specified by the predicate.
    ///
    /// Remove all key-value pairs where the predicate returns false.
    ///
    /// The predicate is allowed to update the values stored in the map.
    pub fn retain<F>(&mut self, forest: &mut MapForest<K, V>, mut predicate: F)
    where
        F: FnMut(K, &mut V) -> bool,
    {
        let mut path = Path::default();
        if let Some(root) = self.root.expand() {
            path.first(root, &forest.nodes);
        }
        while let Some((node, entry)) = path.leaf_pos() {
            let keep = {
                let (ks, vs) = forest.nodes[node].unwrap_leaf_mut();
                predicate(ks[entry], &mut vs[entry])
            };
            if keep {
                path.next(&forest.nodes);
            } else {
                self.root = path.remove(&mut forest.nodes).into();
            }
        }
    }

    /// Create an immutable cursor for navigating this map.
    ///
    /// The cursor is initially positioned off the end of the map.
    pub fn cursor<'a, C: Comparator<K>>(
        &'a self,
        forest: &'a MapForest<K, V>,
        comp: &'a C,
    ) -> MapCursor<'a, K, V, C> {
        MapCursor::new(self, forest, comp)
    }

    /// Create a mutable cursor for navigating this map.
    ///
    /// The cursor is initially positioned off the end of the map.
    pub fn cursor_mut<'a, C: Comparator<K>>(
        &'a mut self,
        forest: &'a mut MapForest<K, V>,
        comp: &'a C,
    ) -> MapCursorMut<'a, K, V, C> {
        MapCursorMut::new(self, forest, comp)
    }

    /// Create an iterator traversing this map. The iterator type is `(K, V)`.
    pub fn iter<'a>(&'a self, forest: &'a MapForest<K, V>) -> MapIter<'a, K, V> {
        MapIter {
            root: self.root,
            pool: &forest.nodes,
            path: Path::default(),
        }
    }

    /// Consume this map and its forest, yielding `(K, V)` pairs from the map.
    pub fn into_iter(self, forest: MapForest<K, V>) -> MapIntoIter<K, V> {
        MapIntoIter {
            root: self.root,
            pool: forest.nodes,
            path: Path::default(),
        }
    }

    /// Iterate over the entries within the given range.
    pub fn range<'a, R, C>(
        &'a self,
        range: R,
        forest: &'a MapForest<K, V>,
        comp: &'a C,
    ) -> MapRange<'a, K, V, C>
    where
        R: RangeBounds<K>,
        C: Comparator<K>,
    {
        MapRange {
            cursor: self.cursor(forest, comp),
            start: copied_bound(range.start_bound()),
            end: copied_bound(range.end_bound()),
            direction: Direction::None,
        }
    }
}

fn copied_bound<K>(start_bound: Bound<&K>) -> Bound<K>
where
    K: Copy,
{
    match start_bound {
        Bound::Unbounded => Bound::Unbounded,
        Bound::Included(x) => Bound::Included(*x),
        Bound::Excluded(x) => Bound::Excluded(*x),
    }
}

impl<K, V> Default for Map<K, V>
where
    K: Copy,
    V: Copy,
{
    fn default() -> Self {
        Self::new()
    }
}


struct MapCursorRaw<K, V>
where
    K: Copy,
    V: Copy,
{
    path: Path<MapTypes<K, V>>,
}

impl<K, V> MapCursorRaw<K, V>
where
    K: Copy,
    V: Copy,
{
    fn new() -> Self {
        Self {
            path: Path::default(),
        }
    }

    fn next(&mut self, pool: &NodePool<MapTypes<K, V>>) -> Option<(K, V)> {
        self.path.next(pool)
    }

    fn prev(
        &mut self,
        root: &PackedOption<Node>,
        pool: &NodePool<MapTypes<K, V>>,
    ) -> Option<(K, V)> {
        root.expand().and_then(|root| self.path.prev(root, pool))
    }

    fn key(&self, pool: &NodePool<MapTypes<K, V>>) -> Option<K> {
        self.path
            .leaf_pos()
            .and_then(|(node, entry)| pool[node].unwrap_leaf().0.get(entry).cloned())
    }

    fn value(&self, pool: &NodePool<MapTypes<K, V>>) -> Option<V> {
        self.path
            .leaf_pos()
            .and_then(|(node, entry)| pool[node].unwrap_leaf().1.get(entry).cloned())
    }

    fn goto(
        &mut self,
        root: &PackedOption<Node>,
        pool: &NodePool<MapTypes<K, V>>,
        elem: K,
        comp: &impl Comparator<K>,
    ) -> Option<V> {
        root.expand().and_then(|root| {
            let v = self.path.find(elem, root, pool, comp);
            if v.is_none() {
                self.path.normalize(pool);
            }
            v
        })
    }

    fn goto_first(
        &mut self,
        root: &PackedOption<Node>,
        pool: &NodePool<MapTypes<K, V>>,
    ) -> Option<V> {
        root.map(|root| self.path.first(root, pool).1)
    }

    fn goto_end(&mut self) {
        self.path = Path::default();
    }

    fn insert(
        &mut self,
        root: &mut PackedOption<Node>,
        pool: &mut NodePool<MapTypes<K, V>>,
        key: K,
        value: V,
        comp: &impl Comparator<K>,
    ) -> Option<V> {
        self.try_insert(root, pool, key, value, comp).panic_on_oom()
    }

    fn try_insert(
        &mut self,
        root: &mut PackedOption<Node>,
        pool: &mut NodePool<MapTypes<K, V>>,
        key: K,
        value: V,
        comp: &impl Comparator<K>,
    ) -> Result<Option<V>, OutOfMemory> {
        match root.expand() {
            None => {
                let node = pool.alloc_node(NodeData::leaf(key, value))?;
                *root = node.into();
                self.path.set_root_node(node);
                Ok(None)
            }
            Some(r) => {
                // TODO: Optimize the case where `self.path` is already at the correct insert pos.
                let old = self.path.find(key, r, pool, comp);
                if old.is_some() {
                    *self.path.value_mut(pool) = value;
                } else {
                    *root = self.path.insert(key, value, pool)?.into();
                }
                Ok(old)
            }
        }
    }

    fn remove(
        &mut self,
        root: &mut PackedOption<Node>,
        pool: &mut NodePool<MapTypes<K, V>>,
    ) -> Option<V> {
        let value = self.value(pool);
        if value.is_some() {
            *root = self.path.remove(pool).into();
        }
        value
    }
}

/// A position in a `Map` used to navigate and modify the ordered map.
///
/// A cursor always points at a key-value pair in the map, or "off the end" which is a position
/// after the last entry in the map.
pub struct MapCursor<'a, K, V, C>
where
    K: 'a + Copy,
    V: 'a + Copy,
    C: 'a + Comparator<K>,
{
    root: &'a PackedOption<Node>,
    pool: &'a NodePool<MapTypes<K, V>>,
    comp: &'a C,
    raw: MapCursorRaw<K, V>,
}

impl<'a, K, V, C> MapCursor<'a, K, V, C>
where
    K: Copy,
    V: Copy,
    C: Comparator<K>,
{
    /// Create a cursor with a default (off-the-end) location.
    fn new(container: &'a Map<K, V>, forest: &'a MapForest<K, V>, comp: &'a C) -> Self {
        Self {
            root: &container.root,
            pool: &forest.nodes,
            comp,
            raw: MapCursorRaw::new(),
        }
    }

    /// Move cursor to the next key-value pair and return it.
    ///
    /// If the cursor reaches the end, return `None` and leave the cursor at the off-the-end
    /// position.
    pub fn next(&mut self) -> Option<(K, V)> {
        self.raw.next(self.pool)
    }

    /// Move cursor to the previous key-value pair and return it.
    ///
    /// If the cursor is already pointing at the first entry, leave it there and return `None`.
    pub fn prev(&mut self) -> Option<(K, V)> {
        self.raw.prev(self.root, self.pool)
    }

    /// Get the current key, or `None` if the cursor is at the end.
    pub fn key(&self) -> Option<K> {
        self.raw.key(self.pool)
    }

    /// Get the current value, or `None` if the cursor is at the end.
    pub fn value(&self) -> Option<V> {
        self.raw.value(self.pool)
    }

    /// Move this cursor to `key`.
    ///
    /// If `key` is in the map, place the cursor at `key` and return the corresponding value.
    ///
    /// If `key` is not in the set, place the cursor at the next larger element (or the end) and
    /// return `None`.
    pub fn goto(&mut self, elem: K) -> Option<V> {
        self.raw.goto(self.root, self.pool, elem, self.comp)
    }

    /// Move this cursor to the first element.
    pub fn goto_first(&mut self) -> Option<V> {
        self.raw.goto_first(self.root, self.pool)
    }

    /// Move the cursor to the off-the-end location.
    pub fn goto_end(&mut self) {
        self.raw.goto_end();
    }
}

/// A position in a `Map` used to navigate and modify the ordered map.
///
/// A cursor always points at a key-value pair in the map, or "off the end" which is a position
/// after the last entry in the map.
pub struct MapCursorMut<'a, K, V, C>
where
    K: 'a + Copy,
    V: 'a + Copy,
    C: 'a + Comparator<K>,
{
    root: &'a mut PackedOption<Node>,
    pool: &'a mut NodePool<MapTypes<K, V>>,
    comp: &'a C,
    raw: MapCursorRaw<K, V>,
}

impl<'a, K, V, C> MapCursorMut<'a, K, V, C>
where
    K: Copy,
    V: Copy,
    C: Comparator<K>,
{
    /// Create a cursor with a default (off-the-end) location.
    fn new(container: &'a mut Map<K, V>, forest: &'a mut MapForest<K, V>, comp: &'a C) -> Self {
        Self {
            root: &mut container.root,
            pool: &mut forest.nodes,
            comp,
            raw: MapCursorRaw::new(),
        }
    }

    /// Get the current key, or `None` if the cursor is at the end.
    pub fn key(&self) -> Option<K> {
        self.raw.key(self.pool)
    }

    /// Get the current value, or `None` if the cursor is at the end.
    pub fn value(&self) -> Option<V> {
        self.raw.value(self.pool)
    }

    /// Move this cursor to `key`.
    ///
    /// If `key` is in the map, place the cursor at `key` and return the corresponding value.
    ///
    /// If `key` is not in the set, place the cursor at the next larger element (or the end) and
    /// return `None`.
    pub fn goto(&mut self, elem: K) -> Option<V> {
        self.raw.goto(self.root, self.pool, elem, self.comp)
    }

    /// Insert `(key, value))` into the map and leave the cursor at the inserted pair.
    ///
    /// If the map did not contain `key`, return `None`.
    ///
    /// If `key` is already present, replace the existing with `value` and return the old value.
    pub fn insert(&mut self, key: K, value: V) -> Option<V> {
        self.raw.insert(self.root, self.pool, key, value, self.comp)
    }

    /// Like `insert` but returns an error on allocation failure.
    pub fn try_insert(&mut self, key: K, value: V) -> Result<Option<V>, OutOfMemory> {
        self.raw
            .try_insert(self.root, self.pool, key, value, self.comp)
    }

    /// Remove the current entry (if any) and return the mapped value.
    /// This advances the cursor to the next entry after the removed one.
    pub fn remove(&mut self) -> Option<V> {
        self.raw.remove(self.root, self.pool)
    }
}

/// An iterator visiting the key-value pairs of a `Map`.
pub struct MapIter<'a, K, V>
where
    K: 'a + Copy,
    V: 'a + Copy,
{
    root: PackedOption<Node>,
    pool: &'a NodePool<MapTypes<K, V>>,
    path: Path<MapTypes<K, V>>,
}

impl<'a, K, V> Iterator for MapIter<'a, K, V>
where
    K: 'a + Copy,
    V: 'a + Copy,
{
    type Item = (K, V);

    fn next(&mut self) -> Option<Self::Item> {
        // We use `self.root` to indicate if we need to go to the first element. Reset to `None`
        // once we've returned the first element. This also works for an empty tree since the
        // `path.next()` call returns `None` when the path is empty. This also fuses the iterator.
        match self.root.take() {
            Some(root) => Some(self.path.first(root, self.pool)),
            None => self.path.next(self.pool),
        }
    }
}

/// A consuming iterator of a `Map`, yielding its key-value pairs.
pub struct MapIntoIter<K, V>
where
    K: Copy,
    V: Copy,
{
    root: PackedOption<Node>,
    pool: NodePool<MapTypes<K, V>>,
    path: Path<MapTypes<K, V>>,
}

impl<K, V> Iterator for MapIntoIter<K, V>
where
    K: Copy,
    V: Copy,
{
    type Item = (K, V);

    fn next(&mut self) -> Option<Self::Item> {
        // We use `self.root` to indicate if we need to go to the first element. Reset to `None`
        // once we've returned the first element. This also works for an empty tree since the
        // `path.next()` call returns `None` when the path is empty. This also fuses the iterator.
        match self.root.take() {
            Some(root) => Some(self.path.first(root, &self.pool)),
            None => self.path.next(&self.pool),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Direction {
    None,
    Next,
    NextBack,
}

/// An immutable iterator over a range of values, returned by `Map::range`.
pub struct MapRange<'a, K, V, C>
where
    K: Copy,
    V: Copy,
    C: Comparator<K>,
{
    cursor: MapCursor<'a, K, V, C>,
    start: Bound<K>,
    end: Bound<K>,

    /// The direction of the last call into the iterator, a.k.a. whether
    /// `self.cursor` is
    ///
    /// 1. `Direction::Next`: just before `self.start`,
    ///
    /// 2. `Direction::NextBack`: just after `self.end`, or
    ///
    /// 3. `Direction::None`: not initialized to any location yet.
    direction: Direction,
}

impl<'a, K, V, C> Iterator for MapRange<'a, K, V, C>
where
    K: Copy,
    V: Copy,
    C: Comparator<K>,
{
    type Item = (K, V);

    fn next(&mut self) -> Option<Self::Item> {
        let old_direction = mem::replace(&mut self.direction, Direction::Next);

        let key_val = (|| {
            if old_direction == Direction::Next {
                self.cursor.next()
            } else {
                match self.start {
                    Bound::Included(k) => {
                        self.cursor.goto(k);
                        Some((self.cursor.key()?, self.cursor.value()?))
                    }
                    Bound::Excluded(k) => {
                        self.cursor.goto(k);
                        if self
                            .cursor
                            .key()
                            .is_some_and(|key| self.cursor.comp.cmp(k, key).is_eq())
                        {
                            self.cursor.next()
                        } else {
                            Some((self.cursor.key()?, self.cursor.value()?))
                        }
                    }
                    Bound::Unbounded => {
                        let val = self.cursor.goto_first()?;
                        Some((self.cursor.key()?, val))
                    }
                }
            }
        })();

        match key_val {
            Some((key, val)) if self.is_in_bounds(key) => {
                self.start = Bound::Excluded(key);
                Some((key, val))
            }
            _ => {
                self.cursor.goto_end();
                None
            }
        }
    }
}

impl<'a, K, V, C> DoubleEndedIterator for MapRange<'a, K, V, C>
where
    K: Copy,
    V: Copy,
    C: Comparator<K>,
{
    fn next_back(&mut self) -> Option<Self::Item> {
        let old_direction = mem::replace(&mut self.direction, Direction::NextBack);

        let key_val = (|| {
            if old_direction == Direction::NextBack {
                self.cursor.prev()
            } else {
                match self.end {
                    Bound::Included(k) => match self.cursor.goto(k) {
                        Some(_) => Some((self.cursor.key()?, self.cursor.value()?)),
                        None => self.cursor.prev(),
                    },
                    Bound::Excluded(k) => {
                        self.cursor.goto(k);
                        if self
                            .cursor
                            .key()
                            .is_some_and(|key| self.cursor.comp.cmp(k, key).is_eq())
                        {
                            self.cursor.prev()
                        } else {
                            Some((self.cursor.key()?, self.cursor.value()?))
                        }
                    }
                    Bound::Unbounded => {
                        self.cursor.goto_end();
                        self.cursor.prev()
                    }
                }
            }
        })();

        match key_val {
            Some((key, val)) if self.is_in_bounds(key) => {
                self.end = Bound::Excluded(key);
                Some((key, val))
            }
            _ => {
                self.cursor.goto_end();
                None
            }
        }
    }
}

impl<'a, K, V, C> MapRange<'a, K, V, C>
where
    K: Copy,
    V: Copy,
    C: Comparator<K>,
{
    fn is_in_bounds(&self, key: K) -> bool {
        self.is_in_start_bound(key) && self.is_in_end_bound(key)
    }

    fn is_in_start_bound(&self, key: K) -> bool {
        match self.start {
            Bound::Included(k) => self.cursor.comp.cmp(key, k).is_ge(),
            Bound::Excluded(k) => self.cursor.comp.cmp(key, k).is_gt(),
            Bound::Unbounded => true,
        }
    }

    fn is_in_end_bound(&self, key: K) -> bool {
        match self.end {
            Bound::Included(k) => self.cursor.comp.cmp(k, key).is_ge(),
            Bound::Excluded(k) => self.cursor.comp.cmp(k, key).is_gt(),
            Bound::Unbounded => true,
        }
    }
}


