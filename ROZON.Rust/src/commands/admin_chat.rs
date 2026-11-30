pub const NAME: &str = "admin_chat";

pub fn name() -> &'static str {
    NAME
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    SetupTicket,
    Printer,
    CallGuard,
    DismissGuard,
}

pub fn parse_action(value: &str) -> Option<Action> {
    match value {
        "setup_tiket" => Some(Action::SetupTicket),
        "printer" => Some(Action::Printer),
        "panggil_satpam" => Some(Action::CallGuard),
        "usir_satpam" => Some(Action::DismissGuard),
        _ => None,
    }
}

pub fn format_printer_text(text: &str) -> Result<String, &'static str> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        Err("❌ Teks printer tidak boleh kosong. Isi opsi teks_printer-nya ya!")
    } else {
        Ok(format!("```ansi\n\u{001b}[1;33m{trimmed}\u{001b}[0m\n```"))
    }
}

pub const TICKET_PANEL_TITLE: &str = "📞 Pusat Bantuan";
pub const TICKET_PANEL_DESC: &str =
    "Butuh bantuan admin? Klik tombol di bawah ini untuk membuat tiket privat.";
pub const TICKET_PANEL_COLOR: u32 = 0x57F287;
pub const TICKET_BUTTON_ID: &str = "tiket_bantuan";
pub const TICKET_BUTTON_LABEL: &str = "Buat Tiket Bantuan";
pub const CLOSE_TICKET_BUTTON_ID: &str = "tutup_tiket";
pub const CLOSE_TICKET_BUTTON_LABEL: &str = "Tutup Tiket";

pub const GUARD_NOT_IN_VC: &str = "❌ Kamu harus masuk ke Voice Channel terlebih dahulu.";
pub const GUARD_ALREADY_HERE: &str = "🛡️ Aku sudah di sini menjaga channel ini.";
pub const GUARD_DISMISSED: &str = "👋 Bot Anti-Spam pamit! Sampai jumpa lagi.";
pub const GUARD_NOT_ACTIVE: &str = "🤔 Aku sedang tidak berada di Voice Channel mana pun.";
