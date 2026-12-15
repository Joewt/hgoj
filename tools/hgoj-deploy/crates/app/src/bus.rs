use std::future::Future;
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;

use gpui::Context;
use hgoj_deploy_core::service::{AppState, EventSink};
use hgoj_deploy_core::{AppError, DeployEvent, ErrorPayload};
use tokio::runtime::{Builder, Handle};

use crate::app::AppRoot;

pub type UiCallback = Box<dyn FnOnce(&mut AppRoot, &mut Context<AppRoot>) + Send>;

pub enum UiMessage {
    Deploy(DeployEvent),
    Callback(UiCallback),
}

type WorkerCommand = Box<dyn FnOnce(Arc<AppState>, Handle) + Send>;

struct UiSink {
    tx: Sender<UiMessage>,
}

impl EventSink for UiSink {
    fn emit(&self, event: DeployEvent) {
        let _ = self.tx.send(UiMessage::Deploy(event));
    }
}

pub struct ServiceRuntime {
    cmd_tx: Option<Sender<WorkerCommand>>,
    ui_tx: Sender<UiMessage>,
    thread: Option<JoinHandle<()>>,
}

impl ServiceRuntime {
    pub fn start(ui_tx: Sender<UiMessage>) -> Result<Self, ErrorPayload> {
        let (cmd_tx, cmd_rx) = mpsc::channel::<WorkerCommand>();
        let (ready_tx, ready_rx) = mpsc::channel::<Result<(), ErrorPayload>>();
        let sink_tx = ui_tx.clone();
        let thread = std::thread::Builder::new()
            .name("hgoj-deploy-service".into())
            .spawn(move || {
                let runtime = match Builder::new_multi_thread().enable_all().build() {
                    Ok(runtime) => runtime,
                    Err(error) => {
                        let _ = ready_tx.send(Err(ErrorPayload {
                            code: "internal.error".into(),
                            message: format!("Failed to create tokio runtime: {error}"),
                            params: Default::default(),
                            detail: None,
                        }));
                        return;
                    }
                };
                let state = match runtime.block_on(AppState::new(Arc::new(UiSink { tx: sink_tx })))
                {
                    Ok(state) => state,
                    Err(error) => {
                        let _ = ready_tx.send(Err(error.into_payload()));
                        return;
                    }
                };
                let _ = ready_tx.send(Ok(()));
                let state = Arc::new(state);
                while let Ok(command) = cmd_rx.recv() {
                    let handle = runtime.handle().clone();
                    command(state.clone(), handle);
                }
                runtime.block_on(state.shutdown());
            })
            .map_err(|error| ErrorPayload {
                code: "internal.error".into(),
                message: format!("Failed to spawn service thread: {error}"),
                params: Default::default(),
                detail: None,
            })?;

        match ready_rx.recv() {
            Ok(Ok(())) => Ok(Self {
                cmd_tx: Some(cmd_tx),
                ui_tx,
                thread: Some(thread),
            }),
            Ok(Err(error)) => Err(error),
            Err(_) => Err(ErrorPayload {
                code: "internal.error".into(),
                message: "Service thread exited before initialization".into(),
                params: Default::default(),
                detail: None,
            }),
        }
    }

    pub fn spawn_result<F, Fut, T, C>(&self, task: F, callback: C)
    where
        F: FnOnce(Arc<AppState>) -> Fut + Send + 'static,
        Fut: Future<Output = Result<T, AppError>> + Send + 'static,
        T: Send + 'static,
        C: FnOnce(Result<T, ErrorPayload>, &mut AppRoot, &mut Context<AppRoot>) + Send + 'static,
    {
        let Some(cmd_tx) = &self.cmd_tx else {
            return;
        };
        let ui_tx = self.ui_tx.clone();
        let command: WorkerCommand = Box::new(move |state, handle| {
            handle.spawn(async move {
                let result = task(state).await.map_err(|error| error.into_payload());
                let _ = ui_tx.send(UiMessage::Callback(Box::new(move |root, cx| {
                    callback(result, root, cx);
                })));
            });
        });
        let _ = cmd_tx.send(command);
    }

    pub fn shutdown(&mut self) {
        self.cmd_tx.take();
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for ServiceRuntime {
    fn drop(&mut self) {
        self.cmd_tx.take();
    }
}
