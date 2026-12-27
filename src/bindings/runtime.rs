use super::*;
use std::collections::BTreeMap;

#[derive(Default)]
pub struct Runtime(BTreeMap<String, Route>);
struct Route {
    revision: u64,
    binding: Binding,
    drag: Drag,
    physical: Option<f64>,
    effect: Effect,
    active: bool,
    writer: Option<(String, u64)>,
}

impl Runtime {
    // A release follows its original route even if the author removed the binding.
    // The starting revision check invalidates that route and releases live signals.
    pub(super) fn active_id(&self, source: &Source) -> Option<String> {
        self.0
            .iter()
            .find(|(_, r)| r.active && &r.binding.source == source)
            .map(|(id, _)| id.clone())
    }
    pub fn state(&self, id: &str) -> (Option<f64>, Effect) {
        self.0
            .get(id)
            .map(|r| (r.physical, r.effect))
            .unwrap_or((None, Effect::Idle))
    }
    pub fn invalidate(&mut self, host: &mut EngineSession, id: &str) -> Result<()> {
        if let Some(Route {
            binding:
                Binding {
                    target: Target::Live(signal),
                    ..
                },
            ..
        }) = self.0.get(id)
        {
            signal.disconnect(host)?;
        }
        if let Some(route) = self.0.remove(id) {
            if let Some((owner, _)) = route.writer {
                host.cancel_parameter_gestures(&owner);
                host.cancel_parameter_buttons(&owner);
            }
        }
        Ok(())
    }
    pub fn disconnect(&mut self, host: &mut EngineSession, device: &str) -> Result<()> {
        let ids: Vec<_> = self
            .0
            .iter()
            .filter(|(_, r)| r.binding.source.device == device)
            .map(|(id, _)| id.clone())
            .collect();
        let mut result = Ok(());
        for id in ids {
            result = result.and(self.invalidate(host, &id));
        }
        result
    }
    pub fn gesture(
        &mut self,
        host: &mut EngineSession,
        id: &str,
        gesture: Gesture,
        expected: u64,
    ) -> Result<Effect> {
        if matches!(gesture, Gesture::Cancel) {
            self.invalidate(host, id)?;
            return Ok(Effect::Idle);
        }
        let result = self.process(host, id, gesture, expected);
        if result.is_err() {
            self.invalidate(host, id)?;
        }
        result
    }
    fn process(
        &mut self,
        host: &mut EngineSession,
        id: &str,
        gesture: Gesture,
        expected: u64,
    ) -> Result<Effect> {
        if self
            .0
            .get(id)
            .is_some_and(|r| r.active && matches!(r.binding.target, Target::Button { .. }))
        {
            if matches!(gesture, Gesture::End) {
                self.invalidate(host, id)?;
            }
            return Ok(Effect::Idle);
        }
        if expected != host.engine.revision() {
            return Err("Revision conflict, restart gesture".into());
        }
        if matches!(gesture, Gesture::Start { .. }) {
            if self.0.get(id).is_some_and(|r| r.active) {
                return Err("Duplicate gesture start".into());
            }
            let binding = assignments(host.engine.project())?
                .into_iter()
                .find(|b| b.id == id)
                .ok_or("Unknown assignment")?;
            if self.0.get(id).is_some_and(|r| r.binding != binding) {
                self.invalidate(host, id)?;
            }
            self.0.insert(
                id.into(),
                Route {
                    revision: expected,
                    binding,
                    drag: Drag::default(),
                    physical: None,
                    effect: Effect::Idle,
                    active: true,
                    writer: None,
                },
            );
        }
        let route = self
            .0
            .get_mut(id)
            .filter(|r| r.active && r.revision == expected)
            .ok_or("Gesture expired")?;
        route.active = !matches!(gesture, Gesture::End);
        if let Gesture::Start { value } | Gesture::Update { value } = gesture {
            route.physical = Some(value);
        }
        route.effect = if let Target::Button { reference, button } = &route.binding.target {
            use std::sync::atomic::{AtomicUsize, Ordering};
            static NEXT: AtomicUsize = AtomicUsize::new(1);
            let owner = format!("note-{}", NEXT.fetch_add(1, Ordering::Relaxed));
            route.revision =
                host.parameter_button(&owner, reference.clone(), button, true, expected)?;
            route.writer = Some((owner, 0));
            Effect::Idle
        } else if let Target::Live(signal) = &route.binding.target {
            if route.active {
                signal.send(host, route.physical.ok_or("Missing sample")?)?;
            } else if matches!(signal, Live::Pad { .. }) {
                signal.disconnect(host)?;
                route.physical = Some(0.);
            }
            Effect::Idle
        } else {
            let (response, accepted) = route.binding.read(host.engine.project())?;
            let effect = route.drag.step(gesture, response, accepted)?;
            if let Target::Public(target) = &route.binding.target {
                use crate::parameters::Gesture as Edit;
                match (&mut route.writer, effect) {
                    (None, Effect::Preview(value)) => {
                        // Distinct runtimes can drive the same binding. A failed contender
                        // must never release the holder when its own route is invalidated.
                        use std::sync::atomic::{AtomicUsize, Ordering};
                        static NEXT: AtomicUsize = AtomicUsize::new(1);
                        let owner = format!("controller-{}", NEXT.fetch_add(1, Ordering::Relaxed));
                        host.parameter_gesture(
                            &owner,
                            target.clone(),
                            1,
                            Edit::Begin { value },
                            expected,
                        )?;
                        route.writer = Some((owner, 1));
                    }
                    (Some((owner, seq)), Effect::Preview(value) | Effect::Commit(value)) => {
                        *seq = seq.checked_add(1).ok_or("Gesture sequence exhausted")?;
                        let end = matches!(effect, Effect::Commit(_));
                        let edit = if end {
                            Edit::End { value }
                        } else {
                            Edit::Update { value }
                        };
                        host.parameter_gesture(owner, target.clone(), *seq, edit, expected)?;
                        if end {
                            route.writer = None;
                        }
                    }
                    (None, Effect::Commit(_)) => return Err("Inactive controller gesture".into()),
                    _ => (),
                }
            } else if let Effect::Commit(value) = effect {
                host.command(route.binding.edit(value)?, Some(expected))?;
            }
            effect
        };
        Ok(route.effect)
    }
}
