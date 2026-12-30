//! Read Classic metadata without running proposals or rebuilding the lighting graph.
use super::*;

const LEGACY_CUES: &str = "templeCues";
const EFFECTS: &str = "schema.effects";

fn split_links(project: &Project, links: &Value) -> (Value, Value) {
    let mut active = json!({});
    let mut inactive = links.clone();
    let Some(rows) = links.as_object() else {
        return (active, inactive);
    };
    for (id, source) in rows {
        let Some(stack) = project
            .content
            .get(id)
            .and_then(|l| l.first())
            .and_then(Option::as_ref)
        else {
            continue;
        };
        if !project
            .fixtures
            .iter()
            .any(|f| f.id == *id && !f.pixel_positions.is_empty())
        {
            continue;
        }
        let Some(entries) = source.as_object() else {
            continue;
        };
        let mut claims = BTreeMap::<u64, usize>::new();
        for root in entries.values().filter_map(|row| row["root"].as_u64()) {
            *claims.entry(root).or_default() += 1;
        }
        for (name, raw) in entries {
            if name.trim().is_empty()
                || name.chars().count() > 120
                || !raw["root"].as_u64().is_some_and(|root| claims[&root] == 1)
                || !managed::classic_link(stack, raw)
            {
                continue;
            }
            active[id][name] = raw.clone();
            inactive[id].as_object_mut().unwrap().remove(name);
        }
        if inactive[id].as_object().is_some_and(|row| row.is_empty()) {
            inactive.as_object_mut().unwrap().remove(id);
        }
    }
    (active, inactive)
}

fn conversation(commander: &Value) -> Result<Option<Value>, String> {
    let Some(messages) = commander.get("messages") else {
        return Ok(None);
    };
    let messages = messages.as_array().ok_or("Invalid Classic message list")?;
    if messages.len() > 200 {
        return Err("Classic message limit exceeded".into());
    }
    let mut turns = Vec::new();
    let mut pending = None;
    for message in messages {
        let text = message["text"]
            .as_str()
            .filter(|s| s.chars().count() <= 4000)
            .ok_or("Invalid Classic message")?;
        match message["role"].as_str() {
            Some("user") => {
                if let Some(prompt) = pending.replace(text.to_owned()) {
                    turns.push(Turn {
                        applied: None,
                        prompt,
                        reply: String::new(),
                        status: "Not applied".into(),
                    });
                }
            }
            Some("assistant") => {
                let status = match message["status"].as_str() {
                    Some("Draft") => "Not applied",
                    Some(
                        s @ ("Applied" | "Discarded" | "Refined" | "Superseded"
                        | "Permission needed" | "Not applied"),
                    ) => s,
                    _ => "Answer",
                };
                turns.push(Turn {
                    applied: None,
                    prompt: pending.take().unwrap_or_default(),
                    reply: text.to_owned(),
                    status: status.into(),
                });
            }
            _ => return Err("Unknown Classic conversation role".into()),
        }
    }
    if let Some(prompt) = pending {
        turns.push(Turn {
            applied: None,
            prompt,
            reply: String::new(),
            status: "Not applied".into(),
        });
    }
    Ok((!turns.is_empty()).then(|| json!({"version":1,"messages":turns})))
}

/// Import into the candidate document only. Validate both partitions before
/// mutating either. Commander summaries never grant control of stack nodes.
pub(crate) fn import_classic(
    project: &mut Project,
    cues: Option<&Value>,
    commander: Option<&Value>,
    notes: &mut Vec<String>,
) -> Result<(), String> {
    let chat = commander.map(conversation).transpose()?.flatten();
    if chat.is_some() && project.scene.extension(KEY, 1)?.is_some() {
        return Err("Project already contains a Stagehand conversation".into());
    }
    if let Some(rows) = cues {
        let (active, inactive) = split_links(project, rows);
        if active != json!({}) && project.scene.extension(EFFECTS, 1)?.is_some() {
            return Err("Project already contains Stagehand effect links".into());
        }
        if inactive != json!({}) {
            if project.authoring.is_none() {
                project.authoring =
                    Some(serde_json::from_value(json!({"version":1})).map_err(|e| e.to_string())?);
            }
            project
                .authoring
                .as_mut()
                .unwrap()
                .extra
                .insert(LEGACY_CUES.into(), inactive);
            notes.push(
                "Unverified Classic effect links retained as inactive metadata. Stacks unchanged."
                    .into(),
            );
        } else if let Some(authoring) = &mut project.authoring {
            authoring.extra.remove(LEGACY_CUES);
        }
        if active != json!({}) {
            project.scene.extensions.insert(EFFECTS.into(), active);
        }
    }
    if let Some(chat) = chat {
        project.scene.extensions.insert(KEY.into(), chat);
        notes.push(
            "Classic conversation imported into Stagehand. Sharing excludes chat by default."
                .into(),
        );
    }
    if commander.is_some_and(|c| c["effects"].as_array().is_some_and(|e| !e.is_empty())) {
        notes.push(
            "Classic summaries ignored. Effect ownership comes from verified stack links.".into(),
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example() -> (Project, Value) {
        let mut p = seed();
        let id = p.fixtures[0].id.clone();
        let cue = json!({"effect":"pulse","period":2,"second":"#000000","level":1,
            "minimum":0,"color":"#012345","spread":0});
        let recipe: Cue = serde_json::from_value(cue.clone()).unwrap();
        p.content.get_mut(&id).unwrap()[0] =
            Some(serde_json::from_value(recipe.stack(0.).unwrap()).unwrap());
        let links = json!({(id):{"Wash":{"root":1,"phase":0,"cue":cue}}});
        (p, links)
    }

    #[test]
    fn only_verified_fixture_branches_are_editable() {
        let (mut p, mut links) = example();
        let id = p.fixtures[0].id.clone();
        let other = p.fixtures[1].id.clone();
        links[&other] = links[&id].clone();
        let before = p.content.clone();
        let mut notes = vec![];
        import_classic(&mut p, Some(&links), None, &mut notes).unwrap();
        assert_eq!(before, p.content);
        let valid = &p.scene.extensions["schema.effects"];
        assert_eq!(valid[&id], links[&id]);
        assert!(valid.get(&other).is_none());
        assert_eq!(
            p.authoring.as_ref().unwrap().extra["templeCues"],
            json!({(other.clone()):links[&other]})
        );
        assert!(notes.iter().any(|s| s.contains("inactive")));
        let mut d = Doc::new(p);
        managed::edit(
            &mut d,
            &json!({"op":"removeCue","name":"Wash"}),
            std::slice::from_ref(&id),
        )
        .unwrap();
        assert!(d.project.content[&id][0].is_none());
        assert_eq!(d.project.content[&other], before[&other]);
    }

    #[test]
    fn duplicate_claims_or_modified_drivers_cannot_grant_ownership() {
        for duplicate in [true, false] {
            let (mut p, mut links) = example();
            let id = p.fixtures[0].id.clone();
            if duplicate {
                links[&id]["Other"] = links[&id]["Wash"].clone();
            } else {
                p.content.get_mut(&id).unwrap()[0]
                    .as_mut()
                    .unwrap()
                    .root
                    .drivers
                    .clear();
            }
            let before = p.content.clone();
            import_classic(&mut p, Some(&links), None, &mut vec![]).unwrap();
            assert!(!p.scene.extensions.contains_key("schema.effects"));
            assert_eq!(p.authoring.unwrap().extra["templeCues"], links);
            assert_eq!(p.content, before);
        }
    }

    #[test]
    fn conversation_is_inert_and_only_in_the_opt_in_partition() {
        let mut project = seed();
        let source = json!({"messages":[
            {"role":"assistant","text":"First reply","status":"Applied"},
            {"role":"user","text":"Private request"},
            {"role":"assistant","text":"Private draft","status":"Draft"},
            {"role":"user","text":"Pending request"}],
            "effects":[{"name":"Not a link","ids":["fixture-1"]}],"invite":"sensitive-host-field"});
        let mut notes = vec![];
        import_classic(&mut project, None, Some(&source), &mut notes).unwrap();
        assert!(!project.scene.extensions.contains_key("schema.effects"));
        assert!(
            !serde_json::to_string(&project)
                .unwrap()
                .contains("sensitive-host-field")
        );
        let chat = project.scene.remove_extension(KEY, 1).unwrap().unwrap();
        assert_eq!(
            chat["messages"],
            json!([
                {"prompt":"","reply":"First reply","status":"Applied"},
                {"prompt":"Private request","reply":"Private draft","status":"Not applied"},
                {"prompt":"Pending request","reply":"","status":"Not applied"}
            ])
        );
        let exported = serde_json::to_string(&(project, notes)).unwrap();
        assert!(!exported.contains("Private request") && !exported.contains("Private draft"));
    }

    #[test]
    fn a_newer_conversation_cannot_be_overwritten_by_migration() {
        let (mut p, links) = example();
        *p.scene.extension_mut(KEY, 2).unwrap() = json!({"version":2});
        let before = p.clone();
        let commander = json!({"messages":[{"role":"user","text":"private"}]});
        assert!(import_classic(&mut p, Some(&links), Some(&commander), &mut vec![]).is_err());
        assert_eq!(before, p);
    }
}
