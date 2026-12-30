//! Draft editing and borrowed snapshots for clients that own an authoring timeline.
use super::*;

/// Change one parameter in an unpublished draft. The caller must validate and
/// commit the complete draft, including any dependent fallback values.
pub fn edit_parameter(project: &mut Project, command: Command) -> Result<()> {
    match command {
        Command::SetDriver { .. }
        | Command::SetProperty { .. }
        | Command::SetDriverRange { .. } => edit(project, command, 0),
        _ => Err("Expected a parameter command".into()),
    }
}
impl Engine {
    /// History storage order, with the next undo or redo at the end.
    pub fn previous(&self, index: usize, redo: bool) -> Option<&Project> {
        (if redo { &self.redo } else { &self.undo })
            .get(index)
            .map(|e| e.0.as_ref())
    }
    pub fn named(&self, name: &str) -> Option<&Project> {
        self.checkpoints.get(name).map(|p| p.as_ref())
    }
    pub fn undo_depth(&self) -> usize {
        self.undo.len()
    }
    /// Reconcile a published runtime change without treating it as a gesture.
    pub fn reconcile_current(&mut self, project: Project) -> Result<()> {
        if self.project != project {
            let prepared = crate::scenic::with_plugins(self.plugins(), || {
                Self::prepare_internal(
                    self.project.clone(),
                    Command::ReplaceProject {
                        project: Box::new(project),
                    },
                )
            })?;
            self.install(prepared)?;
        }
        Ok(())
    }
}
