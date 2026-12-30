//! An imported project is read-only input to a branch edit. Never activate
//! its workspace, history, chat, output or project identity.
use super::*;
use crate::hierarchy::branches;
use std::collections::BTreeSet;

#[cfg(test)]
#[test]
fn assembly_review_is_atomic_and_bound_to_the_open_project() {
    let mut source = Studio::new();
    source.build_layout();
    source.doc.temple_pack = Some(Arc::from(
        include_bytes!("../../assets/temple/temple.glb").as_slice(),
    ));
    source.do_builder("add:door").unwrap();
    source.do_builder("toplight:parent").unwrap();
    source.stagehand_submit("Wash the lights in blue").unwrap();
    source.stagehand_action("apply").unwrap();
    let raw = source.portable_copy(true).unwrap();
    let mut s = Studio::new();
    s.build_layout();
    s.do_builder("add:box").unwrap();
    let original = s.doc.project.clone();
    s.load_assembly(&raw).unwrap();
    s.assembly_action("pick:0").unwrap();
    let review = &s
        .builder
        .assembly
        .as_ref()
        .unwrap()
        .review
        .as_ref()
        .unwrap()
        .1;
    assert!(
        review
            .iter()
            .any(|line| line == "1 object · 1 unpatched light")
    );
    assert!(review.iter().any(|line| line.contains("Temple kit")));
    assert_eq!(s.doc.project, original);
    s.do_builder("add:open-box").unwrap();
    assert!(s.assembly_action("apply").unwrap_err().contains("changed"));
    s.assembly_action("cancel").unwrap();
    let before = s.doc.project.clone();
    let count = s.undo.len();
    s.load_assembly(&raw).unwrap();
    s.assembly_action("pick:0").unwrap();
    s.assembly_action("apply").unwrap();
    assert_eq!(s.undo.len(), count + 1);
    assert_eq!(s.doc.project.fixtures.len(), before.fixtures.len() + 1);
    assert!(
        !s.doc
            .project
            .scene
            .extensions
            .contains_key("schema.stagehand")
    );
    let added = s.doc.project.clone();
    s.action("undo");
    assert_eq!(s.doc.project, before);
    s.action("redo");
    assert_eq!(s.doc.project, added);
    s.load_assembly(&raw).unwrap();
    s.project_action("copy").unwrap();
    assert!(s.builder.assembly.is_none());
}

pub(super) struct Import {
    source: Doc,
    roots: Vec<String>,
    revision: u64,
    review: Option<(usize, Vec<String>)>,
    repaired: bool,
}

impl Studio {
    pub(crate) fn clear_assembly(&mut self) {
        self.builder.assembly = None;
    }

    fn assembly_guard(&self) -> Result<(), String> {
        self.hierarchy_guard()?;
        if !self.extension_enabled("schema.builder") {
            return Err("Enable Builder to import objects".into());
        }
        if self.output_state().busy()
            || self.preview
            || self.drag.is_some()
            || self.stagehand_busy()
            || self.repatch.is_some()
            || self.cloud.pending
        {
            return Err("Finish editing and stop output before importing objects".into());
        }
        Ok(())
    }

    pub(crate) fn load_assembly(&mut self, raw: &str) -> Result<(), String> {
        self.assembly_guard()?;
        let (mut source, repaired) = Self::decode_portable(raw)?;
        source.project.project_scene()?;
        source.validate()?;
        // Never display a source conversation, or use it to refine the current project.
        crate::stagehand::omit_conversation(&mut source.project);
        let roots: Vec<_> = source
            .project
            .scene
            .nodes
            .iter()
            .filter(|(_, n)| Self::reusable(n))
            .map(|(id, _)| id.clone())
            .collect();
        if roots.is_empty() {
            return Err("This project has no reusable scene objects".into());
        }
        self.builder.library.action("project");
        self.builder.library.action("clear");
        self.builder.assembly = Some(Box::new(Import {
            source,
            roots,
            revision: self.serial,
            review: None,
            repaired,
        }));
        self.say("Choose an object to review its children and lights");
        Ok(())
    }

    fn assemble(&self, input: &Import, index: usize) -> Result<(Doc, String, Vec<String>), String> {
        self.assembly_guard()?;
        if input.revision != self.serial {
            return Err("Project changed · reopen the source file".into());
        }
        let id = input.roots.get(index).ok_or("Choose a source object")?;
        let mut next = self.doc.clone();
        let root = branches::import_branch(&input.source, &mut next, id, &self.providers)?;
        next.reconcile_pose(&self.doc)?;
        self.guard_extension_links(&mut next)?;
        next.validate()?;
        let scene = &next.project.scene;
        let branch = branches::branch(&next, &root)?;
        let nodes = branch.iter().map(|k| &scene.nodes[k]);
        let lights = nodes.clone().filter(|n| n.fixture.is_some()).count();
        let assets: BTreeSet<_> = nodes
            .clone()
            .filter_map(|n| n.data["resource"].as_str())
            .collect();
        let reused = assets
            .iter()
            .filter(|k| self.doc.modules.contains_key(**k))
            .count();
        let count = |n: usize, word: &str| format!("{n} {word}{}", if n == 1 { "" } else { "s" });
        let mut lines = vec![
            format!("Import {}", scene.nodes[&root].name),
            format!(
                "{} · {}",
                count(branch.len() - lights, "object"),
                count(lights, "unpatched light")
            ),
            "Internal links only · patch unchanged".into(),
        ];
        if !assets.is_empty() {
            lines.push(format!(
                "{} · {reused} reused",
                count(assets.len() - reused, "new file")
            ));
        }
        if nodes
            .clone()
            .any(|n| crate::construction::temple_mesh(&n.kind))
        {
            lines.push(
                if input.repaired {
                    "Temple kit restored from this installation"
                } else if self.doc.temple_pack.is_some() || crate::construction::INSTALLED.is_some()
                {
                    "Reuses the Temple kit"
                } else {
                    "Adds the Temple kit"
                }
                .into(),
            );
        }
        let original = branches::branch(&input.source, id)?;
        let old_names: BTreeSet<_> = self
            .doc
            .project
            .scene
            .nodes
            .values()
            .map(|n| n.name.to_lowercase())
            .chain(
                self.doc
                    .project
                    .fixtures
                    .iter()
                    .flat_map(|f| [f.id.to_lowercase(), f.name.to_lowercase()]),
            )
            .collect();
        let conflicts = original
            .iter()
            .filter(|k| {
                old_names.contains(&input.source.project.scene.nodes[*k].name.to_lowercase())
            })
            .count();
        if conflicts > 0 {
            lines.push(format!("{} renamed", count(conflicts, "duplicate name")))
        }
        Ok((next, root, lines))
    }

    pub(super) fn assembly_action(&mut self, arg: &str) -> Result<(), String> {
        if arg == "cancel" {
            self.clear_assembly();
            return Ok(());
        }
        self.assembly_guard()?;
        if arg == "file" {
            self.clear_assembly();
            return self.import("assembly");
        }
        let Some(input) = self.builder.assembly.as_ref() else {
            return Err("Choose a portable project first".into());
        };
        if arg == "apply" {
            let (index, review) = input.review.as_ref().ok_or("Review an object first")?;
            let (next, root, lines) = self.assemble(input, *index)?;
            if &lines != review {
                return Err("Import changed · review it again".into());
            }
            self.commit(next, "Imported scene assembly")?;
            self.clear_assembly();
            self.select_placed(Target::Object(root));
            return Ok(());
        }
        if let Some(idx) = arg.strip_prefix("pick:") {
            let idx = idx.parse().map_err(|_| "Invalid source")?;
            let result = self.assemble(input, idx);
            let input = self.builder.assembly.as_mut().unwrap();
            input.review = None;
            let (_, _, lines) = result?;
            input.review = Some((idx, lines));
            return Ok(());
        }
        let input = self.builder.assembly.as_mut().unwrap();
        match arg {
            "back" => input.review = None,
            "prev" => self.builder.library.page = self.builder.library.page.saturating_sub(1),
            "next" => self.builder.library.page = self.builder.library.page.saturating_add(1),
            _ => return Err("Unknown assembly action".into()),
        }
        Ok(())
    }

    pub(super) fn assembly_panel(&self, c: &mut Canvas, r: Box2, mut y: f32) -> f32 {
        let Some(input) = self.builder.assembly.as_ref() else {
            return y;
        };
        let width = r.w;
        c.caption(
            r.part(0., y, width, 22.),
            &input.source.project.name,
            12.,
            MINT,
        );
        y += 25.;
        if input.revision != self.serial {
            c.caption(
                r.part(0., y, width, 24.),
                "Project changed · reopen the source",
                12.,
                GOLD,
            );
            y += 28.;
            c.btn(
                r.part(0., y, width, 26.),
                "builder:assembly:file",
                "Choose file again…",
                false,
            );
            y += 30.;
        } else if let Some((_, lines)) = &input.review {
            for (i, line) in lines.iter().enumerate() {
                let row = r.part(0., y, width, 22.);
                c.caption(row, line, 12., if i == 0 { WHITE } else { DIM });
                if row.has(c.at) {
                    c.port_hint = Some(line.clone())
                }
                y += 22.;
            }
            c.btn(
                r.part(0., y, width, 28.),
                "builder:assembly:apply",
                "Import assembly",
                true,
            );
            y += 32.;
            c.btn(
                r.part(0., y, width, 26.),
                "builder:assembly:back",
                "Choose another",
                false,
            );
            y += 30.;
        } else {
            let lib = &self.builder.library;
            let matches: Vec<_> = input
                .roots
                .iter()
                .enumerate()
                .filter(|(_, id)| {
                    let node = &input.source.project.scene.nodes[*id];
                    lib.matches(&node.kind, &node.name)
                })
                .collect();
            let pages = matches.len().div_ceil(5);
            let page = lib.page.min(pages.saturating_sub(1));
            for &(i, id) in matches.iter().skip(page * 5).take(5) {
                let n = &input.source.project.scene.nodes[id];
                let row = r.part(0., y, width, 27.);
                c.outline(row, 4., if row.has(c.at) { HOVER } else { BASE }, EDGE);
                c.caption(row.inset(4.), &n.name, 12., WHITE);
                c.hit(
                    row,
                    format!("builder:assembly:pick:{i}"),
                    format!("Review {} · {} · {id}", n.name, n.kind),
                );
                y += 30.;
            }
            if matches.is_empty() {
                c.caption(r.part(0., y, width, 23.), "No matching objects", 12., DIM);
                y += 25.;
            }
            if pages > 1 {
                if page > 0 {
                    c.btn(r.part(0., y, 30., 24.), "builder:assembly:prev", "‹", false)
                }
                c.caption(
                    r.part(36., y, width - 72., 24.),
                    &format!("{} / {pages}", page + 1),
                    12.,
                    DIM,
                );
                if page + 1 < pages {
                    c.btn(
                        r.part(width - 30., y, 30., 24.),
                        "builder:assembly:next",
                        "›",
                        false,
                    )
                }
                y += 28.;
            }
        }
        c.btn(
            r.part(0., y, width, 26.),
            "builder:assembly:cancel",
            "Cancel",
            false,
        );
        y + 32.
    }
}
