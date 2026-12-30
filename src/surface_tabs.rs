//! A tabbed surface is still a single engine Surface. Its direct children are
//! Columns, so unextended clients can render the whole layout in order.
//! Only the tab names need additional metadata. Keep widget IDs global.
use crate::model::{Authoring, Stack};
use crate::surface;
use serde::{Deserialize, Serialize};

const KEY: &str = "instrument_surface_tabs";
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tab {
    pub id: u64,
    pub name: String,
}

pub fn labels(a: Option<&Authoring>, stack: &Stack) -> Option<Vec<Tab>> {
    let raw = a?.extra.get(KEY)?;
    if raw["version"] != 1 {
        return None;
    }
    let tabs: Vec<Tab> = serde_json::from_value(raw["tabs"].clone()).ok()?;
    valid(&tabs, stack).then_some(tabs)
}

fn valid(tabs: &[Tab], stack: &Stack) -> bool {
    tabs.len() >= 2
        && tabs.len() == stack.root.children.len()
        && tabs.iter().zip(&stack.root.children).all(|(t, node)| {
            t.id == node.id
                && node.behavior == "Column"
                && !t.name.trim().is_empty()
                && t.name.chars().count() <= 80
                && !t.name.chars().any(char::is_control)
        })
}

pub fn split(mut stack: Stack, tabs: Option<&[Tab]>) -> Vec<Stack> {
    let Some(tabs) = tabs.filter(|v| valid(v, &stack)) else {
        return vec![stack];
    };
    std::mem::take(&mut stack.root.children)
        .into_iter()
        .zip(tabs)
        .map(|(mut root, t)| {
            root.behavior = "Surface".into();
            Stack {
                name: t.name.clone(),
                enabled: stack.enabled,
                root,
            }
        })
        .collect()
}

pub fn load(a: Option<&Authoring>) -> Result<Vec<Stack>, String> {
    let Some(stack) = surface::load(a)? else {
        return Ok(vec![]);
    };
    let tabs = labels(a, &stack);
    if a.is_some_and(|a| a.extra.contains_key(KEY)) && tabs.is_none() {
        return Err("Surface tabs do not match the saved layout".into());
    }
    Ok(split(stack, tabs.as_deref()))
}

pub fn store(a: Option<&Authoring>, mut pages: Vec<Stack>) -> Result<Authoring, String> {
    let first = pages.first().ok_or("Keep at least one surface")?;
    if pages.len() == 1 {
        let mut next = surface::store(a, pages.remove(0))?;
        next.extra.remove(KEY);
        return Ok(next);
    }
    let existing = surface::load(a)?;
    let mut layout = if let Some(previous) = existing.filter(|s| labels(a, s).is_some()) {
        previous
    } else {
        let mut s = first.clone();
        s.root.id = pages.iter().map(|p| p.root.max_id()).max().unwrap() + 1;
        s
    };
    layout.name = "Surfaces".into();
    layout.root.children.clear();
    let mut tabs = vec![];
    for page in pages {
        surface::validate(&page)?;
        if page.enabled != layout.enabled {
            return Err("Surface enablement must match".into());
        }
        let mut node = page.root;
        tabs.push(Tab {
            id: node.id,
            name: page.name,
        });
        node.behavior = "Column".into();
        layout.root.children.push(node);
    }
    if !valid(&tabs, &layout) {
        return Err("Use surface names of 1–80 characters".into());
    }
    let mut next = surface::store(a, layout)?;
    next.extra
        .insert(KEY.into(), serde_json::json!({"version":1,"tabs":tabs}));
    next.validate()?;
    Ok(next)
}
