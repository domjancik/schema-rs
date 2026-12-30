//! Browser-only device replacement. Keep Studio, the canvas and the capture
//! worker alive. A second loss goes directly to portable recovery.
use super::*;
use std::{cell::RefCell, rc::Rc};
use web_time::{Duration, Instant};
use winit::event_loop::{ControlFlow, EventLoopProxy};

type Replacement = (Adapter, Device, Queue);

pub(super) enum Recovery {
    Active,
    Waiting {
        deadline: Instant,
        result: Rc<RefCell<Option<Replacement>>>,
    },
    Restored,
}

pub(super) enum Transition {
    Continue,
    Suspend,
    Replace(Replacement),
    Download,
}

pub(super) fn watch(device: &Device, proxy: EventLoopProxy<()>) {
    device.set_device_lost_callback(move |_, _| {
        let _ = proxy.send_event(());
    });
}

async fn replace(instance: Instance) -> Option<Replacement> {
    // A browser adapter can only be used to request a device once.
    let adapter = instance
        .request_adapter(&RequestAdapterOptions::default())
        .await
        .ok()?;
    if adapter.limits().max_compute_workgroup_size_x < 256 {
        return None;
    }
    let (device, queue) = adapter.request_device(&Default::default()).await.ok()?;
    Some((adapter, device, queue))
}

impl Recovery {
    pub(super) fn step(
        &mut self,
        signal: bool,
        instance: &Instance,
        proxy: &EventLoopProxy<()>,
        el: &ActiveEventLoop,
    ) -> Transition {
        match self {
            Recovery::Active if signal => {
                let result = Rc::new(RefCell::new(None));
                let receiver = Rc::downgrade(&result);
                let instance = instance.clone();
                let proxy = proxy.clone();
                wasm_bindgen_futures::spawn_local(async move {
                    let next = replace(instance).await;
                    if let Some(receiver) = receiver.upgrade() {
                        receiver.replace(next);
                        let _ = proxy.send_event(());
                    }
                });
                let deadline = Instant::now() + Duration::from_secs(8);
                *self = Recovery::Waiting { deadline, result };
                el.set_control_flow(ControlFlow::WaitUntil(deadline));
                Transition::Suspend
            }
            Recovery::Waiting { deadline, result } => {
                // Consume the async result on its wake event only. Otherwise
                // the queued wake would look like a second device loss.
                if signal {
                    let next = result.take();
                    *self = Recovery::Restored;
                    el.set_control_flow(ControlFlow::Wait);
                    return next.map_or(Transition::Download, Transition::Replace);
                }
                if Instant::now() >= *deadline {
                    *self = Recovery::Restored;
                    return Transition::Download;
                }
                Transition::Suspend
            }
            Recovery::Restored if signal => Transition::Download,
            _ => Transition::Continue,
        }
    }
}
