//! Attach the upstream server to the existing evaluation worker. Only the
//! worker may mutate EngineSession or choose a frame for the sender.
use super::*;
use crate::node::sharing::Start;
use schema_rs::remote::Server;
use std::sync::mpsc::Receiver;

impl Mixer {
    pub(super) fn host_requests(&mut self, requests: &Receiver<Option<Start>>) {
        for request in requests.try_iter() {
            if let Some(mut server) = self.remote.take() {
                server.stop();
            }
            let Some(Start { addr, pin, ready }) = request else {
                continue;
            };
            let origins = crate::node::sharing::origins();
            match Server::start(addr.into(), pin, origins) {
                Ok(mut server) => {
                    let bound = server.addr();
                    if ready.send(Ok(bound)).is_ok() {
                        self.remote = Some(server);
                    } else {
                        server.stop();
                    }
                }
                Err(e) => {
                    let _ = ready.send(Err(format!("Cannot share {addr} · {e}")));
                }
            }
        }
    }
    pub(super) fn grant_requests(
        &mut self,
        requests: &Receiver<crate::node::sharing::GrantRequest>,
        issued: &mut [Option<(
            schema_rs::remote::InstrumentGrant,
            std::sync::mpsc::Sender<()>,
        )>; 2],
    ) {
        for slot in issued.iter_mut() {
            if slot.as_ref().is_some_and(|(g, _)| !g.valid()) {
                *slot = None
            }
        }
        for request in requests.try_iter() {
            let Some(server) = &self.remote else { continue };
            let Some(slot) = issued.get_mut(request.slot) else {
                continue;
            };
            let Some((reviewed, origin, reply)) = request.issue else {
                if let Some((old, _)) = slot.take() {
                    server.revoke_instrument_token(&old.token)
                }
                continue;
            };
            if !reviewed.current(&self.live) {
                let _ = reply.send(Err("Project changed · review and try again".into()));
                continue;
            }
            match server.issue_scoped_token(
                ["phone", "tablet"][request.slot],
                Some(origin),
                &self.live,
                reviewed.scope,
            ) {
                Ok(grant) => {
                    let (life, watch) = std::sync::mpsc::channel();
                    if reply.send(Ok((grant.token.clone(), watch))).is_ok() {
                        *slot = Some((grant, life))
                    } else {
                        server.revoke_instrument_token(&grant.token)
                    }
                }
                Err(e) => {
                    let _ = reply.send(Err(e));
                }
            }
        }
    }
    pub(super) fn pump_remote(&mut self) {
        let Some(server) = &mut self.remote else {
            return;
        };
        let output = self.output.as_ref().map(|b| b.state()).unwrap_or_default();
        let before = self.session.studio_revision();
        server.pump(
            &mut self.session,
            json!({"active":output.active,"stopping":output.stopping}),
        );
        if self.session.studio_revision() != before {
            self.read.remote_edit = true;
            self.update_audition(Value::Null);
        }
    }
}
