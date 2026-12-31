//! Operator primitives shared by Studio and disposable command previews.
use super::*;
use controls::{Control, Link};

impl Doc {
    pub(super) fn snapshot_look(
        &self,
        name: &str,
        ids: &[String],
        attributes: Option<u8>,
    ) -> Result<Cue, String> {
        if name.trim().is_empty() {
            return Err("Give the look a name".into());
        }
        if ids.is_empty() || attributes == Some(0) {
            return Err("Choose fixtures and attributes".into());
        }
        let mut cue = Cue {
            controls: vec![],
            name: name.trim().to_owned(),
            items: BTreeMap::new(),
            fade: 0.,
            follow: 0.,
            mask: attributes.unwrap_or(15),
        };
        for id in ids {
            let item = CueTarget::capture(self, id, attributes.is_some())?;
            cue.items.insert(id.clone(), item);
        }
        cue.capture_controls(self)?;
        Ok(cue)
    }

    pub(crate) fn capture_look(&mut self, name: &str, ids: &[String]) -> Result<(), String> {
        let cue = self.snapshot_look(name, ids, None)?;
        self.show.cues.push(cue);
        Ok(())
    }

    pub(crate) fn set_master(&mut self, value: f64) -> Result<(), String> {
        if !(0.0..=1.).contains(&value) {
            return Err("Master brightness must be between 0 and 1".into());
        }
        self.project.dimming.master = value;
        Ok(())
    }

    /// Link a gain on each physical L1 output. L2+ can feed L1, so changing
    /// those too would compound the gain and affect unrelated consumers.
    pub(crate) fn group_brightness(
        &mut self,
        name: &str,
        ids: &[String],
        value: f64,
    ) -> Result<u64, String> {
        let name = name.trim();
        let scope: BTreeSet<_> = ids.iter().collect();
        if name.is_empty() || !(1..=512).contains(&ids.len()) || scope.len() != ids.len() {
            return Err("Name the control and choose 1–512 distinct lights".into());
        }
        if !(0.0..=1.).contains(&value) {
            return Err("Group brightness must be between 0 and 1".into());
        }
        if let Some(existing) = self.show.controls.iter().find(|c| c.name == name) {
            let id = existing.id;
            if existing.links.len() != scope.len()
                || existing
                    .links
                    .iter()
                    .map(|l| &l.fixture)
                    .collect::<BTreeSet<_>>()
                    != scope
            {
                return Err("That control name already belongs to a different group".into());
            }
            self.set_group_brightness(id, value)?;
            return Ok(id);
        }
        let mut next = self.clone();
        let mut links = Vec::with_capacity(ids.len());
        for id in ids {
            if !next
                .project
                .fixtures
                .iter()
                .any(|f| f.id == *id && !f.pixel_positions.is_empty())
            {
                return Err(format!("Choose a physical light for {id}"));
            }
            let root = &mut next
                .project
                .content
                .get_mut(id)
                .and_then(|layers| layers.first_mut())
                .and_then(Option::as_mut)
                .ok_or_else(|| format!("Choose a light with an L1 output · {id}"))?
                .root;
            if root.behavior == FADE {
                return Err("Wait for the fade to finish".into());
            }
            let fresh = root.max_id().checked_add(1).ok_or("No free block IDs")?;
            let gain = node(LOOK_MODIFIER, fresh, json!({"Gain":value}), vec![])?;
            let previous = std::mem::replace(root, gain);
            root.children.push(previous);
            links.push(Link {
                fixture: id.clone(),
                layer: 0,
                node: fresh,
                behavior: LOOK_MODIFIER.into(),
                field: "prop:Gain".into(),
                bounds: [0., 1.],
                home: json!(value),
            });
        }
        let id = next
            .show
            .next_control
            .checked_add(1)
            .ok_or("No free control IDs")?;
        next.show.next_control = id;
        next.show.controls.push(Control {
            id,
            name: name.into(),
            links,
        });
        next.authored()?.validate()?;
        *self = next;
        Ok(id)
    }

    pub(crate) fn read_group_brightness(&self, id: u64) -> Option<f64> {
        let c = self.show.controls.iter().find(|c| c.id == id)?;
        let value = c.links.first()?.value(self)?.as_f64()?;
        c.links
            .iter()
            .all(|l| {
                l.layer == 0
                    && l.behavior == LOOK_MODIFIER
                    && l.field == "prop:Gain"
                    && l.bounds == [0., 1.]
                    && l.value(self).is_some()
            })
            .then_some(value)
    }

    pub(crate) fn set_group_brightness(&mut self, id: u64, value: f64) -> Result<(), String> {
        self.read_group_brightness(id)
            .ok_or("Refresh the brightness group")?;
        let command = schema_rs::show::project_macro(&self.authored()?, id, value)?;
        let mut session = schema_rs::runtime::EngineSession::new(self.project.clone())?;
        session.command(command, Some(0))?;
        self.project = session.publication().project;
        Ok(())
    }
}
