//! Draft Inspector inputs carry the revision and owner through text entry.
//! Selection, target and property checks are repeated at commit, including
//! interactions that began before a refinement or permission change.
use super::*;

pub(super) fn supported(n: &Node, key: &str) -> bool {
    let Some(v) = n.properties.get(key) else {
        return false;
    };
    if n.drivers.contains_key(key)
        || !select_block::active(n, key)
        || drivers::script(n)
        || scenic::catalog()
            .iter()
            .find(|s| s.key == n.behavior)
            .is_some_and(|s| s.info.get("options").is_some_and(|o| o.get(key).is_some()))
    {
        return false;
    }
    v.is_boolean() || v.is_number() || v.as_str().is_some_and(hex)
}

fn hex(value: &str) -> bool {
    value.starts_with('#') && value.len() == 7 && value[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

pub(super) fn token(s: &Studio, id: u64, key: &str) -> String {
    json!([s.serial, s.doc.fixture, s.doc.layer, id, key]).to_string()
}

struct Control {
    revision: u64,
    fixture: String,
    layer: usize,
    id: u64,
    key: String,
    current: Value,
}

impl Control {
    fn resolve(s: &Studio, data: &str) -> Result<Self, String> {
        let (revision, fixture, layer, id, key): (u64, String, usize, u64, String) =
            serde_json::from_str(data).map_err(|_| "Invalid draft target")?;
        if s.stagehand_draft_version() != Some(revision)
            || s.doc.fixture != fixture
            || s.doc.layer != layer
        {
            return Err("Reopen this draft before editing.".into());
        }
        let view = s.review_layer().ok_or("Proposal has changed.")?;
        let n = view
            .after
            .get(&id)
            .filter(|n| view.selected == id && supported(n, &key))
            .ok_or("Select an editable, undriven property.")?;
        let current = n.properties[&key].clone();
        Ok(Self {
            revision,
            fixture,
            layer,
            id,
            key,
            current,
        })
    }
}

impl Studio {
    pub(super) fn begin_review_value(&mut self, data: &str) -> Result<(), String> {
        let control = Control::resolve(self, data)?;
        if let Some(on) = control.current.as_bool() {
            return self.write_review_value(data, json!(!on));
        }
        self.begin(
            &format!("reviewvalue:{data}"),
            &format!("Draft · {}", control.key),
            display(Some(&control.current)),
        );
        Ok(())
    }

    pub(crate) fn read_review_value(&self, data: &str) -> Value {
        Control::resolve(self, data)
            .map(|c| c.current)
            .unwrap_or_default()
    }

    pub(crate) fn write_review_value(&mut self, data: &str, value: Value) -> Result<(), String> {
        let Control {
            revision,
            fixture,
            layer,
            id,
            key,
            current,
        } = Control::resolve(self, data)?;
        let caption = format!("Adjust {key} in draft");
        self.stagehand_edit_draft(revision, &caption, |d| {
            let n = d
                .project
                .content
                .get_mut(&fixture)
                .and_then(|layers| layers.get_mut(layer))
                .and_then(Option::as_mut)
                .and_then(|t| t.root.find_mut(id))
                .ok_or("Block no longer present")?;
            match (&current, &value) {
                (Value::Bool(_), Value::Bool(_)) => {}
                (Value::String(_), Value::String(v)) if hex(v) => {}
                (Value::Number(old), Value::Number(v)) => {
                    let x = v
                        .as_f64()
                        .filter(|x| x.is_finite())
                        .ok_or("Enter a finite number")?;
                    let prior = old.as_f64().ok_or("Invalid original value")?;
                    if let Some([low, high]) = select_block::bounds(n, &key, prior).or_else(|| {
                        let spec = scenic::catalog().iter().find(|s| s.key == n.behavior)?;
                        let range = spec.info.get("property_ranges")?.get(&key)?;
                        serde_json::from_value::<[f64; 2]>(range.clone()).ok()
                    }) && !(low..=high).contains(&x)
                    {
                        return Err(format!("Enter a value from {low} to {high}"));
                    }
                }
                _ => return Err("Keep the original property type.".into()),
            }
            let (field, next) = drivers::property_write(n, &key, value);
            n.properties.insert(field, next);
            Ok(())
        })?;
        self.review_node = self
            .stagehand_preview_doc()
            .map(|_| (self.serial, fixture, layer, id));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inspector_edits_are_revision_checked_and_applied_in_the_same_undo() {
        let mut s = Studio::new();
        s.size = p(1280., 800.);
        let baseline = s.doc.project.clone();
        let undo = s.undo.len();
        s.stagehand_submit("Make all lights pulse amber").unwrap();
        let id = s
            .review_layer()
            .unwrap()
            .after
            .values()
            .find(|n| n.behavior == "Create.Value.LFO" && supported(n, "Period"))
            .expect("pulse driver")
            .id;
        let key = Layer::key(&s, id);
        s.select_review_node(key.strip_prefix("reviewnode:").unwrap())
            .unwrap();
        let data = token(&s, id, "Period");
        assert!(s.read_review_value(&data).is_number());
        assert!(s.write_review_value(&data, json!("oops")).is_err());
        s.write_review_value(&data, json!(4.25)).unwrap();
        assert_eq!(
            s.review_layer().unwrap().after[&id].properties["Period"],
            json!(4.25)
        );
        assert_eq!(s.doc.project, baseline);
        assert_eq!(s.undo.len(), undo);
        assert!(s.write_review_value(&data, json!(3.25)).is_err());
        s.stagehand_action("apply").unwrap();
        assert_eq!(s.undo.len(), undo + 1);
        assert_eq!(
            s.doc.stack().unwrap().root.find(id).unwrap().properties["Period"],
            json!(4.25)
        );
        s.history_step(false);
        assert_eq!(s.doc.project, baseline);
    }
}
