// Copyright (c) 2026 the Sarita project authors

use sarita_core::collections::{
    BTree, ChunkedMatrix2D, ConcurrentMap, ConcurrentSet, FlyweightPool, Interval2D, IntervalTree2D,
};

#[test]
fn test_interval_tree_point_and_range() {
    let mut tree = IntervalTree2D::new();
    tree.insert("window_a", Interval2D::new(0, 10, 0, 10));
    tree.insert("window_b", Interval2D::new(5, 15, 5, 15));
    tree.insert("window_c", Interval2D::new(20, 30, 20, 30));

    let at_7_7 = tree.search_point(7, 7);
    assert_eq!(at_7_7.len(), 2);
    assert!(at_7_7.contains(&"window_a"));
    assert!(at_7_7.contains(&"window_b"));

    let at_25_25 = tree.search_point(25, 25);
    assert_eq!(at_25_25.len(), 1);
    assert!(at_25_25.contains(&"window_c"));

    let intersecting = tree.search_intersecting(&Interval2D::new(8, 22, 8, 22));
    assert_eq!(intersecting.len(), 3);

    tree.remove(&"window_b");
    let after_remove = tree.search_point(7, 7);
    assert_eq!(after_remove.len(), 1);
    assert!(after_remove.contains(&"window_a"));
}

#[test]
fn test_chunked_matrix_2d() {
    let mut matrix = ChunkedMatrix2D::new(16);
    assert!(matrix.is_empty());

    matrix.set(1, 1, "top-left");
    matrix.set(100, 200, "distant");
    assert_eq!(matrix.count(), 2);

    assert_eq!(matrix.get(1, 1), Some(&"top-left"));
    assert_eq!(matrix.get(100, 200), Some(&"distant"));
    assert_eq!(matrix.get(50, 50), None);

    let bounds = matrix.effective_bounds().expect("bounds");
    assert_eq!(bounds, (1, 100, 1, 200));

    let col_slice = matrix.column_slice(1, 1, 10);
    assert_eq!(col_slice.len(), 1);
    assert_eq!(col_slice[0], (1, &"top-left"));

    let row_slice = matrix.row_slice(100, 150, 250);
    assert_eq!(row_slice.len(), 1);
    assert_eq!(row_slice[0], (200, &"distant"));

    assert_eq!(matrix.remove(1, 1), Some("top-left"));
    assert_eq!(matrix.count(), 1);
}

#[test]
fn test_flyweight_pool() {
    let mut pool = FlyweightPool::new();
    let id_a1 = pool.intern("apple".to_string()).expect("id");
    let id_b = pool.intern("banana".to_string()).expect("id");
    let id_a2 = pool.intern("apple".to_string()).expect("id");

    assert_eq!(id_a1, id_a2);
    assert_ne!(id_a1, id_b);
    assert_eq!(pool.count(), 2);

    assert_eq!(pool.resolve(id_a1), Some(&"apple".to_string()));
    assert_eq!(pool.resolve(id_b), Some(&"banana".to_string()));
    assert_eq!(pool.resolve(999), None);
}

#[test]
fn test_concurrent_map_and_set() {
    let map = ConcurrentMap::new();
    map.insert("key1", 42);
    map.insert("key2", 84);

    assert_eq!(map.get(&"key1"), Some(42));
    assert!(map.contains(&"key2"));
    assert_eq!(map.len(), 2);

    let set = ConcurrentSet::new();
    assert!(set.insert("alpha"));
    assert!(!set.insert("alpha"));
    assert!(set.contains(&"alpha"));
    assert_eq!(set.len(), 1);
}

#[test]
fn test_btree_predecessor_seek() {
    let mut btree = BTree::new(4);
    btree.insert(10, "ten");
    btree.insert(20, "twenty");
    btree.insert(30, "thirty");

    assert_eq!(btree.find_predecessor(&25), Some((&20, &"twenty")));
    assert_eq!(btree.find_predecessor(&30), Some((&30, &"thirty")));
    assert_eq!(btree.find_predecessor(&5), None);

    let scan = btree.scan(&15, &35);
    assert_eq!(scan.len(), 2);
    assert_eq!(scan[0], (20, "twenty"));
    assert_eq!(scan[1], (30, "thirty"));
}
