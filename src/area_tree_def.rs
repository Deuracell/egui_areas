//! Nested, id-free serde form of a [`AreaTree`]. Keeps the file format independent of
//! slotmap internals (and of TOML's inability to hold the null slots a raw
//! `SlotMap` serializes).

use crate::ops::clamp_ratio;
use crate::{Area, Axis, EditorKind, Node, NodeId, AreaTree};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[derive(Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum NodeDef {
    Split { axis: Axis, ratio: f32, first: Box<NodeDef>, second: Box<NodeDef> },
    Area {
        kind: EditorKind,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        settings: Option<String>,
    },
}

fn to_def(tree: &AreaTree, id: NodeId) -> NodeDef {
    match tree.node(id).expect("tree links are consistent") {
        Node::Split { axis, ratio, first, second } => NodeDef::Split {
            axis: *axis,
            ratio: *ratio,
            first: Box::new(to_def(tree, *first)),
            second: Box::new(to_def(tree, *second)),
        },
        Node::Area(a) => NodeDef::Area { kind: a.kind.clone(), settings: a.settings.clone() },
    }
}

fn build(tree: &mut AreaTree, def: NodeDef) -> NodeId {
    match def {
        NodeDef::Area { kind, settings } => {
            let view = tree.new_view();
            tree.insert(Node::Area(Area { kind, view, settings }), None)
        }
        NodeDef::Split { axis, ratio, first, second } => {
            let first = build(tree, *first);
            let second = build(tree, *second);
            let ratio = clamp_ratio(ratio).unwrap_or(0.5);
            let id = tree.insert(Node::Split { axis, ratio, first, second }, None);
            tree.set_parent(first, Some(id));
            tree.set_parent(second, Some(id));
            id
        }
    }
}

impl Serialize for AreaTree {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        to_def(self, self.root()).serialize(s)
    }
}

impl<'de> Deserialize<'de> for AreaTree {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let mut tree = AreaTree::unrooted();
        let root = build(&mut tree, NodeDef::deserialize(d)?);
        tree.set_root(root);
        Ok(tree)
    }
}

#[cfg(test)]
mod tests {
    use crate::ops::split_area;
    use crate::{Axis, EditorKind, AreaTree};

    #[derive(serde::Serialize, serde::Deserialize)]
    struct Doc {
        tree: AreaTree,
    }

    #[test]
    fn toml_roundtrip_preserves_structure() {
        let k = |s| EditorKind::new(s);
        let mut tree = AreaTree::single(k("sketch_2d"));
        let root = tree.root();
        let right = split_area(&mut tree, root, Axis::Horizontal, 0.3, k("properties")).unwrap();
        split_area(&mut tree, right, Axis::Vertical, 0.6, k("status")).unwrap();

        let text = toml::to_string(&Doc { tree: tree.clone() }).unwrap();
        let back: Doc = toml::from_str(&text).unwrap();
        back.tree.assert_valid();

        let kinds = |t: &AreaTree| -> Vec<String> {
            t.areas().iter().map(|&a| t.area(a).unwrap().kind.id().to_string()).collect()
        };
        assert_eq!(kinds(&back.tree), kinds(&tree));
        assert_eq!(kinds(&tree), ["sketch_2d", "properties", "status"]);

        // Views are not stored; a loaded tree gets fresh, distinct ones.
        let mut views = back.tree.view_ids();
        views.sort();
        views.dedup();
        assert_eq!(views.len(), 3);
    }

    #[test]
    fn area_settings_round_trip_and_are_optional() {
        let k = |s| EditorKind::new(s);
        let mut tree = AreaTree::single(k("a"));
        let root = tree.root();
        let b = split_area(&mut tree, root, Axis::Horizontal, 0.5, k("b")).unwrap();
        tree.area_mut(root).unwrap().settings = Some("open = true\nwidth = 230.0\n".to_string());

        let text = toml::to_string(&Doc { tree }).unwrap();
        let back: Doc = toml::from_str(&text).unwrap();
        let settings: Vec<_> = back
            .tree
            .areas()
            .iter()
            .map(|&a| back.tree.area(a).unwrap().settings.clone())
            .collect();
        assert_eq!(settings, [Some("open = true\nwidth = 230.0\n".to_string()), None]);
        assert_eq!(text.matches("settings").count(), 1, "an area without settings writes nothing");
        let _ = b;
    }

    #[test]
    fn out_of_range_ratio_in_file_is_clamped() {
        let text = r#"
            [tree]
            type = "split"
            axis = "horizontal"
            ratio = 7.0
            [tree.first]
            type = "area"
            kind = "a"
            [tree.second]
            type = "area"
            kind = "b"
        "#;
        let doc: Doc = toml::from_str(text).unwrap();
        doc.tree.assert_valid();
        let crate::Node::Split { ratio, .. } = doc.tree.node(doc.tree.root()).unwrap() else { panic!() };
        assert!(*ratio < 1.0);
    }
}
