use serde::{Deserialize, Serialize};

use crate::scenes::{Order, Scene, SceneCollection, SceneError, SceneItem, Transform, reorder};

// [COR-48]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Group {
    pub id: u32,
    pub name: String,
    #[serde(default = "yes")]
    pub visible: bool,
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub collapsed: bool,
}

fn yes() -> bool {
    true
}

// [COR-49]
impl Scene {
    pub fn group(&self, id: u32) -> Option<&Group> {
        self.groups.iter().find(|g| g.id == id)
    }

    fn group_mut(&mut self, id: u32) -> Result<&mut Group, SceneError> {
        self.groups
            .iter_mut()
            .find(|g| g.id == id)
            .ok_or(SceneError::NotFound)
    }

    pub fn shown(&self, item: &SceneItem) -> bool {
        item.visible
            && item
                .group
                .and_then(|g| self.group(g))
                .is_none_or(|g| g.visible)
    }

    pub fn is_locked(&self, item: &SceneItem) -> bool {
        item.locked
            || item
                .group
                .and_then(|g| self.group(g))
                .is_some_and(|g| g.locked)
    }

    pub fn members(&self, group: u32) -> impl Iterator<Item = &SceneItem> {
        self.items.iter().filter(move |i| i.group == Some(group))
    }

    pub fn group_bounds(&self, group: u32) -> Option<Transform> {
        let mut it = self.members(group).map(|i| i.transform);
        let first = it.next()?;
        let (mut l, mut t) = (first.x, first.y);
        let (mut r, mut b) = (first.x + first.width, first.y + first.height);
        for tr in it {
            l = l.min(tr.x);
            t = t.min(tr.y);
            r = r.max(tr.x + tr.width);
            b = b.max(tr.y + tr.height);
        }
        Some(Transform {
            x: l,
            y: t,
            width: r - l,
            height: b - t,
            ..Transform::default()
        })
    }

    // [COR-50]
    pub(crate) fn regroup(&mut self) {
        let known: Vec<u32> = self.groups.iter().map(|g| g.id).collect();
        for item in &mut self.items {
            if item.group.is_some_and(|g| !known.contains(&g)) {
                item.group = None;
            }
        }
        let items = std::mem::take(&mut self.items);
        let mut done: Vec<u32> = Vec::new();
        let mut out = Vec::with_capacity(items.len());
        for item in &items {
            match item.group {
                None => out.push(item.clone()),
                Some(g) if !done.contains(&g) => {
                    done.push(g);
                    out.extend(items.iter().filter(|i| i.group == Some(g)).cloned());
                }
                Some(_) => {}
            }
        }
        self.items = out;
        self.groups.retain(|g| done.contains(&g.id));
    }

    fn blocks(&mut self) -> Vec<Vec<SceneItem>> {
        let mut blocks: Vec<Vec<SceneItem>> = Vec::new();
        for item in std::mem::take(&mut self.items) {
            match blocks.last_mut() {
                Some(last) if item.group.is_some() && last[0].group == item.group => {
                    last.push(item)
                }
                _ => blocks.push(vec![item]),
            }
        }
        blocks
    }

    // [COR-51]
    pub(crate) fn move_item(&mut self, item: u32, order: Order) -> Result<(), SceneError> {
        let group = self
            .items
            .iter()
            .find(|i| i.id == item)
            .ok_or(SceneError::NotFound)?
            .group;
        let mut blocks = self.blocks();
        match group {
            Some(_) => {
                for block in &mut blocks {
                    if let Some(index) = block.iter().position(|i| i.id == item) {
                        reorder(block, index, order);
                    }
                }
            }
            None => {
                if let Some(index) = blocks.iter().position(|b| b[0].id == item) {
                    reorder(&mut blocks, index, order);
                }
            }
        }
        self.items = blocks.into_iter().flatten().collect();
        Ok(())
    }

    fn move_group(&mut self, group: u32, order: Order) -> Result<(), SceneError> {
        self.group_mut(group)?;
        let mut blocks = self.blocks();
        if let Some(index) = blocks.iter().position(|b| b[0].group == Some(group)) {
            reorder(&mut blocks, index, order);
        }
        self.items = blocks.into_iter().flatten().collect();
        Ok(())
    }

    fn set_item_group(&mut self, item: u32, group: Option<u32>) -> Result<(), SceneError> {
        if let Some(g) = group {
            self.group_mut(g)?;
        }
        let index = self
            .items
            .iter()
            .position(|i| i.id == item)
            .ok_or(SceneError::NotFound)?;
        let old = self.items[index].group;
        if old == group {
            return Ok(());
        }
        let mut moved = self.items.remove(index);
        let anchor = group.or(old);
        let at = self
            .items
            .iter()
            .rposition(|i| i.group.is_some() && i.group == anchor)
            .map_or(index.min(self.items.len()), |p| p + 1);
        moved.group = group;
        self.items.insert(at, moved);
        self.regroup();
        Ok(())
    }

    // [COR-52]
    fn transform_group(&mut self, group: u32, target: Transform) -> Result<(), SceneError> {
        if self.group(group).is_some_and(|g| g.locked) || self.members(group).any(|i| i.locked) {
            return Err(SceneError::Locked);
        }
        let from = self.group_bounds(group).ok_or(SceneError::NotFound)?;
        if from.width <= 0.0 || from.height <= 0.0 {
            return Err(SceneError::InvalidValue("taille"));
        }
        let sx = target.width / from.width;
        let sy = target.height / from.height;
        let mut next = Vec::new();
        for item in self.members(group) {
            let t = item.transform;
            let moved = Transform {
                x: target.x + (t.x - from.x) * sx,
                y: target.y + (t.y - from.y) * sy,
                width: (t.width * sx).max(1.0),
                height: (t.height * sy).max(1.0),
                ..t
            };
            moved.validate()?;
            next.push((item.id, moved));
        }
        for (id, t) in next {
            if let Some(item) = self.items.iter_mut().find(|i| i.id == id) {
                item.transform = t;
            }
        }
        Ok(())
    }
}

// [COR-53]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum GroupOp {
    GroupItems {
        scene: u32,
        items: Vec<u32>,
        name: String,
    },
    Ungroup {
        scene: u32,
        group: u32,
    },
    RemoveGroup {
        scene: u32,
        group: u32,
    },
    RenameGroup {
        scene: u32,
        group: u32,
        name: String,
    },
    SetGroupVisible {
        scene: u32,
        group: u32,
        visible: bool,
    },
    SetGroupLocked {
        scene: u32,
        group: u32,
        locked: bool,
    },
    SetGroupCollapsed {
        scene: u32,
        group: u32,
        collapsed: bool,
    },
    MoveGroup {
        scene: u32,
        group: u32,
        order: Order,
    },
    SetItemGroup {
        scene: u32,
        item: u32,
        group: Option<u32>,
    },
    TransformGroup {
        scene: u32,
        group: u32,
        transform: Transform,
    },
}

impl SceneCollection {
    // [COR-54]
    pub(crate) fn apply_group(&mut self, op: GroupOp) -> Result<(), SceneError> {
        match op {
            GroupOp::GroupItems { scene, items, name } => {
                let name = crate::scenes::clean_name(&name)?;
                let id = self.new_id();
                let s = self.scene_mut(scene)?;
                if items.is_empty() || !items.iter().all(|i| s.items.iter().any(|x| x.id == *i)) {
                    return Err(SceneError::NotFound);
                }
                if s.groups.iter().any(|g| g.name.eq_ignore_ascii_case(&name)) {
                    return Err(SceneError::DuplicateName);
                }
                s.groups.push(Group {
                    id,
                    name,
                    visible: true,
                    locked: false,
                    collapsed: false,
                });
                for item in &mut s.items {
                    if items.contains(&item.id) {
                        item.group = Some(id);
                    }
                }
                s.regroup();
            }
            GroupOp::Ungroup { scene, group } => {
                let s = self.scene_mut(scene)?;
                s.group_mut(group)?;
                for item in &mut s.items {
                    if item.group == Some(group) {
                        item.group = None;
                    }
                }
                s.groups.retain(|g| g.id != group);
            }
            GroupOp::RemoveGroup { scene, group } => {
                let s = self.scene_mut(scene)?;
                if s.group_mut(group)?.locked || s.members(group).any(|i| i.locked) {
                    return Err(SceneError::Locked);
                }
                s.items.retain(|i| i.group != Some(group));
                s.groups.retain(|g| g.id != group);
                self.drop_orphans();
            }
            GroupOp::RenameGroup { scene, group, name } => {
                let name = crate::scenes::clean_name(&name)?;
                let s = self.scene_mut(scene)?;
                if s.groups
                    .iter()
                    .any(|g| g.id != group && g.name.eq_ignore_ascii_case(&name))
                {
                    return Err(SceneError::DuplicateName);
                }
                s.group_mut(group)?.name = name;
            }
            GroupOp::SetGroupVisible {
                scene,
                group,
                visible,
            } => self.scene_mut(scene)?.group_mut(group)?.visible = visible,
            GroupOp::SetGroupLocked {
                scene,
                group,
                locked,
            } => self.scene_mut(scene)?.group_mut(group)?.locked = locked,
            GroupOp::SetGroupCollapsed {
                scene,
                group,
                collapsed,
            } => self.scene_mut(scene)?.group_mut(group)?.collapsed = collapsed,
            GroupOp::MoveGroup {
                scene,
                group,
                order,
            } => self.scene_mut(scene)?.move_group(group, order)?,
            GroupOp::SetItemGroup { scene, item, group } => {
                self.scene_mut(scene)?.set_item_group(item, group)?
            }
            GroupOp::TransformGroup {
                scene,
                group,
                transform,
            } => {
                transform.validate()?;
                self.scene_mut(scene)?.transform_group(group, transform)?
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenes::SceneOp;

    fn four() -> (SceneCollection, Vec<u32>) {
        let mut c = SceneCollection::default();
        c.scenes[0].items.clear();
        for n in 0..4 {
            c.apply(SceneOp::AddSource {
                scene: 1,
                kind: "color".into(),
                name: format!("C{n}"),
            })
            .unwrap();
        }
        for (n, item) in c.scenes[0].items.iter_mut().enumerate() {
            item.transform.x = n as f32 * 100.0;
            item.transform.y = 0.0;
            item.transform.width = 100.0;
            item.transform.height = 50.0;
        }
        let ids = c.scenes[0].items.iter().map(|i| i.id).collect();
        (c, ids)
    }

    fn order(c: &SceneCollection) -> Vec<u32> {
        c.scenes[0].items.iter().map(|i| i.id).collect()
    }

    fn group(c: &mut SceneCollection, items: Vec<u32>, name: &str) -> u32 {
        c.apply(SceneOp::Group(GroupOp::GroupItems {
            scene: 1,
            items,
            name: name.into(),
        }))
        .unwrap();
        c.scenes[0].groups.last().unwrap().id
    }

    #[test]
    fn grouper_rend_contigu() {
        let (mut c, ids) = four();
        let g = group(&mut c, vec![ids[1], ids[3]], "Groupe");
        assert_eq!(order(&c), vec![ids[0], ids[1], ids[3], ids[2]]);
        assert_eq!(c.scenes[0].members(g).count(), 2);
        assert!(matches!(
            c.apply(SceneOp::Group(GroupOp::GroupItems {
                scene: 1,
                items: vec![ids[0]],
                name: "groupe".into(),
            })),
            Err(SceneError::DuplicateName)
        ));
    }

    #[test]
    fn ordre_par_blocs() {
        let (mut c, ids) = four();
        let g = group(&mut c, vec![ids[1], ids[2]], "G");
        c.apply(SceneOp::MoveItem {
            scene: 1,
            item: ids[0],
            order: Order::Down,
        })
        .unwrap();
        assert_eq!(order(&c), vec![ids[1], ids[2], ids[0], ids[3]]);
        c.apply(SceneOp::MoveItem {
            scene: 1,
            item: ids[2],
            order: Order::Top,
        })
        .unwrap();
        assert_eq!(order(&c), vec![ids[2], ids[1], ids[0], ids[3]]);
        c.apply(SceneOp::Group(GroupOp::MoveGroup {
            scene: 1,
            group: g,
            order: Order::Bottom,
        }))
        .unwrap();
        assert_eq!(order(&c), vec![ids[0], ids[3], ids[2], ids[1]]);
    }

    #[test]
    fn visibilite_et_verrou_du_groupe() {
        let (mut c, ids) = four();
        let g = group(&mut c, vec![ids[0], ids[1]], "G");
        c.apply(SceneOp::Group(GroupOp::SetGroupVisible {
            scene: 1,
            group: g,
            visible: false,
        }))
        .unwrap();
        assert_eq!(c.visible_items(1).len(), 2);
        c.apply(SceneOp::Group(GroupOp::SetGroupLocked {
            scene: 1,
            group: g,
            locked: true,
        }))
        .unwrap();
        assert!(matches!(
            c.apply(SceneOp::RemoveItem {
                scene: 1,
                item: ids[0]
            }),
            Err(SceneError::Locked)
        ));
        assert!(matches!(
            c.apply(SceneOp::Group(GroupOp::RemoveGroup { scene: 1, group: g })),
            Err(SceneError::Locked)
        ));
    }

    #[test]
    fn entrer_et_sortir_du_groupe() {
        let (mut c, ids) = four();
        let g = group(&mut c, vec![ids[1], ids[2]], "G");
        c.apply(SceneOp::Group(GroupOp::SetItemGroup {
            scene: 1,
            item: ids[3],
            group: Some(g),
        }))
        .unwrap();
        assert_eq!(order(&c), vec![ids[0], ids[1], ids[2], ids[3]]);
        c.apply(SceneOp::Group(GroupOp::SetItemGroup {
            scene: 1,
            item: ids[1],
            group: None,
        }))
        .unwrap();
        assert_eq!(order(&c), vec![ids[0], ids[2], ids[3], ids[1]]);
        assert_eq!(c.scenes[0].items[3].group, None);
        c.apply(SceneOp::Group(GroupOp::Ungroup { scene: 1, group: g }))
            .unwrap();
        assert!(c.scenes[0].groups.is_empty());
        assert!(c.scenes[0].items.iter().all(|i| i.group.is_none()));
    }

    #[test]
    fn transformer_le_groupe() {
        let (mut c, ids) = four();
        let g = group(&mut c, vec![ids[0], ids[1]], "G");
        let b = c.scenes[0].group_bounds(g).unwrap();
        assert_eq!((b.x, b.width, b.height), (0.0, 200.0, 50.0));
        c.apply(SceneOp::Group(GroupOp::TransformGroup {
            scene: 1,
            group: g,
            transform: Transform {
                x: 10.0,
                y: 20.0,
                width: 400.0,
                height: 100.0,
                ..Transform::default()
            },
        }))
        .unwrap();
        let t = c.scenes[0].items[1].transform;
        assert_eq!((t.x, t.y, t.width, t.height), (210.0, 20.0, 200.0, 100.0));
        assert_eq!(c.scenes[0].items[2].transform.x, 200.0);
    }

    #[test]
    fn suppression_et_duplication() {
        let (mut c, ids) = four();
        let g = group(&mut c, vec![ids[0], ids[1]], "G");
        c.apply(SceneOp::DuplicateScene { scene: 1 }).unwrap();
        let copy = &c.scenes[1];
        assert_ne!(copy.groups[0].id, g);
        assert_eq!(copy.members(copy.groups[0].id).count(), 2);
        c.apply(SceneOp::Group(GroupOp::RemoveGroup { scene: 1, group: g }))
            .unwrap();
        assert_eq!(c.scenes[0].items.len(), 2);
        assert!(c.scenes[0].groups.is_empty());
    }

    #[test]
    fn operation_json() {
        let op: SceneOp = serde_json::from_str(
            r#"{"op":"set_group_collapsed","scene":1,"group":5,"collapsed":true}"#,
        )
        .unwrap();
        assert!(matches!(
            op,
            SceneOp::Group(GroupOp::SetGroupCollapsed { group: 5, .. })
        ));
        let op: SceneOp =
            serde_json::from_str(r#"{"op":"move_item","scene":1,"item":2,"order":"up"}"#).unwrap();
        assert!(matches!(op, SceneOp::MoveItem { .. }));
    }

    #[test]
    fn normalisation_repare_les_groupes() {
        let (mut c, ids) = four();
        group(&mut c, vec![ids[0], ids[2]], "G");
        c.scenes[0].items.swap(1, 2);
        c.scenes[0].items[3].group = Some(9999);
        let c = c.normalized();
        let s = &c.scenes[0];
        assert_eq!(s.items[3].group, None);
        let pos: Vec<usize> = s
            .items
            .iter()
            .enumerate()
            .filter(|(_, i)| i.group.is_some())
            .map(|(n, _)| n)
            .collect();
        assert_eq!(pos, vec![0, 1]);
    }
}
