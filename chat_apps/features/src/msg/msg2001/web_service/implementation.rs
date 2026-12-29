use crate::common::contract::ClientEvent;
use crate::common::contract::ServerEvent;
use crate::common::domain::ChatMessage;
use crate::msg::msg2001::web_service::socket::ChatSocket;
use leptos::prelude::*;
use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Default)]
pub struct RoomConnection {
    socket: RefCell<Option<ChatSocket>>,
    generation: Cell<u64>,
    alive: Cell<bool>,
}

impl RoomConnection {
    pub fn dispose(&self) {
        self.alive.set(false);
        self.generation.set(self.generation.get().wrapping_add(1));
        self.socket.borrow_mut().take();
    }
    pub fn connect(
        self: &Rc<Self>,
        room: &str,
        messages: WriteSignal<Vec<ChatMessage>>,
        status: WriteSignal<String>,
        send_feedback: WriteSignal<String>,
        failed: RwSignal<bool>,
        busy: RwSignal<bool>,
        connected: RwSignal<bool>,
        history: Callback<()>,
    ) {
        self.socket.borrow_mut().take();
        self.alive.set(true);
        let generation = self.generation.get().wrapping_add(1);
        self.generation.set(generation);
        connected.set(false);
        busy.set(true);
        let location = web_sys::window().unwrap().location();
        let protocol = if location.protocol().unwrap() == "https:" {
            "wss"
        } else {
            "ws"
        };
        let url = format!(
            "{protocol}://{}/msg/msg2001/create-message/{room}",
            location.host().unwrap()
        );
        let received = Rc::downgrade(self);
        let changed = Rc::downgrade(self);
        let result = crate::msg::msg2001::web_service::socket::ChatSocket::connect(
            &url,
            move |event| {
                if !received
                    .upgrade()
                    .is_some_and(|c| c.alive.get() && c.generation.get() == generation)
                {
                    return;
                }
                match event {
                    crate::common::contract::ServerEvent::MessageCreated(message) => {
                        messages.update(|rows| {
                            if !rows.iter().any(|r| r.id == message.id) {
                                rows.push(message);
                            }
                        });
                    }
                    crate::common::contract::ServerEvent::Error { message, .. } => {
                        send_feedback.set(message);
                    }
                    _ => {}
                }
            },
            move |text| {
                if !changed
                    .upgrade()
                    .is_some_and(|c| c.alive.get() && c.generation.get() == generation)
                {
                    return;
                }
                connected.set(text == "已連線");
                status.set(text.into());
                if text == "已連線" {
                    busy.set(false);
                    failed.set(false);
                    send_feedback.set(String::new());
                    history.run(());
                } else if text != "連線中..." {
                    busy.set(false);
                    failed.set(true);
                }
            },
        );
        match result {
            Ok(socket) => *self.socket.borrow_mut() = Some(socket),
            Err(_) => {
                busy.set(false);
                failed.set(true);
                status.set("連線失敗，請重新登入或稍後重試".into());
            }
        }
    }
    pub fn send(&self, event: &ClientEvent) -> Result<(), String> {
        self.socket
            .borrow()
            .as_ref()
            .ok_or_else(|| "尚未連線".to_owned())?
            .send(event)
    }
}
