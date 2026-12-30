//! Disposable project for the browser interaction regression. No installed shows or output.
use super::*;
use parameters::{ParameterEdit, ParameterRef};

impl Studio {
    pub(crate) fn curve_trial(&mut self) -> Result<(), String> {
        self.doc = Doc::new(Project::demo());
        let mut lanes = vec![];
        for (i, (name, prop, values, shapes)) in [
            (
                "Pulse speed",
                "Period",
                [0.14, 1.55, 0.33, 1.88, 0.55, 1.2, 0.14],
                [4, 3, 4, 2, 1, 4],
            ),
            (
                "Peak intensity",
                "Maximum",
                [0.3, 0.9, 0.55, 0.88, 0.42, 0.95, 0.3],
                [2, 1, 0, 3, 4, 2],
            ),
            (
                "Base intensity",
                "Minimum",
                [0.1, 0.66, 0.18, 0.54, 0.14, 0.72, 0.1],
                [0, 4, 1, 0, 3, 4],
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let fixture = format!("fixture-{}", i + 1);
            let root = &self.doc.project.content[&fixture][0].as_ref().unwrap().root;
            let map = &root.drivers["Value"].children[0];
            let node = if i == 0 { &map.children[0] } else { map };
            let reference = ParameterRef {
                instance: format!("Wash-0{}", i + 1),
                parameter: prop.to_lowercase(),
            };
            let mut definition =
                parameters::suggest_definition(node, prop).ok_or("Missing definition")?;
            definition.label = name.into();
            if i > 0 {
                definition.min = 0.;
                definition.max = 1.;
            }
            let edit = ParameterEdit::Expose {
                reference: reference.clone(),
                fixture,
                layer: 0,
                owner: root.id,
                node: node.id,
                definition,
            };
            self.command_edit(self.doc.clone(), "Expose", Command::Parameter { edit })?;
            let keys = values
                .iter()
                .enumerate()
                .map(|(j, v)| {
                    let (_, linear, ease) = TRANSITIONS[shapes.get(j).copied().unwrap_or(1)];
                    Key {
                        at: j as f64 * 4.,
                        value: json!(v),
                        linear,
                        ease,
                    }
                })
                .collect();
            lanes.push(Lane {
                id: format!("wash-{i}"),
                target: reference,
                keys,
                stack: None,
                muted: false,
            });
        }
        let mut lib = Library::default();
        lib.timelines.insert(
            "dusk".into(),
            Timeline {
                name: "Dusk   /   Front washes".into(),
                duration: 24.,
                tempo: vec![Tempo { at: 0., bpm: 120. }],
                lanes,
                clips: vec![],
            },
        );
        self.save_sequence(lib)?;
        self.sequence.pick("dusk");
        self.sequence.lane = Some("wash-0".into());
        self.layout.items.insert(4, "Timeline".into());
        self.layout.maximized = Some(4);
        self.publish(true);
        Ok(())
    }
}
