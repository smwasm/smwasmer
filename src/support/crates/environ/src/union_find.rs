//! A union-find (disjoint-set) data structure.
//!
//! Beyond the usual `union`/`find`, this supports:
//!
//! * `set_members`: iterate one set in time proportional to its size, via a
//!   circular linked list, which also supports merging these sets in constant
//!   time in `union`.
//!
//! * `set_min`: get a set's least member in amortized constant time.
//!
//! * `elems`: iterate only the elements that have ever been passed to
//!   `union`. All others are implicit singletons that this structure never
//!   allocates for or visits.

use crate::wasmtime_environ::prelude::*;
use core::fmt;
use crate::cranelift_entity::{
    EntityRef, EntitySet, SecondaryMap,
    packed_option::{PackedOption, ReservedValue},
};

/// A union-find over entity references of type `K`.
///
/// Every element of `K`'s index space starts out in its own singleton set;
/// only elements passed to `union` are materialized.
#[derive(Clone)]
pub struct UnionFind<K: EntityRef + ReservedValue> {
    /// Parent pointers, `None` at a set's root.
    parent: SecondaryMap<K, PackedOption<K>>,

    /// Circular linked lists threading together each set's members. `None`
    /// for an untouched element, whose set is just itself.
    next: SecondaryMap<K, PackedOption<K>>,

    /// Set sizes, for union-by-size. Only meaningful at roots.
    size: SecondaryMap<K, u32>,

    /// Least member of each set, by entity index. Only meaningful for roots.
    /// `None` for untouched elements, which are their own least members.
    min: SecondaryMap<K, PackedOption<K>>,

    /// The elements that have been passed to `union`.
    touched: EntitySet<K>,

    /// The same elements as `touched`, in first-touched order, so that the
    /// runtime of `elems` is proportional to the number of touched elements,
    /// not the size of the entity space.
    order: Vec<K>,

    /// Scratch space for path compression in `find`.
    stack: Vec<K>,
}

impl<K: EntityRef + ReservedValue> Default for UnionFind<K> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: EntityRef + ReservedValue + fmt::Debug> fmt::Debug for UnionFind<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut f = f.debug_set();
        for root in self.roots() {
            f.entry(&self.set_members(root).collect::<Vec<_>>());
        }
        f.finish()
    }
}

impl<K: EntityRef + ReservedValue> UnionFind<K> {
    /// Create a new union-find where every element is a singleton.
    pub fn new() -> Self {
        Self {
            parent: SecondaryMap::new(),
            next: SecondaryMap::new(),
            size: SecondaryMap::new(),
            min: SecondaryMap::new(),
            touched: EntitySet::new(),
            order: Vec::new(),
            stack: Vec::new(),
        }
    }

    /// The number of elements that have participated in a `union`.
    ///
    /// This is neither the number of sets nor the size of the key space:
    /// untouched singletons are not counted.
    pub fn len(&self) -> usize {
        self.order.len()
    }

    /// Has `k` participated in a `union`? If not, it is an implicit singleton.
    pub fn contains(&self, k: K) -> bool {
        self.touched.contains(k)
    }

    /// Iterate over the elements that have participated in a `union`, in
    /// first-touched order.
    pub fn elems(&self) -> impl ExactSizeIterator<Item = K> + '_ {
        self.order.iter().copied()
    }

    /// Iterate over the root of each set of touched elements.
    ///
    /// Combine with `set_members` to visit every member of every such set.
    /// Untouched elements, being implicit singletons, do not appear.
    pub fn roots(&self) -> impl Iterator<Item = K> + '_ {
        self.elems()
            .filter(|k| self.find_without_path_compression(*k) == *k)
    }

    /// Find the representative of `k`'s set without mutating `self`.
    ///
    /// Prefer `find` when you have mutable access; it also compresses the path
    /// to the root, making subsequent lookups fast.
    pub fn find_without_path_compression(&self, k: K) -> K {
        let mut k = k;
        while let Some(p) = self.parent[k].expand() {
            if p == k {
                break;
            }
            k = p;
        }
        k
    }

    /// Find the representative of `k`'s set, compressing the path to the root
    /// along the way.
    pub fn find(&mut self, k: K) -> K {
        let mut root = k;
        while let Some(p) = self.parent[root].expand() {
            if p == root {
                break;
            }
            self.stack.push(root);
            root = p;
        }
        for e in self.stack.drain(..) {
            self.parent[e] = root.into();
        }
        root
    }


    /// Merge the sets containing `a` and `b`, returning the merged set's root.
    ///
    /// Which element ends up as the root is an implementation detail of the
    /// union-by-size balancing and may change as sets merge.
    pub fn union(&mut self, a: K, b: K) -> K {
        self.touch(a);
        self.touch(b);

        let a = self.find(a);
        let b = self.find(b);
        if a == b {
            return a;
        }

        // Keep trees shallow by hanging the smaller set off of the larger
        // set's root.
        let (root, child) = if self.size[a] >= self.size[b] {
            (a, b)
        } else {
            (b, a)
        };
        self.parent[child] = root.into();
        self.size[root] += self.size[child];

        let child_min = self.min[child].unwrap();
        let root_min = self.min[root].unwrap();
        if child_min.index() < root_min.index() {
            self.min[root] = child_min.into();
        }

        // Splice the sets together by swapping their successors.
        let root_next = self.next[root].unwrap();
        let child_next = self.next[child].unwrap();
        self.next[root] = child_next.into();
        self.next[child] = root_next.into();

        root
    }

    /// Iterate over every member of `k`'s set, including `k` itself.
    ///
    /// Takes time proportional to the size of the set, not the size of
    /// `self.len()` or the whole entity space.
    ///
    /// Yields `k` first; the rest of the order is unspecified.
    pub fn set_members(&self, k: K) -> impl Iterator<Item = K> + '_ {
        let mut cursor = Some(k);
        core::iter::from_fn(move || {
            let this = cursor?;
            cursor = match self.next[this].expand() {
                // Walking all the way around to where we started means we're
                // done and there's no next member.
                Some(n) if n == k => None,
                // Otherwise, we have a next member.
                Some(n) => Some(n),
                // `None` means `this` is an untouched singleton, has no next.
                None => None,
            };
            Some(this)
        })
    }

    /// The least member of `k`'s set, by entity index.
    ///
    /// This is independent of the size of the set, unlike walking
    /// `set_members` and taking the minimum, so it is affordable for every
    /// element of a large set.
    pub fn set_min(&self, k: K) -> K {
        let root = self.find_without_path_compression(k);
        // An untouched element is a singleton, so it is its own least member.
        self.min[root].expand().unwrap_or(root)
    }

    /// Materialize `k` as a singleton set, if it is not already present.
    fn touch(&mut self, k: K) {
        if self.touched.insert(k) {
            self.parent[k] = None.into();
            self.next[k] = k.into();
            self.size[k] = 1;
            self.min[k] = k.into();
            self.order.push(k);
        }
    }
}

