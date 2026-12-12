//! Keep the window thread available for the menu, pointer events, and web view. The
//! renderer can block on presentation. Consume a burst in order and draw its last state.
use super::{AppEvent, EventLoopProxy, Stage, Window};
use cc_view::scene::sh_assets::Snapshot;
use std::sync::{mpsc, Arc};

pub(super) enum Command {
    Resize(u32, u32),
    Redraw,
    Snapshot(mpsc::Sender<Snapshot>),
    Message { id: u64, text: String, repaint: bool },
}

pub(super) struct WindowStage(mpsc::SyncSender<Command>);

impl WindowStage {
    pub fn start(window: Arc<Window>, proxy: EventLoopProxy<AppEvent>) -> Option<Self> {
        // Creation of the window surface must stay on the main thread.
        let mut stage = Stage::attach(window.clone())?;
        let size = window.inner_size();
        stage.resize(size.width, size.height);
        let (sender, receiver) = mpsc::sync_channel(128);
        let worker = std::thread::Builder::new().name("cozyclay-stage".into()).spawn(move || {
            let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                // The viewport session and its asset / mesh callbacks are thread-local.
                cc_viewport::list::bind();
                while let Ok(first) = receiver.recv() {
                    let mut dirty = false;
                    let mut size = None;
                    for command in std::iter::once(first).chain(receiver.try_iter()).take(128) {
                        match command {
                            Command::Resize(w, h) => {
                                size = Some((w, h));
                                dirty = true;
                            }
                            Command::Redraw => dirty = true,
                            Command::Snapshot(reply) => {
                                let _ = reply.send(Snapshot::capture());
                            }
                            Command::Message { id, text, repaint } => {
                                let result = stage.handle(&text).ok_or_else(|| "unknown stage method".to_owned());
                                if proxy.send_event(AppEvent::Answer(id, result)).is_err() {
                                    return Ok(());
                                }
                                dirty |= repaint;
                            }
                        }
                    }
                    if let Some((w, h)) = size {
                        stage.resize(w, h);
                    }
                    if dirty {
                        stage.redraw();
                        if let Some(reason) = stage.failure() {
                            return Err(reason.to_owned());
                        }
                    }
                }
                Ok(())
            }));
            if let Err(reason) = run.unwrap_or_else(|_| Err("the native renderer stopped".into())) {
                let _ = proxy.send_event(AppEvent::StageFailed(reason));
            }
        });
        worker.ok().map(|_| Self(sender))
    }

    // Queue the snapshot behind preceding uploads. The IPC worker waits for it,
    // leaving the window thread free for edits during an export.
    pub fn snapshot(&self) -> Result<mpsc::Receiver<Snapshot>, String> {
        let (tx, rx) = mpsc::channel();
        self.send(Command::Snapshot(tx))?;
        Ok(rx)
    }

    pub fn send(&self, command: Command) -> Result<(), String> {
        self.0.try_send(command).map_err(|e| format!("cannot update the native stage: {e}"))
    }
}
