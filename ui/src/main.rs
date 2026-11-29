#![forbid(unsafe_code)]
use eframe::egui;
use hermes_mail_core::DeliveryState;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Folder {
    Inbox,
    Sent,
    Drafts,
    Outbox,
    Archive,
    Trash,
    Security,
}
impl Folder {
    fn label(self) -> &'static str {
        match self {
            Self::Inbox => "Inbox",
            Self::Sent => "Sent",
            Self::Drafts => "Drafts",
            Self::Outbox => "Outbox",
            Self::Archive => "Archive",
            Self::Trash => "Trash",
            Self::Security => "Security",
        }
    }
}
struct Message {
    from: String,
    subject: String,
    body: String,
    folder: Folder,
    unread: bool,
    delivery: Option<DeliveryState>,
}
#[derive(Default)]
struct Draft {
    to: String,
    subject: String,
    body: String,
}
struct Hermes {
    folder: Folder,
    messages: Vec<Message>,
    selected: Option<usize>,
    search: String,
    draft: Option<Draft>,
    locked: bool,
    dark: bool,
    status: String,
}
impl Default for Hermes {
    fn default() -> Self {
        Self {
            folder: Folder::Inbox,
            messages: vec![
                Message {
                    from: "Business Operations".into(),
                    subject: "Weekly operations report".into(),
                    body: "The latest sample report is ready for review.".into(),
                    folder: Folder::Inbox,
                    unread: true,
                    delivery: None,
                },
                Message {
                    from: "Network Operations".into(),
                    subject: "Network status update".into(),
                    body: "Sample message: monitored systems are operating normally.".into(),
                    folder: Folder::Inbox,
                    unread: true,
                    delivery: None,
                },
            ],
            selected: None,
            search: String::new(),
            draft: None,
            locked: false,
            dark: true,
            status: "Offline demo. No real account connected.".into(),
        }
    }
}
impl Hermes {
    fn navigate(&mut self, folder: Folder) {
        self.folder = folder;
        self.selected = None;
        self.search.clear();
    }
    fn move_selected(&mut self, folder: Folder) {
        if let Some(i) = self.selected.take() {
            if self.messages[i].delivery.is_none() {
                self.messages[i].folder = folder;
            }
        }
    }
    fn save_draft(&mut self, folder: Folder) {
        if let Some(d) = self.draft.take() {
            self.messages.push(Message {
                from: d.to,
                subject: d.subject,
                body: d.body,
                folder,
                unread: false,
                delivery: (folder == Folder::Outbox).then_some(DeliveryState::Queued),
            });
            self.navigate(folder);
            self.status = "Stored in demo memory only; not sent or persisted.".into();
        }
    }
}
impl eframe::App for Hermes {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.set_visuals(if self.dark { egui::Visuals::dark() } else { egui::Visuals::light() });
        egui::TopBottomPanel::top("brand").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.heading(egui::RichText::new("HERMES  /  EXPRESS MAIL").strong());
                if ui.button(if self.dark { "Light theme" } else { "Dark theme" }).clicked() {
                    self.dark = !self.dark;
                }
                if !self.locked && ui.button("Demo lock").clicked() {
                    self.locked = true;
                }
            });
            ui.label("Security Is Mandatory. Speed, Always.");
            ui.colored_label(egui::Color32::from_rgb(220, 150, 60), "SIMULATION ONLY — no MFA, encryption or network connection");
        });
        if self.locked {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(70.0);
                    ui.heading("Demo mailbox locked");
                    ui.label("This is a visual lock, not an authentication boundary.");
                    if ui.button("Simulate unlock").clicked() { self.locked = false; }
                });
            });
            return;
        }
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.label(&self.status);
        });
        egui::SidePanel::left("folders").resizable(true).default_width(155.0).show(ctx, |ui| {
            if ui.button("New message").clicked() && self.draft.is_none() {
                self.draft = Some(Draft::default());
            }
            ui.separator();
            for folder in [Folder::Inbox, Folder::Sent, Folder::Drafts, Folder::Outbox, Folder::Archive, Folder::Trash, Folder::Security] {
                let count = self.messages.iter().filter(|m| m.folder == folder && m.unread).count();
                let label = if count > 0 { format!("{} ({count})", folder.label()) } else { folder.label().to_owned() };
                if ui.selectable_label(self.folder == folder, label).clicked() { self.navigate(folder); }
            }
            ui.separator();
            ui.label("Account: Sample mailbox");
        });
        egui::CentralPanel::default().show(ctx, |ui| {
            if self.folder == Folder::Security {
                ui.heading("Security center");
                ui.label("Provider MFA: not connected");
                ui.label("TLS transport: not connected");
                ui.label("Encrypted storage: not implemented");
                ui.label("Secure token storage: not implemented");
                ui.label("Local authentication: simulated only");
                ui.label("Legacy mail protocol clients: not implemented");
                ui.label("Remote lock: not implemented");
                return;
            }
            ui.heading(self.folder.label());
            ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Search sender, subject or body"));
            let q = self.search.to_lowercase();
            egui::ScrollArea::vertical().id_salt("mail-list").max_height(220.0).show(ui, |ui| {
                for (i, msg) in self.messages.iter_mut().enumerate() {
                    if msg.folder != self.folder || !format!("{} {} {}", msg.from, msg.subject, msg.body).to_lowercase().contains(&q) { continue; }
                    let label = format!("{}{} — {}{}", if msg.unread { "• " } else { "" }, msg.from, msg.subject,
                        msg.delivery.map(|s| format!(" [{s:?}]")).unwrap_or_default());
                    if ui.selectable_label(self.selected == Some(i), label).clicked() {
                        self.selected = Some(i);
                        msg.unread = false;
                    }
                }
            });
            ui.separator();
            if let Some(i) = self.selected {
                let msg = &self.messages[i];
                ui.heading(&msg.subject);
                ui.label(&msg.from);
                egui::ScrollArea::vertical().id_salt("reader").max_height(240.0).show(ui, |ui| { ui.label(&msg.body); });
                if msg.delivery.is_some() {
                    ui.label("Demo queue only. No network submission or retry.");
                } else {
                    let reply = ui.button("Reply").clicked();
                    let archive = ui.button("Archive").clicked();
                    let trash = ui.button("Move to trash").clicked();
                    if reply && self.draft.is_none() {
                        self.draft = Some(Draft { to: msg.from.clone(), subject: format!("Re: {}", msg.subject), body: String::new() });
                    }
                    if archive { self.move_selected(Folder::Archive); }
                    if trash { self.move_selected(Folder::Trash); }
                }
            } else {
                ui.label("Select a message to read.");
            }
        });
        if let Some(draft) = &mut self.draft {
            let mut action = None;
            egui::Window::new("Compose message").default_width(480.0).show(ctx, |ui| {
                ui.label("To");
                ui.text_edit_singleline(&mut draft.to);
                ui.label("Subject");
                ui.text_edit_singleline(&mut draft.subject);
                ui.label("Message");
                ui.add(egui::TextEdit::multiline(&mut draft.body).desired_rows(10));
                ui.label("Sample data only. Drafts and queued messages are lost on exit.");
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Save demo draft").clicked() { action = Some(Folder::Drafts); }
                    let valid = !draft.to.trim().is_empty() && draft.to.contains('@');
                    if ui.add_enabled(valid, egui::Button::new("Queue demo message")).clicked() { action = Some(Folder::Outbox); }
                });
            });
            if let Some(folder) = action { self.save_draft(folder); }
        }
    }
}
fn main() -> eframe::Result {
    eframe::run_native(
        "Hermes Express Mail — Demo",
        eframe::NativeOptions::default(),
        Box::new(|_| Ok(Box::new(Hermes::default()))),
    )
}
