const ROLE_TINGKATAN_IDS: &[&str] = &[
    "", 
    "", 
    "", 
    "", 
    "", 
    "", 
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
    "",
];

const KARMA_ROLE_IDS: &[&str] = &[
    "", 
    "", 
    "", 
    "", 
    "", 
];

const CRIMINAL_ROLE_ID: &str = ""; 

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
            guild_id: "",
            channel_chat_lobby: "",
            channel_log_admin: "",
            channel_pengumuman: "",
            channel_admin: "",
            channel_chat_diskusi: "",
            admin_role_id: "", 
            magang_role_id: "", 
            stage_show_role_id: "", 
            member_role_id: "", 
            bot_member_role_id: "", 
            criminal_role_id: CRIMINAL_ROLE_ID,
            logo_file_name: "",
            command_ping: "",
            command_login: "",
            command_rules: "",
            role_tingkatan_ids: ROLE_TINGKATAN_IDS,
            kata_sapaan: KATA_SAPAAN,
            kata_pamit: KATA_PAMIT,
            kata_buruk: KATA_BURUK,
            karma_role_ids: KARMA_ROLE_IDS,
        }
    }
}
