//! Build a disposable surface proposal without invoking live editor actions.
use super::*;
use crate::instruments::typed;
use schema_rs::{parameters::catalogue, surface, surface_tabs};

fn append_controls(base: &Doc) -> Result<(Doc, String), String> {
    let mut pages = surface_tabs::load(base.source.as_deref())?;
    let mut page = surface::parse(surface::EXAMPLE)?;
    let template = page.root.find(4).ok_or("Missing slider")?.clone();
    page.root.children.clear();
    for d in catalogue(&base.project).iter().filter(|d| {
        d.fixture == base.fixture && d.layer == base.layer && d.writable && typed::numeric(d)
    }) {
        let mut slider = template.clone();
        let target = json!(d.reference);
        let read = slider
            .drivers
            .get_mut("Level")
            .ok_or("Missing slider read")?;
        read.properties.insert("Target".into(), target.clone());
        slider.properties.insert("Target".into(), target);
        page.root.children.push(slider);
    }
    let count = page.root.children.len();
    if count == 0 {
        return Err("Expose a writable number in this stack first".into());
    }
    if let Some(existing) = surface::load(base.source.as_deref())? {
        page.enabled = existing.enabled;
        let max_id = existing.root.max_id();
        max_id
            .checked_add(2 * count as u64 + 3)
            .ok_or("No surface IDs available")?;
        let mut next = max_id + 1;
        page.root.reidentify(&mut next);
    } else {
        let mut next = 1;
        page.root.reidentify(&mut next);
    }
    let name = format!("Stack {} controls", base.layer + 1);
    page.name = name.clone();
    let mut suffix = 2;
    while pages
        .iter()
        .any(|p| p.name.eq_ignore_ascii_case(&page.name))
    {
        page.name = format!("{name} {suffix}");
        suffix += 1;
    }
    let unit = if count == 1 { "slider" } else { "sliders" };
    let title = format!("Add {} · {count} {unit}", page.name);
    pages.push(page);
    let mut doc = base.clone();
    doc.project.authoring = Some(surface_tabs::store(
        base.authored()?.authoring.as_ref(),
        pages,
    )?);
    doc.read_authoring()?;
    Ok((doc, title))
}

impl Studio {
    pub(super) fn generate_controls(&mut self) -> Result<(), String> {
        let base = self.stagehand.draft.as_ref().map_or(&self.doc, |d| &d.doc);
        let (doc, title) = append_controls(base)?;
        self.stagehand_control_draft(doc, title)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appends_stack_only_controls_without_changing_the_original() {
        let mut s = Studio::new();
        s.write(
            "bundle",
            json!(schema_rs::instrument_package::breathing_demo().unwrap()),
        )
        .unwrap();
        let items = catalogue(&s.doc.project);
        let first = items
            .iter()
            .find(|d| d.writable && typed::numeric(d))
            .unwrap();
        s.doc.switch(first.fixture.clone(), first.layer);
        let before = surface_tabs::load(s.doc.source.as_deref()).unwrap();
        let (draft, _) = append_controls(&s.doc).unwrap();
        let pages = surface_tabs::load(draft.source.as_deref()).unwrap();
        assert_eq!(surface_tabs::load(s.doc.source.as_deref()).unwrap(), before);
        assert_eq!(pages.len(), before.len() + 1);
        assert_eq!(&pages[..before.len()], before.as_slice());
        let sliders = &pages.last().unwrap().root.children;
        let expected: Vec<_> = items
            .iter()
            .filter(|d| {
                d.fixture == first.fixture
                    && d.layer == first.layer
                    && d.writable
                    && typed::numeric(d)
            })
            .map(|d| json!(d.reference))
            .collect();
        assert_eq!(sliders.len(), expected.len());
        for (slider, target) in sliders.iter().zip(expected) {
            assert_eq!(slider.properties["Target"], target);
            assert_eq!(slider.drivers["Level"].properties["Target"], target);
        }
        let (again, _) = append_controls(&draft).unwrap();
        let more = surface_tabs::load(again.source.as_deref()).unwrap();
        assert_eq!(&more[..pages.len()], pages.as_slice());
        assert_ne!(more.last().unwrap().name, pages.last().unwrap().name);
    }

    #[test]
    fn does_not_fall_back_to_another_stack() {
        let mut s = Studio::new();
        s.doc.fixture.clear();
        assert!(append_controls(&s.doc).is_err());
    }
}
