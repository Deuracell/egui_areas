use crate::{EditorKind, NodeId, OpError, AreaTree};

/// Switches what `area` shows. A different kind gets a fresh view, since view
/// state is specific to an editor type; the same kind changes nothing.
pub fn set_area_kind(tree: &mut AreaTree, area: NodeId, kind: EditorKind) -> Result<(), OpError> {
    if !tree.contains(area) {
        return Err(OpError::NotFound(area));
    }
    if tree.area(area).ok_or(OpError::NotAnArea(area))?.kind == kind {
        return Ok(());
    }
    let view = tree.new_view();
    let a = tree.area_mut(area).expect("checked");
    a.kind = kind;
    a.view = view;
    a.settings = None;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kind_changes_and_non_areas_are_refused() {
        let mut tree = AreaTree::single(EditorKind::new("a"));
        let a = tree.root();
        set_area_kind(&mut tree, a, EditorKind::new("b")).unwrap();
        assert_eq!(tree.area(a).unwrap().kind.id(), "b");
        let view = tree.area(a).unwrap().view;
        set_area_kind(&mut tree, a, EditorKind::new("b")).unwrap();
        assert_eq!(tree.area(a).unwrap().view, view, "same kind keeps the view");
        tree.area_mut(a).unwrap().settings = Some("x".into());
        set_area_kind(&mut tree, a, EditorKind::new("b")).unwrap();
        assert!(tree.area(a).unwrap().settings.is_some(), "same kind keeps the settings");
        set_area_kind(&mut tree, a, EditorKind::new("c")).unwrap();
        assert!(tree.area(a).unwrap().settings.is_none(), "a new kind starts without settings");
        assert_ne!(tree.area(a).unwrap().view, view, "new kind gets a fresh view");
        crate::ops::split_area(&mut tree, a, crate::Axis::Vertical, 0.5, EditorKind::new("c")).unwrap();
        let root = tree.root();
        assert_eq!(set_area_kind(&mut tree, root, EditorKind::new("x")), Err(OpError::NotAnArea(root)));
    }
}
