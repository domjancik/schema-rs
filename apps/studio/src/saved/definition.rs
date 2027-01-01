use super::*;

impl Doc {
    pub(crate) fn shared_typed_current(
        &self,
        spec: &schema_rs::surface::Shared,
    ) -> Result<Value, String> {
        let items = schema_rs::parameters::catalogue(&self.project);
        let rows = spec.resolve(&items)?;
        if let Some([id, path, property]) = &spec.definition {
            self.definition_owners(spec)?;
            let catalog = self.saved_catalog();
            return catalog["items"]
                .as_array()
                .and_then(|a| a.iter().find(|v| v["id"] == *id))
                .and_then(|i| i["fields"].as_array())
                .and_then(|a| {
                    a.iter()
                        .find(|f| f["path"] == *path && f["property"] == *property)
                })
                .and_then(|v| v.get("value"))
                .cloned()
                .ok_or_else(|| "Missing definition field".into());
        }
        let first = rows[0].typed_value.clone().ok_or("Missing parameter")?;
        Ok(
            if rows.iter().all(|r| r.typed_value.as_ref() == Some(&first)) {
                first
            } else {
                Value::Null
            },
        )
    }

    pub(crate) fn adjust_shared_typed(
        &self,
        spec: &schema_rs::surface::Shared,
        value: Value,
    ) -> Result<Doc, String> {
        let items = schema_rs::parameters::catalogue(&self.project);
        if spec.definition.is_some() {
            self.definition_owners(spec)?;
            let value = spec.typed_value(value, &items)?;
            let d = spec.resolve(&items)?[0];
            return self.write_definition_value(
                spec,
                d,
                schema_rs::parameters::ParameterEdit::SetTyped {
                    reference: d.reference.clone(),
                    value,
                },
            );
        }
        let edit = spec.typed_edit(value, &items)?;
        let mut host = schema_rs::runtime::EngineSession::new(self.project.clone())?;
        host.command(edit, Some(0))?;
        let mut next = self.clone();
        next.project = host.publication().project;
        Ok(next)
    }
    pub(crate) fn definition_owners(
        &self,
        spec: &schema_rs::surface::Shared,
    ) -> Result<Vec<String>, String> {
        let Some([id, path, property]) = &spec.definition else {
            return Ok(vec![]);
        };
        let project = self.authored()?;
        let anchor =
            saved::linked_parameter(&project, spec.targets.first().ok_or("Missing anchor")?)?;
        if anchor != Some((id.clone(), path.clone(), property.clone())) || spec.targets.len() != 1 {
            return Err("Definition binding changed. Recreate this control.".into());
        }
        let catalog = self.saved_catalog();
        let uses = catalog["items"]
            .as_array()
            .and_then(|a| a.iter().find(|v| v["id"] == *id))
            .and_then(|v| v["uses"].as_array())
            .ok_or("Definition missing")?;
        uses.iter()
            .map(|u| {
                if u["diverged"] == true {
                    return Err("Resolve the changed reference first".into());
                }
                u["fixture"]
                    .as_str()
                    .map(str::to_owned)
                    .ok_or_else(|| "Missing owner".into())
            })
            .collect()
    }

    pub(crate) fn adjust_definition(
        &self,
        spec: &schema_rs::surface::Shared,
        level: f64,
    ) -> Result<Doc, String> {
        self.definition_owners(spec)?;
        let items = schema_rs::parameters::catalogue(&self.project);
        let value = spec.value(level, &items)?;
        let d = spec.resolve(&items)?[0];
        self.write_definition_value(
            spec,
            d,
            schema_rs::parameters::ParameterEdit::Set {
                reference: d.reference.clone(),
                value,
            },
        )
    }

    fn write_definition_value(
        &self,
        spec: &schema_rs::surface::Shared,
        d: &schema_rs::parameters::Descriptor,
        edit: schema_rs::parameters::ParameterEdit,
    ) -> Result<Doc, String> {
        let [id, path, property] = spec.definition.as_ref().ok_or("Missing definition")?;
        let mut host = schema_rs::runtime::EngineSession::new(self.project.clone())?;
        host.edit_parameter(edit, 0)?;
        let published = host.publication();
        let value = published
            .project
            .content
            .get(&d.fixture)
            .and_then(|l| l.get(d.layer))
            .and_then(Option::as_ref)
            .and_then(|s| s.root.find(d.node?))
            .and_then(|n| n.properties.get(property))
            .ok_or("Parameter has no writable property")?;
        let mut next = self.clone();
        next.saved_edit(&json!({"action":"set","id":id,"path":path,"property":property,"value":value,"targets":[]}))?;
        Ok(next)
    }
}

impl Studio {
    pub(crate) fn set_definition_edit(&mut self, id: Option<String>) {
        self.definition_owner = id.as_deref().and_then(|key| {
            let r = self.doc.stack_reference(self.doc.selection)?;
            (r.id == key).then(|| (self.doc.fixture.clone(), self.doc.layer, r.root))
        });
        self.definition_edit = id.filter(|_| self.definition_owner.is_some());
    }

    pub(crate) fn check_definition_focus(&mut self) {
        if let Some(key) = &self.definition_edit
            && !self.definition_owner.as_ref().is_some_and(|(f, l, n)| {
                f == &self.doc.fixture
                    && *l == self.doc.layer
                    && self
                        .doc
                        .stack_reference(self.doc.selection)
                        .is_some_and(|r| r.id == key && r.root == *n)
            })
        {
            self.set_definition_edit(None);
        }
    }

    pub(crate) fn publish_definition_edit(&mut self, next: &mut Doc) -> Result<bool, String> {
        self.check_definition_focus();
        let (Some(id), Some((f, l, n))) = (&self.definition_edit, &self.definition_owner) else {
            return Ok(false);
        };
        let lib = |d: &Doc| {
            d.source
                .as_ref()
                .and_then(|a| a.extra.get("saved_stacks"))
                .cloned()
        };
        if next.fixture != *f || next.layer != *l || lib(next) != lib(&self.doc) {
            return Ok(false);
        }
        let old = self.doc.stack().and_then(|s| s.root.find(*n));
        let new = next.stack().and_then(|s| s.root.find(*n));
        if old == new {
            return Ok(false);
        }
        if new.is_none() {
            return Err("Leave Edit definition before removing the reference".into());
        }
        let catalog = self.doc.saved_catalog();
        let uses = catalog["items"]
            .as_array()
            .and_then(|a| a.iter().find(|v| v["id"] == *id))
            .and_then(|v| v["uses"].as_array())
            .ok_or("Definition missing")?;
        if uses.iter().any(|u| u["diverged"] == true) {
            return Err("Resolve local edits before editing the definition".into());
        }
        next.saved_edit(
            &json!({"action":"update","id":id,"targets":[{"fixture":f,"layer":l,"node":n}]}),
        )?;
        Ok(true)
    }
}
