//! ThunderWhatsApp — a native WhatsApp client in Rust.
//!
//! How it works (same shape as ZapFast, much smaller):
//!   * `whatsapp-rust` speaks the WhatsApp protocol: QR pairing, end-to-end
//!     encrypted messages, session persistence. We write none of that.
//!   * A tokio runtime on its own thread owns the `Bot`.
//!   * The egui UI on the main thread talks to it only through channels:
//!     `Command` (UI -> backend) and `Event` (backend -> UI).
//!   * Chats are kept in memory and built from messages as they arrive.
//!     A full client reads the chat list from history sync / the SQLite
//!     store instead — see README "Next steps".

use std::collections::BTreeMap;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use egui::{Color32, ColorImage, TextureOptions};
use qrcode::types::Color as QrColor;
use qrcode::QrCode;
use whatsapp_rust::prelude::*;

/// Backend -> UI.
#[derive(Debug)]
enum Event {
    /// QR code string to scan with the phone.
    Qr(String),
    Connected,
    LoggedOut,
    /// A text message arrived (or one we sent, echoed back).
    Message {
        chat: String,
        from_me: bool,
        text: String,
    },
    Status(String),
}

/// UI -> backend.
#[derive(Debug)]
enum Command {
    /// Send `text` to a phone number (digits only, with country code).
    Send { number: String, text: String },
}

#[derive(Debug, Clone)]
struct ChatMsg {
    from_me: bool,
    text: String,
}

struct ThunderApp {
    events: Receiver<Event>,
    commands: tokio::sync::mpsc::UnboundedSender<Command>,
    qr_texture: Option<egui::TextureHandle>,
    status: String,
    connected: bool,
    chats: BTreeMap<String, Vec<ChatMsg>>,
    selected: Option<String>,
    number_input: String,
    compose: String,
}

impl ThunderApp {
    /// Send the composed message to the number in the "To" field.
    fn send_current(&mut self) {
        let text = self.compose.trim().to_string();
        if text.is_empty() {
            return;
        }
        let number: String = self
            .number_input
            .trim()
            .trim_start_matches('+')
            .chars()
            .filter(|c| c.is_ascii_digit())
            .collect();
        if number.is_empty() {
            self.status =
                "Type a phone number with country code first (e.g. 8801XXXXXXXXX).".to_string();
            return;
        }
        if self
            .commands
            .send(Command::Send {
                number: number.clone(),
                text,
            })
            .is_err()
        {
            self.status = "Backend is gone — restart the app.".to_string();
            return;
        }
        self.compose.clear();
        // Make the chat visible immediately; the sent message itself is
        // echoed into the list by the backend once WhatsApp accepts it.
        let jid = format!("{number}@s.whatsapp.net");
        self.chats.entry(jid.clone()).or_default();
        self.selected = Some(jid);
    }
}

impl eframe::App for ThunderApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Drain everything the backend sent since the last frame.
        while let Ok(ev) = self.events.try_recv() {
            match ev {
                Event::Qr(code) => {
                    self.status =
                        "Scan the QR code with WhatsApp → Settings → Linked devices.".into();
                    match qr_image(&code) {
                        Some(img) => {
                            self.qr_texture =
                                Some(ctx.load_texture("qr", img, TextureOptions::NEAREST));
                        }
                        None => {
                            self.status =
                                "QR code arrived but could not be drawn — see the terminal.".into();
                            eprintln!("QR code (scan with your phone):\n{code}");
                        }
                    }
                }
                Event::Connected => {
                    self.connected = true;
                    self.qr_texture = None;
                    self.status = "Connected.".into();
                }
                Event::LoggedOut => {
                    self.connected = false;
                    self.status = "Logged out — restart to pair again.".into();
                }
                Event::Message {
                    chat,
                    from_me,
                    text,
                } => {
                    self.chats
                        .entry(chat.clone())
                        .or_default()
                        .push(ChatMsg { from_me, text });
                    if self.selected.is_none() {
                        self.selected = Some(chat);
                    }
                    ctx.request_repaint();
                }
                Event::Status(s) => self.status = s,
            }
        }
        // Poll for new messages while the window is idle.
        ctx.request_repaint_after(Duration::from_millis(500));

        egui::TopBottomPanel::top("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("ThunderWhatsApp");
                ui.label(if self.connected {
                    "● connected"
                } else {
                    "○ not connected"
                });
                ui.label(&self.status);
            });
        });

        if !self.connected {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(24.0);
                    if let Some(tex) = &self.qr_texture {
                        ui.add(egui::Image::new(tex).fit_to_exact_size(egui::vec2(280.0, 280.0)));
                        ui.label(
                            "Scan with WhatsApp → Settings → Linked devices → Link a device",
                        );
                    } else {
                        ui.spinner();
                        ui.label(
                            "Waiting for the QR code… (first run only — afterwards the \
                             session in whatsapp.db is reused)",
                        );
                    }
                });
            });
            return;
        }

        egui::SidePanel::left("chats").show(ctx, |ui| {
            ui.heading("Chats");
            ui.separator();
            for (jid, msgs) in &self.chats {
                let last = msgs.last().map(|m| m.text.as_str()).unwrap_or("");
                let name = jid.split('@').next().unwrap_or(jid);
                let selected = self.selected.as_deref() == Some(jid.as_str());
                if ui
                    .selectable_label(selected, format!("{name}\n{last}"))
                    .clicked()
                {
                    self.selected = Some(jid.clone());
                    self.number_input = name.to_string();
                }
            }
            if self.chats.is_empty() {
                ui.label(
                    "No chats yet — message yourself from your phone, or type a \
                     number below to start a chat.",
                );
            }
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            if let Some(jid) = &self.selected {
                ui.heading(jid.split('@').next().unwrap_or(jid.as_str()));
                ui.separator();
                egui::ScrollArea::vertical().show(ui, |ui| {
                    if let Some(msgs) = self.chats.get(jid) {
                        for m in msgs {
                            let who = if m.from_me { "You" } else { "Them" };
                            ui.label(format!("{who}: {}", m.text));
                        }
                    }
                });
            } else {
                ui.label("Select a chat, or type a number below to start one.");
            }
            ui.separator();
            ui.horizontal(|ui| {
                ui.label("To:");
                ui.text_edit_singleline(&mut self.number_input);
                ui.label("Message:");
                let resp = ui.text_edit_singleline(&mut self.compose);
                let send_clicked = ui.button("Send").clicked();
                let enter_pressed =
                    resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if send_clicked || enter_pressed {
                    self.send_current();
                }
            });
        });
    }
}

/// Turn a QR string into an egui image, with a 4-module white quiet zone.
fn qr_image(qr_text: &str) -> Option<ColorImage> {
    let code = QrCode::new(qr_text.as_bytes()).ok()?;
    let w = code.width();
    let border = 4usize;
    let size = w + border * 2;
    let mut pixels = vec![Color32::WHITE; size * size];
    for (i, color) in code.to_colors().iter().enumerate() {
        if matches!(color, QrColor::Dark) {
            let x = i % w + border;
            let y = i / w + border;
            pixels[y * size + x] = Color32::BLACK;
        }
    }
    Some(ColorImage {
        size: [size, size],
        pixels,
    })
}

/// Runs the WhatsApp `Bot` on a tokio runtime in its own thread.
fn run_backend(
    events: Sender<Event>,
    mut commands: tokio::sync::mpsc::UnboundedReceiver<Command>,
) {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("tokio runtime");
    rt.block_on(async move {
        let store = match SqliteStore::open("whatsapp.db").await {
            Ok(store) => store,
            Err(e) => {
                let _ = events.send(Event::Status(format!("Could not open whatsapp.db: {e}")));
                return;
            }
        };

        let qr_tx = events.clone();
        let msg_tx = events.clone();
        let conn_tx = events.clone();
        let out_tx = events.clone();
        let send_tx = events.clone();

        let bot = match Bot::builder()
            .with_backend(store)
            .on_qr_code(move |code, _timeout| {
                let tx = qr_tx.clone();
                async move {
                    let _ = tx.send(Event::Qr(code));
                }
            })
            .on_connected(move |_client| {
                let tx = conn_tx.clone();
                async move {
                    let _ = tx.send(Event::Connected);
                }
            })
            .on_logged_out(move |_info| {
                let tx = out_tx.clone();
                async move {
                    let _ = tx.send(Event::LoggedOut);
                }
            })
            .on_message(move |ctx| {
                let tx = msg_tx.clone();
                async move {
                    if let Some(text) = ctx.message.text_content() {
                        let _ = tx.send(Event::Message {
                            chat: ctx.info.source.sender.to_string(),
                            from_me: ctx.info.source.is_from_me,
                            text: text.to_string(),
                        });
                    }
                }
            })
            .build()
            .await
        {
            Ok(bot) => bot,
            Err(e) => {
                let _ = events.send(Event::Status(format!("Could not start the bot: {e}")));
                return;
            }
        };

        // Sending happens from the UI thread's commands; the `Client` handle
        // is cheap to clone and safe to use from this task.
        let client = bot.client();
        tokio::spawn(async move {
            while let Some(cmd) = commands.recv().await {
                match cmd {
                    Command::Send { number, text } => {
                        let jid_str = format!("{number}@s.whatsapp.net");
                        let jid: Jid = match jid_str.parse() {
                            Ok(jid) => jid,
                            Err(e) => {
                                let _ = send_tx.send(Event::Status(format!(
                                    "Bad number '{number}': {e}"
                                )));
                                continue;
                            }
                        };
                        match client.send_message(jid, wa::Message::text(&text)).await {
                            Ok(sent) => {
                                let _ = send_tx.send(Event::Status(format!(
                                    "Sent ({})",
                                    sent.message_id
                                )));
                                let _ = send_tx.send(Event::Message {
                                    chat: jid_str,
                                    from_me: true,
                                    text,
                                });
                            }
                            Err(e) => {
                                let _ = send_tx
                                    .send(Event::Status(format!("Send failed: {e}")));
                            }
                        }
                    }
                }
            }
        });

        bot.run().await;
    });
}

fn main() -> eframe::Result<()> {
    let (event_tx, event_rx) = mpsc::channel::<Event>();
    let (cmd_tx, cmd_rx) = tokio::sync::mpsc::unbounded_channel::<Command>();

    thread::spawn(move || run_backend(event_tx, cmd_rx));

    let options = eframe::NativeOptions::default();
    eframe::run_native(
        "ThunderWhatsApp",
        options,
        Box::new(|_cc| {
            Ok(Box::new(ThunderApp {
                events: event_rx,
                commands: cmd_tx,
                qr_texture: None,
                status: "Starting…".to_string(),
                connected: false,
                chats: BTreeMap::new(),
                selected: None,
                number_input: String::new(),
                compose: String::new(),
            }))
        }),
    )
}
