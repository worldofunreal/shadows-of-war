use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use wasm_bindgen::prelude::*;
use web_sys::{CloseEvent, Event, MessageEvent, WebSocket};

fn wake_event_loop() {
    let global = js_sys::global();
    let Ok(value) = js_sys::Reflect::get(&global, &JsValue::from_str("SOW_wake_event_loop")) else {
        return;
    };
    let Ok(callback) = value.dyn_into::<js_sys::Function>() else {
        return;
    };
    let _ = callback.call0(&global);
}

pub struct SowClient {
    ws: WebSocket,
    pub rx: std::sync::mpsc::Receiver<Vec<u8>>,
    socket_closed: Arc<AtomicBool>,
    close_info: Arc<Mutex<Option<super::SocketCloseInfo>>>,
    _onmessage: Closure<dyn FnMut(MessageEvent)>,
    _onclose: Closure<dyn FnMut(CloseEvent)>,
    _onerror: Closure<dyn FnMut(Event)>,
    _onopen: Closure<dyn FnMut()>,
}

impl Drop for SowClient {
    fn drop(&mut self) {
        let state = self.ws.ready_state();
        if state == WebSocket::OPEN || state == WebSocket::CONNECTING {
            let _ = self.ws.close();
        }
        let _ = self.ws.set_onopen(None);
        let _ = self.ws.set_onclose(None);
        let _ = self.ws.set_onerror(None);
        let _ = self.ws.set_onmessage(None);
    }
}

impl SowClient {
    /// True after the browser fires `close` on the socket (idle kill, network drop, server reset).
    #[inline]
    pub fn is_socket_closed(&self) -> bool {
        self.socket_closed.load(Ordering::Relaxed)
    }

    pub fn close_info(&self) -> Option<super::SocketCloseInfo> {
        self.close_info.lock().ok()?.as_ref().cloned()
    }

    pub async fn connect(
        url: &str,
        protocols: Option<[&str; 2]>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let ws = if let Some(protocols) = protocols {
            let offered = js_sys::Array::new();
            for protocol in protocols {
                offered.push(&JsValue::from_str(protocol));
            }
            WebSocket::new_with_str_sequence(url, &offered)
        } else {
            WebSocket::new(url)
        }
        .map_err(|e| {
            e.as_string()
                .unwrap_or_else(|| "WebSocket creation failed".to_string())
        })?;

        ws.set_binary_type(web_sys::BinaryType::Arraybuffer);

        let (tx, rx) = std::sync::mpsc::channel::<Vec<u8>>();
        let socket_closed = Arc::new(AtomicBool::new(false));
        let close_info = Arc::new(Mutex::new(None));
        let error_event_seen = Arc::new(AtomicBool::new(false));
        let opened_at_ms = Arc::new(Mutex::new(None::<f64>));

        let (open_tx, open_rx) = futures_channel::oneshot::channel::<Result<(), String>>();
        let open_tx = std::rc::Rc::new(std::cell::RefCell::new(Some(open_tx)));

        let tx_clone = tx.clone();
        let onmessage_callback = Closure::<dyn FnMut(_)>::new(move |e: MessageEvent| {
            if let Ok(ab) = e.data().dyn_into::<js_sys::ArrayBuffer>() {
                let array = js_sys::Uint8Array::new(&ab);
                let mut data = vec![0; array.length() as usize];
                array.copy_to(&mut data);
                let len = data.len();
                let send_ok = tx_clone.send(data).is_ok();
                if !send_ok {
                    log::error!("[DIAG WS RX] mpsc tx send failed! bytes={}", len);
                }
                wake_event_loop();
            }
        });
        ws.set_onmessage(Some(onmessage_callback.as_ref().unchecked_ref()));

        let closed_flag = Arc::clone(&socket_closed);
        let close_info_onclose = Arc::clone(&close_info);
        let error_event_onclose = Arc::clone(&error_event_seen);
        let opened_at_onclose = Arc::clone(&opened_at_ms);
        let open_tx_close = std::rc::Rc::clone(&open_tx);
        let onclose_callback = Closure::<dyn FnMut(CloseEvent)>::new(move |event: CloseEvent| {
            let connection_duration_ms = opened_at_onclose
                .lock()
                .ok()
                .and_then(|opened_at| *opened_at)
                .map(|opened_at: f64| (js_sys::Date::now() - opened_at).max(0.0) as u64);
            let details = super::SocketCloseInfo {
                code: event.code(),
                reason: event.reason(),
                was_clean: event.was_clean(),
                error_event_seen: error_event_onclose.load(Ordering::Acquire),
                connection_duration_ms,
            };
            if let Ok(mut close_info) = close_info_onclose.lock() {
                *close_info = Some(details.clone());
            }
            closed_flag.store(true, Ordering::Release);
            wake_event_loop();
            if let Some(tx) = open_tx_close.borrow_mut().take() {
                let _ = tx.send(Err(format!(
                    "WebSocket closed before opening: {}",
                    details.describe()
                )));
            }
        });
        ws.set_onclose(Some(onclose_callback.as_ref().unchecked_ref()));

        let error_seen = Arc::clone(&error_event_seen);
        let onerror_callback = Closure::<dyn FnMut(_)>::new(move |_event: Event| {
            error_seen.store(true, Ordering::Release);
        });
        ws.set_onerror(Some(onerror_callback.as_ref().unchecked_ref()));

        let open_tx_open = std::rc::Rc::clone(&open_tx);
        let opened_at_onopen = Arc::clone(&opened_at_ms);
        let onopen_callback = Closure::<dyn FnMut()>::new(move || {
            if let Ok(mut opened_at) = opened_at_onopen.lock() {
                *opened_at = Some(js_sys::Date::now());
            }
            if let Some(tx) = open_tx_open.borrow_mut().take() {
                let _ = tx.send(Ok(()));
            }
        });
        ws.set_onopen(Some(onopen_callback.as_ref().unchecked_ref()));

        // Wait for open or close so failed handshakes retain the browser's close details.
        match open_rx.await {
            Ok(Ok(())) => Ok(Self {
                ws,
                rx,
                socket_closed,
                close_info,
                _onmessage: onmessage_callback,
                _onclose: onclose_callback,
                _onerror: onerror_callback,
                _onopen: onopen_callback,
            }),
            Ok(Err(e)) => {
                let _ = ws.set_onopen(None);
                let _ = ws.set_onclose(None);
                let _ = ws.set_onerror(None);
                let _ = ws.set_onmessage(None);
                Err(e.into())
            }
            Err(_) => {
                let _ = ws.set_onopen(None);
                let _ = ws.set_onclose(None);
                let _ = ws.set_onerror(None);
                let _ = ws.set_onmessage(None);
                Err("Connection channel dropped".into())
            }
        }
    }

    pub fn send(&self, msg: Vec<u8>) {
        if self.ws.ready_state() == WebSocket::OPEN {
            let array = js_sys::Uint8Array::from(msg.as_slice());
            let _ = self.ws.send_with_array_buffer(&array.buffer());
        } else {
            log::warn!(
                "Attempted to send on non-open WebSocket (state: {})",
                self.ws.ready_state()
            );
        }
    }
}
