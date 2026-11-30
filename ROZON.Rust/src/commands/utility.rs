pub const INFO_BOT: &str = "info_bot";
pub const HAPUS_CHANNEL: &str = "hapus_channel";
pub const BERSIHKAN: &str = "bersihkan";

pub const CHANNEL_OPTION_NAMES: &[&str] = &[
    "channel_1",
    "channel_2",
    "channel_3",
    "channel_4",
    "channel_5",
    "channel_6",
    "channel_7",
    "channel_8",
    "channel_9",
    "channel_10",
];

pub fn is_known(name: &str) -> bool {
    matches!(name, INFO_BOT | HAPUS_CHANNEL | BERSIHKAN)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CleanMode {
    Newest,
    Oldest,
}

pub fn parse_clean_mode(value: &str) -> Option<CleanMode> {
    match value {
        "terbaru" => Some(CleanMode::Newest),
        "terlama" => Some(CleanMode::Oldest),
        _ => None,
    }
}

pub fn validate_clean_amount(amount: i64) -> Result<u64, &'static str> {
    if amount < 1 || amount > 100 {
        Err("❌ Jumlahnya harus antara 1 sampai 100 pesan aja Chuy!")
    } else {
        Ok(amount as u64)
    }
}

pub fn clean_success_message(count: usize, mode: &str) -> String {
    format!(
        "🧹 Cihuy! Berhasil menyapu bersih **{count}** pesan ({mode}) dari channel ini!"
    )
}

pub fn delete_channel_notice(channel_id: &str) -> String {
    format!("🚨 Channel <#{channel_id}> akan dihapus dalam 3 detik... Bye bye!")
}

pub struct InfoBotField {
    pub name: &'static str,
    pub value: &'static str,
    pub inline: bool,
}

pub struct InfoBotData {
    pub title: &'static str,
    pub url: &'static str,
    pub description: &'static str,
    pub color: u32,
    pub footer_text: &'static str,
    pub fields: &'static [InfoBotField],
}

pub const INFO_BOT_FIELDS: &[InfoBotField] = &[
    InfoBotField {
        name: "Fitur",
        value: "Gunakan `/` untuk menggunakan beberapa fitur yang ada.",
        inline: false,
    },
    InfoBotField {
        name: "💬 Perintah Member",
        value: "- `/poin` : Cek poin & lihat peringkat member\n- `/info_bot` : Info lengkap panduan & fitur bot\n- `/pengingat` : Lihat jadwal atau deadline tugas (Privat)\n- `/undian` : Acak urutan peserta undian",
        inline: false,
    },
    InfoBotField {
        name: "👑 Admin Magang",
        value: "- Semua perintah member di atas\n- `/admin_chat` : Setup tiket, printer, & **Panggil/Usir Satpam Anti-Spam**\n- `/pengingat` : Tambah, Hapus, dan nampilin jadwal secara publik\n- `/bersihkan` : Sapu jagat hapus chat massal\n- `/penjara` : Penjarakan member, bebaskan, & cek tahanan",
        inline: false,
    },
    InfoBotField {
        name: "🏆 Admin Besar Only",
        value: "- Semua perintah di atas\n- `/admin_poin` : Kasih atau kurangi poin member (Akses Penuh)\n- `/akses_bot` : Kasih hak admin magang ke member lain\n- `/admin_role` : Kasih atau cabut role manual dari member\n- `/hapus_channel` : Hapus channel mana pun yang kamu mau",
        inline: false,
    },
    InfoBotField {
        name: "Feedback",
        value: "Jika kamu memiliki feedback atau saran, silakan kirimkan melalui tiket bantuan.",
        inline: false,
    },
];

pub const INFO_BOT_DATA: InfoBotData = InfoBotData {
    title: "(BOT ADMIN) ROZON",
    url: "https://chat.whatsapp.com/BNgNMOYgE2gJSpWV8C4fqv",
    description: "Saya bot yang diutus untuk sedikit mengelola server ini",
    color: 0x992D22,
    footer_text: "Have a Good Day, Sleeping Well!",
    fields: INFO_BOT_FIELDS,
};
