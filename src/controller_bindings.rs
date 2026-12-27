//! Profile-neutral controller authoring. A Learn gesture is consumed by the
//! assignment path before it can change the current parameter value.
use crate::*;
use schema_rs::{
    bindings::{self, Profile, Target},
    parameters::{ParameterRef, catalogue},
};

pub(crate) fn profile(authoring: Option<&schema_rs::model::Authoring>) -> Result<Profile, String> {
    bindings::active_profile(authoring)
}

impl Studio {
    pub(crate) fn binding_action(&mut self, action: &str) -> Result<(), String> {
        let (op, key) = action.split_once(':').ok_or("Choose an assignment")?;
        let p = self.doc.authored()?;
        let intent = if op == "range" {
            let mut b = bindings::assignments(&p)?
                .into_iter()
                .find(|b| b.id == key)
                .ok_or("Missing assignment")?;
            b.range = Some([0.1, 0.8]);
            b.log = Some(true);
            bindings::assign(&p, b)?
        } else if op == "remove" {
            bindings::unbind(&p, key)?
        } else {
            let (instance, parameter) = key.split_once(':').ok_or("Choose a parameter")?;
            let reference = ParameterRef {
                instance: instance.into(),
                parameter: parameter.into(),
            };
            let d = catalogue(&p)
                .into_iter()
                .find(|d| d.reference == reference)
                .ok_or("Missing parameter")?;
            let list = bindings::assignments(&p)?;
            let target = Target::Public(reference.clone());
            match op {
                "menu" => {
                    let mut rows = vec![];
                    if d.writable {
                        rows.push((format!("binding:learn:{key}"), "Learn next control…".into()));
                    }
                    let profiles = bindings::profiles(p.authoring.as_ref())?;
                    for b in list.iter().filter(|b| b.target == target || matches!(&b.target, Target::Button { reference: r, .. } if r == &reference)) {
                        if b.target == target && d.writable && d.unit == "Hz" && d.min <= 0.1 && d.max >= 0.8 {
                            rows.push((
                                format!("binding:range:{}", b.id),
                                "Set log range · 0.1–0.8 Hz".into(),
                            ));
                        }
                        let profile = profiles
                            .iter()
                            .find(|p| p.id == b.source.device)
                            .ok_or("Unknown controller")?;
                        let control = profile
                            .controls
                            .iter()
                            .find(|c| c.id == b.source.control)
                            .ok_or("Unknown control")?;
                        rows.push((
                            format!("binding:remove:{}", b.id),
                            format!("Unbind {} · {}", profile.label, control.label),
                        ));
                    }
                    if rows.is_empty() {
                        return Err("Repair this parameter before learning".into());
                    }
                    self.menu(rows);
                    return Ok(());
                }
                "learn" => {
                    self.arm_learn(reference)?;
                    self.action("open:Event input");
                    return Ok(());
                }
                _ => return Err("Unknown controller action".into()),
            }
        };
        let mut next = self.doc.clone();
        next.pack_authoring()?;
        self.command_edit_with(next, "Controller assignment", intent, Doc::read_authoring)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use schema_rs::{
        parameters::{Definition, ParameterEdit},
        runtime::EngineSession,
    };
    #[test]
    fn simulated_move_preserves_other_authoring() {
        let mut p = Project::demo();
        let root = &p.content["fixture-1"][0].as_ref().unwrap().root;
        let reference = ParameterRef {
            instance: "wash".into(),
            parameter: "frequency".into(),
        };
        let edit = ParameterEdit::Expose {
            reference: reference.clone(),
            fixture: "fixture-1".into(),
            layer: 0,
            owner: root.id,
            node: root.drivers["Value"].children[0].children[0].id,
            definition: Definition::breathing_speed(),
        };
        p.authoring = Some(serde_json::from_value(json!({"version":1,"other":42})).unwrap());
        let mut host = EngineSession::new(p).unwrap();
        host.edit_parameter(edit, 0).unwrap();
        let mut s = Studio::new();
        s.doc = Doc::new(host.publication().project);
        let profile = profile(s.doc.source.as_deref()).unwrap();
        let id = &profile
            .controls
            .iter()
            .find(|c| matches!(c.message, bindings::Message::Absolute(_)))
            .unwrap()
            .id;
        s.arm_learn(reference.clone()).unwrap();
        let key = format!("instrument:control:{id}");
        let q = rect(0., 0., 80., 80.);
        s.start_instrument(&key, q, q.center()).unwrap();
        let saved = s.doc.authored().unwrap();
        let b = bindings::assignments(&saved).unwrap().remove(0);
        assert_eq!(b.source.control, *id);
        assert_eq!(b.source.device, profile.id);
        assert_eq!(b.target, Target::Public(reference));
        assert_eq!(saved.authoring.unwrap().extra["other"], 42);
    }
}
