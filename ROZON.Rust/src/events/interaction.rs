#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandKind {
    InfoBot,
    Poin,
    AdminPoin,
    AdminRole,
    AksesBot,
    HapusChannel,
    Bersihkan,
    AdminChat,
    Pengingat,
    Undian,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComponentKind {
    CreateTicket,
    CloseTicket,
    Unknown,
}

pub fn command_kind(name: &str) -> CommandKind {
    match name {
        "info_bot" => CommandKind::InfoBot,
        "poin" => CommandKind::Poin,
        "admin_poin" => CommandKind::AdminPoin,
        "admin_role" => CommandKind::AdminRole,
        "akses_bot" => CommandKind::AksesBot,
        "hapus_channel" => CommandKind::HapusChannel,
        "bersihkan" => CommandKind::Bersihkan,
        "admin_chat" => CommandKind::AdminChat,
        "pengingat" => CommandKind::Pengingat,
        "undian" => CommandKind::Undian,
        _ => CommandKind::Unknown,
    }
}

pub fn component_kind(custom_id: &str) -> ComponentKind {
    match custom_id {
        "tiket_bantuan" => ComponentKind::CreateTicket,
        "tutup_tiket" => ComponentKind::CloseTicket,
        _ => ComponentKind::Unknown,
    }
}
