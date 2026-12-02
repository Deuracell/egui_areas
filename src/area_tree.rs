use crate::{Area, EditorKind, Node, NodeId, ViewId};
use slotmap::SlotMap;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_VIEW: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Debug)]
struct Slot {
    parent: Option<NodeId>,
    node: Node,
}

/// Binary tree of splits and areas. Owns storage and read queries; the editing
/// operations live in [`crate::ops`].
#[derive(Clone, Debug)]
pub struct AreaTree {
    slots: SlotMap<NodeId, Slot>,
    root: NodeId,
}

impl AreaTree {
    /// A tree with a single area filling everything.
    pub fn single(kind: EditorKind) -> Self {
        let mut tree = Self::unrooted();
        let view = tree.new_view();
        let root = tree.insert(Node::Area(Area { kind, view, settings: None }), None);
        tree.set_root(root);
        tree
    }

    pub fn root(&self) -> NodeId {
        self.root
    }

    pub fn node(&self, id: NodeId) -> Option<&Node> {
        self.slots.get(id).map(|s| &s.node)
    }

    pub fn contains(&self, id: NodeId) -> bool {
        self.slots.contains_key(id)
    }

    pub fn area(&self, id: NodeId) -> Option<&Area> {
        match self.node(id)? {
            Node::Area(a) => Some(a),
            Node::Split { .. } => None,
        }
    }

    pub fn area_mut(&mut self, id: NodeId) -> Option<&mut Area> {
        match &mut self.slots.get_mut(id)?.node {
            Node::Area(a) => Some(a),
            Node::Split { .. } => None,
        }
    }

    pub fn parent(&self, id: NodeId) -> Option<NodeId> {
        self.slots.get(id)?.parent
    }

    /// The other child of `id`'s parent split.
    pub fn sibling(&self, id: NodeId) -> Option<NodeId> {
        match self.node(self.parent(id)?)? {
            Node::Split { first, second, .. } => Some(if *first == id { *second } else { *first }),
            Node::Area(_) => None,
        }
    }

    /// Area ids in depth-first (left/top first) order.
    pub fn areas(&self) -> Vec<NodeId> {
        let mut out = Vec::new();
        self.collect_areas(self.root, &mut out);
        out
    }

    fn collect_areas(&self, id: NodeId, out: &mut Vec<NodeId>) {
        match self.node(id) {
            Some(Node::Split { first, second, .. }) => {
                self.collect_areas(*first, out);
                self.collect_areas(*second, out);
            }
            Some(Node::Area(_)) => out.push(id),
            None => {}
        }
    }

    /// The view keys of all areas, in the same order as [`AreaTree::areas`].
    pub fn view_ids(&self) -> Vec<ViewId> {
        self.areas().iter().filter_map(|&a| self.area(a)).map(|a| a.view).collect()
    }

    /// The first (left/top) area at or under `id`.
    pub fn first_area(&self, id: NodeId) -> Option<NodeId> {
        match self.node(id)? {
            Node::Area(_) => Some(id),
            Node::Split { first, .. } => self.first_area(*first),
        }
    }

    // ---- mutation primitives for ops and deserialization ----

    pub(crate) fn unrooted() -> Self {
        Self { slots: SlotMap::with_key(), root: NodeId::default() }
    }

    /// A view key never handed out before, by any tree: workspaces share one
    /// store of view state, so keys must not collide across trees.
    pub(crate) fn new_view(&self) -> ViewId {
        ViewId(NEXT_VIEW.fetch_add(1, Ordering::Relaxed))
    }

    /// Gives every area a fresh view key. For a copy of a tree, whose keys
    /// would otherwise be shared with the original.
    pub(crate) fn refresh_views(&mut self) {
        let fresh: Vec<ViewId> = self.slots.values().map(|_| self.new_view()).collect();
        let mut fresh = fresh.into_iter();
        for slot in self.slots.values_mut() {
            let view = fresh.next().expect("one key per slot");
            if let Node::Area(a) = &mut slot.node {
                a.view = view;
            }
        }
    }

    pub(crate) fn insert(&mut self, node: Node, parent: Option<NodeId>) -> NodeId {
        self.slots.insert(Slot { parent, node })
    }

    pub(crate) fn remove(&mut self, id: NodeId) {
        self.slots.remove(id);
    }

    pub(crate) fn set_root(&mut self, id: NodeId) {
        self.root = id;
    }

    pub(crate) fn set_parent(&mut self, id: NodeId, parent: Option<NodeId>) {
        if let Some(slot) = self.slots.get_mut(id) {
            slot.parent = parent;
        }
    }

    pub(crate) fn node_mut(&mut self, id: NodeId) -> Option<&mut Node> {
        self.slots.get_mut(id).map(|s| &mut s.node)
    }

    /// Points `parent`'s child link `old` at `new`. Does not touch `new`'s parent.
    pub(crate) fn replace_child(&mut self, parent: NodeId, old: NodeId, new: NodeId) {
        if let Some(Node::Split { first, second, .. }) = self.node_mut(parent) {
            if *first == old {
                *first = new;
            } else if *second == old {
                *second = new;
            }
        }
    }

    /// Panics unless links are consistent and every node is reachable from the root.
    #[cfg(test)]
    pub(crate) fn assert_valid(&self) {
        let mut seen = 0;
        let mut stack = vec![(self.root, None)];
        while let Some((id, parent)) = stack.pop() {
            seen += 1;
            assert_eq!(self.parent(id), parent, "parent link of {id:?}");
            if let Some(Node::Split { first, second, ratio, .. }) = self.node(id) {
                assert!(ratio.is_finite());
                stack.push((*first, Some(id)));
                stack.push((*second, Some(id)));
            }
        }
        assert_eq!(seen, self.slots.len(), "unreachable nodes left in storage");
    }
}
