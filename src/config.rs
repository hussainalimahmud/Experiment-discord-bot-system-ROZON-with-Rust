const ROLE_TINGKATAN_IDS: &[&str] = &[
    "ROLE_ADMIN_ID",     // Admin
    "ROLE_MODERATOR_ID", // Moderator
    "ROLE_HELPER_ID",    // Helper
    "ROLE_LEGEND_ID",    // Legend (730 hari)
    "ROLE_VETERAN_ID",   // Veteran (365 hari)
    "ROLE_SENIOR_ID",    // Senior (90 hari)
];

const KATA_SAPAAN: &[&str] = &[
    "hello", 
    "halo", 
    "hi", 
    "hey", 
    "hallo", 
    "hai"
];

const KATA_PAMIT: &[&str] = &[
    "dadah",
    "bye",
    "off dlu",
    "off dulu",
    "off dulu ya",
    "off dulu lah",
    "sampai jumpa",
    "sampai nanti",
    "udahan dulu",
    "udahan dulu ya",
    "dada",
    "dadah",
];

const KATA_BURUK: &[&str] = &[
    "contohkatakasar1",
    "contohkatakasar2",
];

const KARMA_ROLE_IDS: &[&str] = &[
    "ROLE_KARMA_SANGAT_BAIK_ID", // >= 100 poin
    "ROLE_KARMA_BAIK_ID",        // >= 30 poin
    "ROLE_KARMA_NETRAL_ID",      // >= 0 poin
    "ROLE_KARMA_TIDAK_BAIK_ID",  // >= -50 poin
    "ROLE_KARMA_JAHAT_ID",       // < -50 poin
];

const CRIMINAL_ROLE_ID: &str = "ROLE_KRIMINAL_ID";

#[derive(Debug, Clone, Copy)]
pub struct Config {
    pub bot_name: &'static str,
    pub database_path: &'static str,
    pub guild_id: &'static str,
    pub channel_chat_lobby: &'static str,
    pub channel_log_admin: &'static str,
    pub channel_pengumuman: &'static str,
    pub channel_admin: &'static str,
    pub channel_chat_diskusi: &'static str,
    pub admin_role_id: &'static str,
    pub magang_role_id: &'static str,
    pub stage_show_role_id: &'static str,
    pub member_role_id: &'static str,
    pub bot_member_role_id: &'static str,
    pub criminal_role_id: &'static str,
    pub logo_file_name: &'static str,
    pub command_ping: &'static str,
    pub command_login: &'static str,
    pub command_rules: &'static str,
    pub role_tingkatan_ids: &'static [&'static str],
    pub kata_sapaan: &'static [&'static str],
    pub kata_pamit: &'static [&'static str],
    pub kata_buruk: &'static [&'static str],
    pub karma_role_ids: &'static [&'static str],
}

impl Config {
    pub fn new() -> Self {
        Self {
            bot_name: "ROZOM",
            database_path: "database.db",
            guild_id: "GUILD_ID_DISINI",
            channel_chat_lobby: "CHANNEL_LOBBY_ID",
            channel_log_admin: "CHANNEL_LOG_ADMIN_ID",
            channel_pengumuman: "CHANNEL_PENGUMUMAN_ID",
            channel_admin: "CHANNEL_ADMIN_ID",
            channel_chat_diskusi: "CHANNEL_DISKUSI_ID",
            admin_role_id: "ROLE_ADMIN_BESAR_ID",
            magang_role_id: "ROLE_AKSES_BOT_ID",
            stage_show_role_id: "ROLE_AKSES_STAGE_ID",
            member_role_id: "ROLE_MEMBER_ID",
            bot_member_role_id: "ROLE_BOT_MEMBER_ID",
            criminal_role_id: CRIMINAL_ROLE_ID,
            logo_file_name: "logo.jpeg",
            command_ping: "!uhuy",
            command_login: "!login",
            command_rules: "g!aturan",
            role_tingkatan_ids: ROLE_TINGKATAN_IDS,
            kata_sapaan: KATA_SAPAAN,
            kata_pamit: KATA_PAMIT,
            kata_buruk: KATA_BURUK,
            karma_role_ids: KARMA_ROLE_IDS,
        }
    }
}
