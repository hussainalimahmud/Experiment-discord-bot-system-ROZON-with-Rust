use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serenity::all::*;
use serenity::async_trait;
use serenity::client::RawEventHandler;
use songbird::SerenityInit;

use crate::commands::admin_chat::{self, Action as AdminChatAction};
use crate::commands::admin_poin::{self, Action as AdminPoinAction};
use crate::commands::admin_role::{self, Action as AdminRoleAction};
use crate::commands::akses_bot::{self, Action as AksesBotAction};
use crate::commands::penjara::{self, Action as PenjaraAction};
use crate::commands::poin::{self, Action as PoinAction};
use crate::commands::undian;
use crate::commands::utility;
use crate::config::Config;
use crate::database::Database;
use crate::events::member;
use crate::events::message;
use crate::events::voice::VoiceHandler;
use crate::models::reminder::Reminder;
use crate::repositories::prisoner_repository::PrisonerRepository;
use crate::repositories::reminder_repository::ReminderRepository;
use crate::services::point_service::PointService;
use crate::services::reminder_service::{ReminderScheduler, ReminderService};
use crate::services::role_service::RoleService;
use crate::services::anti_spam_service::{ChatAntiSpamService, ChatSpamDecision};
use crate::services::text_filter_service::TextFilterService;
use crate::services::ticket_service::{TicketService, TICKET_CLEANUP_INTERVAL, TICKET_INACTIVITY_TIMEOUT};

pub struct Bot {
    config: Arc<Config>,
    database: Arc<Database>,
}

impl Bot {
    pub fn new(config: Config, database: Database) -> Self {
        Self {
            config: Arc::new(config),
            database: Arc::new(database),
        }
    }

    pub async fn start(&self, token: &str) -> serenity::Result<()> {
        let intents = GatewayIntents::GUILDS
            | GatewayIntents::GUILD_MESSAGES
            | GatewayIntents::GUILD_MEMBERS
            | GatewayIntents::GUILD_VOICE_STATES
            | GatewayIntents::MESSAGE_CONTENT;

        let handler = RozomHandler {
            config: Arc::clone(&self.config),
            database: Arc::clone(&self.database),
            voice_handler: Arc::new(VoiceHandler::new()),
            text_filter: Arc::new(TextFilterService::new(&self.config)),
            ticket_activity: Arc::new(Mutex::new(HashMap::new())),
            ticket_cleanup_started: Arc::new(AtomicBool::new(false)),
            guard_owner: Arc::new(Mutex::new(HashMap::new())),
            guard_empty_since: Arc::new(Mutex::new(HashMap::new())),
            rules_cooldown: Arc::new(Mutex::new(HashMap::new())),
            chat_anti_spam: Arc::new(ChatAntiSpamService::new()),
            chat_penalty_until: Arc::new(Mutex::new(HashMap::new())),
            chat_strikes: Arc::new(Mutex::new(HashMap::new())),
            chat_cleanup_started: Arc::new(AtomicBool::new(false)),
            voice_cleanup_started: Arc::new(AtomicBool::new(false)),
            maintenance_started: Arc::new(AtomicBool::new(false)),
            prison_started: Arc::new(AtomicBool::new(false)),
            pending_channel_deletions: Arc::new(Mutex::new(HashMap::new())),
        };

        let mut client = Client::builder(token, intents)
            .raw_event_handler(handler.clone())
            .register_songbird()
            .event_handler(handler)
            .await?;

        println!(
            "{} sedang menyiapkan sistem dengan database {}",
            self.config.bot_name,
            self.database.path().display()
        );

        client.start().await
    }
}

#[derive(Clone)]
struct RozomHandler {
    config: Arc<Config>,
    database: Arc<Database>,
    voice_handler: Arc<VoiceHandler>,
    text_filter: Arc<TextFilterService>,
    ticket_activity: Arc<Mutex<HashMap<ChannelId, Instant>>>,
    ticket_cleanup_started: Arc<AtomicBool>,
    guard_owner: Arc<Mutex<HashMap<GuildId, GuardOwner>>>,
    guard_empty_since: Arc<Mutex<HashMap<GuildId, Instant>>>,
    rules_cooldown: Arc<Mutex<HashMap<GuildId, Instant>>>,
    chat_anti_spam: Arc<ChatAntiSpamService>,
    chat_penalty_until: Arc<Mutex<HashMap<String, Instant>>>,
    chat_strikes: Arc<Mutex<HashMap<String, (u8, Instant)>>>,
    chat_cleanup_started: Arc<AtomicBool>,
    voice_cleanup_started: Arc<AtomicBool>,
    maintenance_started: Arc<AtomicBool>,
    prison_started: Arc<AtomicBool>,
    pending_channel_deletions: Arc<Mutex<HashMap<String, (UserId, Vec<ChannelId>, Instant)>>>,
}

#[derive(Clone, Copy)]
struct GuardOwner {
    is_admin_besar: bool,
}

#[async_trait]
impl EventHandler for RozomHandler {
    async fn ready(&self, ctx: Context, ready: Ready) {
        println!("{} online sebagai {}", self.config.bot_name, ready.user.name);

        if !self.ticket_cleanup_started.swap(true, Ordering::SeqCst) {
            let http = ctx.http.clone();
            let ticket_activity = Arc::clone(&self.ticket_activity);
            tokio::spawn(async move {
                loop {
                    tokio::time::sleep(TICKET_CLEANUP_INTERVAL).await;
                    let expired_channels = if let Ok(mut activity) = ticket_activity.lock() {
                        let now = Instant::now();
                        let expired = activity
                            .iter()
                            .filter(|(_, last_activity)| {
                                now.duration_since(**last_activity) >= TICKET_INACTIVITY_TIMEOUT
                            })
                            .map(|(channel_id, _)| *channel_id)
                            .collect::<Vec<_>>();
                        for channel_id in &expired {
                            activity.remove(channel_id);
                        }
                        expired
                    } else {
                        Vec::new()
                    };

                    for channel_id in expired_channels {
                        let _ = channel_id.delete(&http).await;
                    }
                }
            });
        }

        if !self.chat_cleanup_started.swap(true, Ordering::SeqCst) {
            let chat_anti_spam = Arc::clone(&self.chat_anti_spam);
            let chat_penalty_until = Arc::clone(&self.chat_penalty_until);
            let chat_strikes = Arc::clone(&self.chat_strikes);
            let rules_cooldown = Arc::clone(&self.rules_cooldown);
            tokio::spawn(async move {
                loop {
                    tokio::time::sleep(Duration::from_secs(30)).await;
                    let now = Instant::now();
                    chat_anti_spam.clean(now);
                    if let Ok(mut penalties) = chat_penalty_until.lock() {
                        penalties.retain(|_, until| now < *until);
                    }
                    if let Ok(mut strikes) = chat_strikes.lock() {
                        strikes.retain(|_, (_, reset_at)| now < *reset_at);
                    }
                    if let Ok(mut cooldowns) = rules_cooldown.lock() {
                        cooldowns.retain(|_, last_sent| now.duration_since(*last_sent) < Duration::from_secs(60));
                    }
                }
            });
        }

        if !self.voice_cleanup_started.swap(true, Ordering::SeqCst) {
            let guard_owner = Arc::clone(&self.guard_owner);
            let guard_empty_since = Arc::clone(&self.guard_empty_since);
            let voice_handler = Arc::clone(&self.voice_handler);
            let voice_ctx = ctx.clone();
            tokio::spawn(async move {
                loop {
                    tokio::time::sleep(Duration::from_secs(30)).await;
                    let manager = match songbird::get(&voice_ctx).await {
                        Some(manager) => manager,
                        None => continue,
                    };
                    voice_handler.clean_soundboard_tracker(Instant::now());
                    let guild_ids = if let Ok(owners) = guard_owner.lock() {
                        owners.keys().copied().collect::<Vec<_>>()
                    } else {
                        Vec::new()
                    };

                    for guild_id in guild_ids {
                        let channel_id = match manager.get(guild_id) {
                            Some(call) => call.lock().await.current_channel(),
                            None => None,
                        };
                        let channel_id = match channel_id {
                            Some(channel_id) => channel_id,
                            None => continue,
                        };

                        let has_human = voice_ctx
                            .cache
                            .guild(guild_id)
                            .map(|guild| {
                                guild.voice_states.values().any(|state| {
                                    state.channel_id == Some(serenity::all::ChannelId::new(channel_id.0.get()))
                                        && state.user_id != voice_ctx.cache.current_user().id
                                })
                            })
                            .unwrap_or(false);

                        if has_human {
                            if let Ok(mut empty_since) = guard_empty_since.lock() {
                                empty_since.remove(&guild_id);
                            }
                            continue;
                        }

                        let should_leave = if let Ok(mut empty_since) = guard_empty_since.lock() {
                            let started = empty_since.entry(guild_id).or_insert_with(Instant::now);
                            VoiceHandler::should_auto_disconnect(Some(*started), Instant::now())
                        } else {
                            false
                        };

                        if should_leave {
                            let _ = manager.remove(guild_id).await;
                            if let Ok(mut owners) = guard_owner.lock() {
                                owners.remove(&guild_id);
                            }
                            if let Ok(mut empty_since) = guard_empty_since.lock() {
                                empty_since.remove(&guild_id);
                            }
                        }
                    }
                }
            });
        }

        if !self.maintenance_started.swap(true, Ordering::SeqCst) {
            let handler = self.clone();
            let maintenance_ctx = ctx.clone();
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_secs(10)).await;
                handler.run_maintenance(&maintenance_ctx).await;
                loop {
                    tokio::time::sleep(Duration::from_secs(86400)).await;
                    handler.run_maintenance(&maintenance_ctx).await;
                }
            });
        }

        if !self.prison_started.swap(true, Ordering::SeqCst) {
            let http = ctx.http.clone();
            let database = Arc::clone(&self.database);
            let prison_guild_id = match self.config.guild_id.parse::<u64>() {
                Ok(id) => GuildId::new(id),
                Err(_) => GuildId::new(0),
            };
            tokio::spawn(async move {
                loop {
                    tokio::time::sleep(Duration::from_secs(60)).await;
                    if prison_guild_id.get() == 0 {
                        continue;
                    }
                    let now = match std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
                        Ok(d) => d.as_secs() as i64,
                        Err(_) => continue,
                    };
                    let repo = PrisonerRepository::new(&database);
                    if let Ok(due_prisoners) = repo.list_due(now) {
                        for prisoner in due_prisoners {
                            let user_id = match prisoner.user_id.parse::<u64>() {
                                Ok(id) => UserId::new(id),
                                Err(_) => {
                                    let _ = repo.delete(&prisoner.user_id);
                                    continue;
                                }
                            };
                            let restored_roles: Vec<RoleId> = prisoner
                                .saved_role_ids()
                                .into_iter()
                                .filter_map(|r| r.parse::<u64>().ok())
                                .map(RoleId::new)
                                .collect();

                            let _ = prison_guild_id
                                .edit_member(&http, user_id, EditMember::new().roles(restored_roles))
                                .await;
                            let _ = repo.delete(&prisoner.user_id);
                            eprintln!("Member {} telah bebas otomatis dari penjara.", prisoner.user_id);
                        }
                    }
                }
            });
        }

        let guild_id = match self.config.guild_id.parse::<u64>() {
            Ok(id) => GuildId::new(id),
            Err(_) => return,
        };

        let mut admin_poin_command = CreateCommand::new("admin_poin")
            .description("Manajemen Poin (Khusus Admin Besar Asli)")
            .default_member_permissions(Permissions::ADMINISTRATOR)
            .add_option(
                CreateCommandOption::new(
                    CommandOptionType::String,
                    "aksi",
                    "Pilih aksi poin",
                )
                .required(true)
                .add_string_choice("Tambah Poin", "beri")
                .add_string_choice("Kurangi Poin", "kurangi"),
            )
            .add_option(
                CreateCommandOption::new(CommandOptionType::User, "member", "Member tujuan")
                    .required(true),
            )
            .add_option(
                CreateCommandOption::new(CommandOptionType::Integer, "jumlah", "Jumlah poin")
                    .required(true),
            );

        for (index, option_name) in admin_poin::MEMBER_OPTION_NAMES.iter().enumerate().skip(1) {
            admin_poin_command = admin_poin_command.add_option(
                CreateCommandOption::new(
                    CommandOptionType::User,
                    *option_name,
                    format!("Member tujuan ke-{} (Opsional)", index + 1),
                )
                .required(false),
            );
        }

        let mut admin_role_command = CreateCommand::new("admin_role")
            .description("Manajemen Role Member (Khusus Admin Besar Asli)")
            .default_member_permissions(Permissions::ADMINISTRATOR)
            .add_option(
                CreateCommandOption::new(CommandOptionType::String, "aksi", "Pilih aksi role")
                    .required(true)
                    .add_string_choice("Berikan Role", "tambah")
                    .add_string_choice("Cabut Role", "cabut")
                    .add_string_choice("Lihat Role Member", "lihat"),
            )
            .add_option(
                CreateCommandOption::new(CommandOptionType::User, "member", "Member tujuan")
                    .required(true),
            );

        for (index, option_name) in admin_role::MEMBER_OPTION_NAMES.iter().enumerate().skip(1) {
            admin_role_command = admin_role_command.add_option(
                CreateCommandOption::new(
                    CommandOptionType::User,
                    *option_name,
                    format!("Member tujuan ke-{} (Opsional)", index + 1),
                )
                .required(false),
            );
        }

        admin_role_command = admin_role_command.add_option(
            CreateCommandOption::new(
                CommandOptionType::Role,
                "role_1",
                "Role yang dikelola (Opsional untuk aksi Lihat)",
            )
            .required(false),
        );

        for (index, option_name) in admin_role::ROLE_OPTION_NAMES.iter().enumerate().skip(1) {
            admin_role_command = admin_role_command.add_option(
                CreateCommandOption::new(
                    CommandOptionType::Role,
                    *option_name,
                    format!("Role ke-{} (Opsional)", index + 1),
                )
                .required(false),
            );
        }

        let mut akses_bot_command = CreateCommand::new("akses_bot")
            .description("Manajemen akses kelola bot ke admin magang (Khusus Admin Besar Asli)")
            .default_member_permissions(Permissions::ADMINISTRATOR)
            .add_option(
                CreateCommandOption::new(CommandOptionType::String, "aksi", "Pilih aksi akses")
                    .required(true)
                    .add_string_choice("Berikan Akses Bot", "beri")
                    .add_string_choice("Cabut Akses Bot", "cabut")
                    .add_string_choice("Lihat Daftar Admin Magang", "list"),
            )
            .add_option(
                CreateCommandOption::new(
                    CommandOptionType::User,
                        "member_1",
                    "Member tujuan (Kosongkan jika memilih aksi List)",
                )
                .required(false),
            );

        for (index, option_name) in akses_bot::MEMBER_OPTION_NAMES.iter().enumerate().skip(1) {
            akses_bot_command = akses_bot_command.add_option(
                CreateCommandOption::new(
                    CommandOptionType::User,
                    *option_name,
                    format!("Member tujuan ke-{} (Opsional)", index + 1),
                )
                .required(false),
            );
        }

        let mut hapus_channel_command = CreateCommand::new("hapus_channel")
            .description("Hapus sampai 10 channel (Khusus Admin Besar)")
            .default_member_permissions(Permissions::ADMINISTRATOR)
            .add_option(
                CreateCommandOption::new(
                    CommandOptionType::Channel,
                    "channel_1",
                    "Channel pertama yang mau dihapus",
                )
                .required(false),
            );
        for (index, option_name) in utility::CHANNEL_OPTION_NAMES.iter().enumerate().skip(1) {
            hapus_channel_command = hapus_channel_command.add_option(
                CreateCommandOption::new(
                    CommandOptionType::Channel,
                    *option_name,
                    format!("Channel ke-{} (Opsional)", index + 1),
                )
                .required(false),
            );
        }

        let mut penjara_command = CreateCommand::new("penjara")
            .description("Sistem Penjara & Pembebasan Member (Akses Admin & Magang)")
            .default_member_permissions(Permissions::ADMINISTRATOR)
            .add_option(
                CreateCommandOption::new(
                    CommandOptionType::String,
                    "aksi",
                    "Pilih aksi penjara",
                )
                .required(true)
                .add_string_choice("Penjarakan Member", "penjara")
                .add_string_choice("Bebaskan Member", "bebaskan")
                .add_string_choice("Lihat Daftar Tahanan", "daftar"),
            )
            .add_option(
                CreateCommandOption::new(
                    CommandOptionType::String,
                    "durasi",
                    "Durasi hukuman (contoh: 1hari, 2jam, 30menit, atau infinite) - Khusus Aksi Penjara",
                )
                .required(false),
            )
            .add_option(
                CreateCommandOption::new(
                    CommandOptionType::User,
                    "member_1",
                    "Member tujuan ke-1 (Opsional)",
                )
                .required(false),
            );

        for (index, option_name) in penjara::MEMBER_OPTION_NAMES.iter().enumerate().skip(1) {
            penjara_command = penjara_command.add_option(
                CreateCommandOption::new(
                    CommandOptionType::User,
                    *option_name,
                    format!("Member tujuan ke-{} (Opsional)", index + 1),
                )
                .required(false),
            );
        }

        let commands = vec![
            CreateCommand::new("info_bot")
                .description("Lihat informasi, panduan, dan daftar fitur bot ROZON")
                .add_option(
                    CreateCommandOption::new(
                        CommandOptionType::String,
                        "tampilkan",
                        "Pilih tampilan informasi bot",
                    )
                    .required(false)
                    .add_string_choice("Privat (Hanya aku)", "privat")
                    .add_string_choice("Publik (Admin/Magang)", "publik"),
                ),
            CreateCommand::new("poin")
                .description("Cek dan lihat peringkat poin server")
                .add_option(
                    CreateCommandOption::new(
                        CommandOptionType::String,
                        "aksi",
                        "Pilih aksi yang mau dilakukan",
                    )
                    .required(true)
                    .add_string_choice("Cek Poin Pribadi", "cek")
                    .add_string_choice("Lihat Top Poin", "top"),
                )
                .add_option(
                    CreateCommandOption::new(
                        CommandOptionType::String,
                        "tampilkan",
                        "Tampilkan secara Publik atau Pribadi? (Khusus Top Poin)",
                    )
                    .required(false)
                    .add_string_choice("Privat (Hanya aku)", "privat")
                    .add_string_choice("Publik (Semua orang - Khusus Admin)", "publik"),
                ),
            admin_poin_command,
            admin_role_command,
            akses_bot_command,
            hapus_channel_command,
            penjara_command,
            CreateCommand::new("bersihkan")
                .description("Sapu jagat chat di channel ini (Akses Admin & Magang)")
                .add_option(
                    CreateCommandOption::new(
                        CommandOptionType::String,
                        "mode",
                        "Hapus dari yang terbaru atau terlama?",
                    )
                    .required(true)
                    .add_string_choice("Pesan Terlama (Paling atas)", "terlama")
                    .add_string_choice("Pesan Terbaru (Paling bawah)", "terbaru"),
                )
                .add_option(
                    CreateCommandOption::new(
                        CommandOptionType::Integer,
                        "jumlah",
                        "Jumlah chat yang mau dihapus (Maksimal 100)",
                    )
                    .required(true),
                ),
            CreateCommand::new("admin_chat")
                .description("Manajemen Chat & UI (Akses Admin & Magang)")
                .add_option(
                    CreateCommandOption::new(
                        CommandOptionType::String,
                        "aksi",
                        "Pilih menu yang mau dimunculkan",
                    )
                    .required(true)
                    .add_string_choice("Setup Tiket Bantuan", "setup_tiket")
                    .add_string_choice("Kirim Pesan Printer", "printer")
                    .add_string_choice("Panggil Satpam Anti-Spam", "panggil_satpam")
                    .add_string_choice("Usir Satpam Anti-Spam", "usir_satpam"),
                )
                .add_option(
                    CreateCommandOption::new(
                        CommandOptionType::String,
                        "teks_printer",
                        "Teks untuk printer (Opsional, khusus aksi printer)",
                    )
                    .required(false),
                ),
            CreateCommand::new("pengingat")
                .description("Atur tenggat waktu atau jadwal")
                .add_option(
                    CreateCommandOption::new(
                        CommandOptionType::String,
                        "aksi",
                        "Pilih aksi pengingat",
                    )
                    .required(true)
                    .add_string_choice("Buat Pengingat Baru (Khusus Admin)", "tambah")
                    .add_string_choice("Lihat Daftar Pengingat", "list")
                    .add_string_choice("Hapus Pengingat (Khusus Admin)", "hapus"),
                )
                .add_option(
                    CreateCommandOption::new(
                        CommandOptionType::String,
                        "tugas",
                        "Nama tugas/kegiatan (Khusus Tambah)",
                    )
                    .required(false),
                )
                .add_option(
                    CreateCommandOption::new(
                        CommandOptionType::String,
                        "waktu",
                        "Format: DD-MM-YYYY HH:MM (Khusus Tambah)",
                    )
                    .required(false),
                )
                .add_option(
                    CreateCommandOption::new(
                        CommandOptionType::String,
                        "id",
                        "ID Pengingat, pisahkan dengan koma (contoh: 1,2,3,4)",
                    )
                    .required(false),
                )
                .add_option(
                    CreateCommandOption::new(
                        CommandOptionType::String,
                        "tampilkan",
                        "Tampilkan List Publik/Privat? (Khusus List - Publik cuma buat Admin)",
                    )
                    .required(false)
                    .add_string_choice("Privat (Hanya aku)", "privat")
                    .add_string_choice("Publik (Semua orang)", "publik"),
                ),
            CreateCommand::new("undian")
                .description("Sistem undian (Acak urutan langsung)")
                .add_option(
                    CreateCommandOption::new(
                        CommandOptionType::String,
                        "peserta",
                        "Tag semua peserta (contoh: @A @B @C)",
                    )
                    .required(true),
                ),
        ];

        if let Ok(existing_commands) = guild_id.get_commands(&ctx.http).await {
            for existing_command in existing_commands {
                if existing_command.name == "info_bot" {
                    if let Err(error) = guild_id.delete_command(&ctx.http, existing_command.id).await {
                        eprintln!("Gagal menghapus command /info_bot lama: {error}");
                    }
                }
            }
        }

        match guild_id.set_commands(&ctx.http, commands).await {
            Ok(_) => {
                println!("Berhasil mendaftarkan seluruh slash command ke guild!");
                println!("Tekan Ctrl+C untuk menonaktifkan bot.");
            }
            Err(error) => {
                eprintln!("Gagal mendaftarkan slash commands ke guild: {error}");
            }
        }

        let http_clone = ctx.http.clone();
        let db_clone = Arc::clone(&self.database);
        let reminder_config = Arc::clone(&self.config);

        tokio::spawn(async move {
            loop {
                ReminderScheduler::wait_for_next_check().await;

                let now_formatted = match std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
                    Ok(duration) => {
                        let total_secs = duration.as_secs() + (7 * 3600);
                        let days = total_secs / 86400;
                        let day_secs = total_secs % 86400;
                        let hour = day_secs / 3600;
                        let minute = (day_secs % 3600) / 60;

                        let mut y = 1970;
                        let mut d = days;
                        loop {
                            let leap = if (y % 4 == 0 && y % 100 != 0) || (y % 400 == 0) { 1 } else { 0 };
                            let y_days = 365 + leap;
                            if d < y_days {
                                break;
                            }
                            d -= y_days;
                            y += 1;
                        }
                        let leap = if (y % 4 == 0 && y % 100 != 0) || (y % 400 == 0) { 1 } else { 0 };
                        let month_days = [31, 28 + leap, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
                        let mut m = 0;
                        for (idx, &md) in month_days.iter().enumerate() {
                            if d < md {
                                m = idx + 1;
                                break;
                            }
                            d -= md;
                        }
                        let day = d + 1;
                        format!("{day:02}-{m:02}-{y:04} {hour:02}:{minute:02}")
                    }
                    Err(_) => continue,
                };

                let repo = ReminderRepository::new(&db_clone);
                let reminders = match repo.list_due(&now_formatted) {
                    Ok(reminders) => reminders,
                    Err(_) => continue,
                };

                for reminder in reminders {
                    let target_channel = if reminder.is_public {
                        reminder_config.channel_pengumuman
                    } else {
                        reminder_config.channel_log_admin
                    };
                    let Ok(channel_id) = target_channel.parse::<u64>() else {
                        continue;
                    };
                    let channel = ChannelId::new(channel_id);
                    let sent = if reminder.is_public {
                        let message = format!(
                            "📢 **PENGUMUMAN JADWAL!**\n@everyone **{}** (Pembuat: <@{}>)",
                            reminder.task, reminder.user_id
                        );
                        channel.say(&http_clone, message).await.is_ok()
                    } else {
                        let embed = CreateEmbed::new()
                            .title("⏰ Pengingat Privat (Selesai)")
                            .color(0x3498DB)
                            .field("Jadwal:", format!("```\n{}\n```", reminder.task), false)
                            .field("Tanggal:", ReminderService::display_date(&now_formatted), true)
                            .field("Pemilik:", format!("<@{}>", reminder.user_id), true)
                            .footer(CreateEmbedFooter::new("Status: Selesai Tepat Waktu"))
                            .timestamp(Timestamp::now());
                        channel
                            .send_message(&http_clone, CreateMessage::new().embed(embed))
                            .await
                            .is_ok()
                    };

                    if sent {
                        let _ = repo.delete(reminder.id);
                    }
                }
            }
        });

        let promo_http = ctx.http.clone();
        let promo_guild_id = guild_id;
        let promo_config = Arc::clone(&self.config);
        let promo_database = Arc::clone(&self.database);

        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(30)).await;
            loop {
                println!("[Sinkronisasi] Memulai penyesuaian role untuk semua member...");

                let mut members = Vec::new();
                let mut after = None;
                let members_loaded = loop {
                    let page = match promo_guild_id.members(&promo_http, Some(1000), after).await {
                        Ok(page) => page,
                        Err(error) => {
                            eprintln!("[Sinkronisasi] Gagal membaca daftar member: {error}");
                            break false;
                        }
                    };
                    let page_len = page.len();
                    after = page.last().map(|member| member.user.id);
                    members.extend(page);
                    if page_len < 1000 {
                        break true;
                    }
                };

                if members_loaded {
                    let karma_role_ids: Vec<RoleId> = promo_config.karma_role_ids.iter()
                        .filter_map(|s| s.parse().ok())
                        .map(RoleId::new)
                        .collect();

                    let mut user_points: std::collections::HashMap<String, i64> = {
                        let point_service = PointService::new(&promo_database);
                        match point_service.get_all_users() {
                            Ok(users) => users.into_iter().map(|u| (u.user_id, u.points)).collect(),
                            Err(error) => {
                                eprintln!("[Sinkronisasi] Gagal membaca data poin: {error}");
                                std::collections::HashMap::new()
                            }
                        }
                    };

                    let leg_id = RoleId::new(promo_config.role_tingkatan_ids.get(3).and_then(|s| s.parse().ok()).unwrap_or(0));
                    let vet_id = RoleId::new(promo_config.role_tingkatan_ids.get(4).and_then(|s| s.parse().ok()).unwrap_or(0));
                    let sen_id = RoleId::new(promo_config.role_tingkatan_ids.get(5).and_then(|s| s.parse().ok()).unwrap_or(0));
                    let staff_ids: Vec<RoleId> = promo_config.role_tingkatan_ids.iter().take(3).filter_map(|s| s.parse().ok()).map(RoleId::new).collect();
                    let now = Timestamp::now().unix_timestamp();
                    let mut sync_count: u32 = 0;

                    for member in members {
                        if member.user.bot {
                            continue;
                        }

                        let is_staff = member.roles.iter().any(|role| staff_ids.contains(role));
                        let user_id_str = member.user.id.to_string();

                        let points = match user_points.get(&user_id_str) {
                            Some(&p) => p,
                            None => {
                                let point_service = PointService::new(&promo_database);
                                let _ = point_service.ensure_user(&user_id_str);
                                user_points.insert(user_id_str.clone(), 0);
                                0
                            }
                        };

                        let target_idx = RoleService::karma_tier_index(points);
                        if target_idx < karma_role_ids.len() {
                            let target_role = karma_role_ids[target_idx];
                            if !member.roles.contains(&target_role) {
                                for (i, &role_id) in karma_role_ids.iter().enumerate() {
                                    if i != target_idx && member.roles.contains(&role_id) {
                                        let _ = promo_http.remove_member_role(promo_guild_id, member.user.id, role_id, Some("Sinkronisasi karma role")).await;
                                    }
                                }
                                let _ = promo_http.add_member_role(promo_guild_id, member.user.id, target_role, Some("Sinkronisasi karma role")).await;
                                sync_count += 1;
                                tokio::time::sleep(Duration::from_millis(500)).await;
                            }
                        }

                        if is_staff {
                            continue;
                        }

                        let Some(joined_at) = member.joined_at else {
                            continue;
                        };
                        let days_joined = (now - joined_at.unix_timestamp()) / 86400;
                        let target_pangkat = if days_joined >= 730 && leg_id.get() != 0 {
                            Some(leg_id)
                        } else if days_joined >= 365 && vet_id.get() != 0 {
                            Some(vet_id)
                        } else if days_joined >= 90 && sen_id.get() != 0 {
                            Some(sen_id)
                        } else {
                            None
                        };

                        let mut role_changed = false;
                        for &tier_role in &[leg_id, vet_id, sen_id] {
                            if tier_role.get() != 0 && member.roles.contains(&tier_role) && target_pangkat != Some(tier_role) {
                                if let Ok(_) = promo_http.remove_member_role(promo_guild_id, member.user.id, tier_role, Some("Penyesuaian pangkat member")).await {
                                    role_changed = true;
                                }
                            }
                        }

                        if let Some(target) = target_pangkat {
                            if !member.roles.contains(&target) {
                                if let Ok(_) = promo_http.add_member_role(promo_guild_id, member.user.id, target, Some("Penyesuaian pangkat member")).await {
                                    role_changed = true;
                                }
                            }
                        }

                        if role_changed {
                            sync_count += 1;
                            tokio::time::sleep(Duration::from_millis(500)).await;
                        }
                    }

                    println!("[Sinkronisasi] Penyesuaian selesai. {sync_count} role diperbarui.");
                }
                tokio::time::sleep(Duration::from_secs(86400)).await;
            }
        });
    }

    async fn message(&self, ctx: Context, msg: Message) {
        if msg.author.bot || msg.guild_id.is_none() {
            return;
        }

        if let Ok(mut activity) = self.ticket_activity.lock() {
            if activity.contains_key(&msg.channel_id) {
                activity.insert(msg.channel_id, Instant::now());
            }
        }

        let guild_id = msg.guild_id.unwrap();
        let user_id_str = msg.author.id.to_string();

        let spam_key = format!("{}:{}", guild_id.get(), msg.author.id.get());
        let now = Instant::now();
        let penalty_active = if let Ok(mut penalties) = self.chat_penalty_until.lock() {
            if let Some(until) = penalties.get(&spam_key).copied() {
                if now < until {
                    true
                } else {
                    penalties.remove(&spam_key);
                    false
                }
            } else {
                false
            }
        } else {
            false
        };

        if !penalty_active {
            let spam_decision = self.chat_anti_spam.record(&spam_key, &msg.content, now);
            if spam_decision != ChatSpamDecision::Allowed {
                let (timeout_duration, point_penalty, spam_label) = match spam_decision {
                    ChatSpamDecision::Flood => (Duration::from_secs(30), 5, "flood"),
                    ChatSpamDecision::Duplicate => (Duration::from_secs(60), 10, "duplicate"),
                    ChatSpamDecision::Allowed => unreachable!(),
                };

                self.chat_anti_spam.clear(&spam_key);

                let strike = if let Ok(mut strikes) = self.chat_strikes.lock() {
                    let next = strikes
                        .get(&spam_key)
                        .filter(|(_, reset_at)| now < *reset_at)
                        .map(|(count, _)| count.saturating_add(1))
                        .unwrap_or(1);
                    if next >= 2 {
                        strikes.remove(&spam_key);
                    } else {
                        strikes.insert(spam_key.clone(), (next, now + Duration::from_secs(300)));
                    }
                    next
                } else {
                    1
                };

                if strike == 1 {
                    if let Err(error) = msg.delete(&ctx.http).await {
                        eprintln!("Gagal menghapus pesan spam pertama: {error}");
                    }
                    let _ = msg.channel_id.say(
                        &ctx.http,
                        format!("⚠️ <@{}>, terdeteksi spam {spam_label}. Ini peringatan pertama. Jika mengulang dalam 5 menit, kamu akan terkena timeout dan pengurangan poin.", msg.author.id),
                    ).await;
                    return;
                }

                if let Ok(mut penalties) = self.chat_penalty_until.lock() {
                    penalties.insert(spam_key.clone(), now + timeout_duration);
                }

                if let Ok(timestamp) = Timestamp::from_unix_timestamp(
                    Timestamp::now().unix_timestamp() + timeout_duration.as_secs() as i64,
                ) {
                    if let Err(error) = guild_id
                        .edit_member(
                            &ctx.http,
                            msg.author.id,
                            EditMember::new().disable_communication_until_datetime(timestamp),
                        )
                        .await
                    {
                        eprintln!("Gagal memberi timeout anti-spam chat: {error}");
                    }
                }

                if let Err(error) = msg.delete(&ctx.http).await {
                    eprintln!("Gagal menghapus pesan chat yang terdeteksi spam: {error}");
                }

                let point_service = PointService::new(&self.database);
                let point_result = point_service.add_admin_points(&user_id_str, -point_penalty);
                let point_text = match point_result {
                    Ok(points) => {
                        self.sync_karma_role(&ctx, guild_id, msg.author.id, points).await;
                        format!(" Poin dikurangi {point_penalty} (sisa poin: {points}).")
                    }
                    Err(error) => {
                        eprintln!("Gagal mengurangi poin anti-spam chat: {error}");
                        " Poin gagal diperbarui.".to_string()
                    }
                };

                let _ = msg.channel_id.say(
                    &ctx.http,
                    format!(
                        "🚨 <@{}>, jangan spam chat! Deteksi {spam_label}. Kamu terkena Timeout {} detik.{}",
                        msg.author.id,
                        timeout_duration.as_secs(),
                        point_text
                    ),
                ).await;

                send_spam_admin_log(
                    &ctx.http,
                    &self.config,
                    msg.author.id,
                    msg.channel_id,
                    spam_label,
                    timeout_duration.as_secs(),
                    point_penalty,
                ).await;
                return;
            }
        }

        let analysis = message::analyze_message(
            &msg.content,
            &self.text_filter,
            self.config.command_ping,
            self.config.command_login,
            self.config.command_rules,
        );

        let point_service = PointService::new(&self.database);
        if let Ok((old_points, new_points)) = point_service.record_message(&user_id_str, analysis.is_toxic) {
            if analysis.is_toxic {
                let _ = msg.channel_id.say(
                    &ctx.http,
                    format!("⚠️ Waduh <@{}>, bahasanya dijaga ya! Poin dikurangi 1.", msg.author.id),
                ).await;

                send_toxic_admin_log(
                    &ctx.http,
                    &self.config,
                    msg.author.id,
                    msg.channel_id,
                    &msg.content,
                ).await;
            }

            let old_tier = RoleService::karma_tier_index(old_points);
            let new_tier = RoleService::karma_tier_index(new_points);

            if old_tier != new_tier {
                self.sync_karma_role(&ctx, guild_id, msg.author.id, new_points).await;
            }
        }

        if analysis.is_ping {
            let _ = msg.channel_id.say(&ctx.http, "CIIIHUUUYYY!!!").await;
        } else if analysis.is_login {
            let _ = msg.channel_id.say(&ctx.http, "@everyone Sudah Waktunya Log in.").await;
        } else if analysis.is_rules {
            let bypass_cooldown = guild_id
                .member(&ctx.http, msg.author.id)
                .await
                .map(|member| has_admin_access(&member, &self.config))
                .unwrap_or(false);

            let can_send = if bypass_cooldown {
                true
            } else if let Ok(mut cooldowns) = self.rules_cooldown.lock() {
                let now = Instant::now();
                let allowed = cooldowns
                    .get(&guild_id)
                    .map(|last_sent| now.duration_since(*last_sent) >= Duration::from_secs(60))
                    .unwrap_or(true);
                if allowed {
                    cooldowns.insert(guild_id, now);
                }
                allowed
            } else {
                false
            };

            if can_send {
                let embed = get_rules_embed();
                let _ = msg.channel_id.send_message(&ctx.http, CreateMessage::new().embed(embed)).await;
            }
        } else if analysis.is_greeting {
            let display_name = msg.author_nick(&ctx.http).await.unwrap_or_else(|| msg.author.name.clone());
            let _ = msg.channel_id.say(&ctx.http, format!("Halo, Bro {display_name} 😎 !")).await;
        } else if analysis.is_farewell {
            let display_name = msg.author_nick(&ctx.http).await.unwrap_or_else(|| msg.author.name.clone());
            let _ = msg.channel_id.say(&ctx.http, format!("Ogey, {display_name}!, bye👋")).await;
        }
    }

    async fn channel_delete(
        &self,
        _ctx: Context,
        channel: GuildChannel,
        _messages: Option<Vec<Message>>,
    ) {
        if let Ok(mut activity) = self.ticket_activity.lock() {
            activity.remove(&channel.id);
        }
    }

    async fn guild_member_addition(&self, ctx: Context, new_member: Member) {
        if new_member.user.bot {
            return;
        }

        let user_id_str = new_member.user.id.to_string();
        let point_service = PointService::new(&self.database);
        if let Err(error) = point_service.ensure_user(&user_id_str) {
            eprintln!("Gagal mendaftarkan member baru ke database: {error}");
        }

        self.sync_karma_role(&ctx, new_member.guild_id, new_member.user.id, 0).await;

        // Anti-jailbreak: cek apakah user sedang berstatus tahanan di database
        let prisoner_repo = PrisonerRepository::new(&self.database);
        if let Ok(true) = prisoner_repo.exists(&user_id_str) {
            if let Ok(criminal_role_u64) = self.config.criminal_role_id.parse::<u64>() {
                let criminal_role = RoleId::new(criminal_role_u64);
                let _ = new_member
                    .guild_id
                    .edit_member(&ctx.http, new_member.user.id, EditMember::new().roles(vec![criminal_role]))
                    .await;
                eprintln!("Anti-jailbreak: Member {} yang rejoin langsung dipakaikan kembali role kriminal.", user_id_str);
            }
        }

        if let Ok(lobby_id) = self.config.channel_chat_lobby.parse::<u64>() {
            let welcome = member::welcome_message(&user_id_str);
            if let Err(error) = ChannelId::new(lobby_id).say(&ctx.http, welcome).await {
                eprintln!("Gagal mengirim pesan sambutan untuk {}: {error}", new_member.user.name);
            }
        }
    }

    async fn interaction_create(&self, ctx: Context, interaction: Interaction) {
        match interaction {
            Interaction::Command(command) => {
                self.handle_slash_command(&ctx, command).await;
            }
            Interaction::Component(component) => {
                self.handle_button_component(&ctx, component).await;
            }
            Interaction::Modal(modal) => {
                self.handle_modal_interaction(&ctx, modal).await;
            }
            _ => {}
        }
    }
}

#[async_trait]
impl RawEventHandler for RozomHandler {
    async fn raw_event(&self, ctx: Context, event: serenity::model::event::Event) {
        let serenity::model::event::Event::Unknown(event) = event else {
            return;
        };

        if event.kind != "VOICE_CHANNEL_EFFECT_SEND" {
            return;
        }

        let parse_id = |name: &str| {
            event.value.get(name).and_then(|value| {
                value
                    .as_str()
                    .and_then(|id| id.parse::<u64>().ok())
                    .or_else(|| value.as_u64())
            })
        };

        let Some(guild_id) = parse_id("guild_id").map(GuildId::new) else {
            return;
        };
        let Some(channel_id) = parse_id("channel_id").map(ChannelId::new) else {
            return;
        };
        let Some(user_id) = parse_id("user_id").map(UserId::new) else {
            return;
        };

        let guard_active = self
            .guard_owner
            .lock()
            .map(|owners| owners.contains_key(&guild_id))
            .unwrap_or(false);
        if !guard_active {
            return;
        }

        let Some(manager) = songbird::get(&ctx).await else {
            return;
        };
        let Some(call) = manager.get(guild_id) else {
            return;
        };
        let current_channel = call.lock().await.current_channel();
        if current_channel != Some(channel_id.into()) {
            return;
        }

        let decision = self
            .voice_handler
            .record_soundboard(&user_id.to_string(), Instant::now());
        if decision != crate::events::voice::SoundboardDecision::TimeoutAndPenalize {
            return;
        }

        let timeout_until = match Timestamp::from_unix_timestamp(
            Timestamp::now().unix_timestamp()
                + crate::events::voice::TIMEOUT_DURATION.as_secs() as i64,
        ) {
            Ok(timestamp) => timestamp,
            Err(_) => return,
        };
        let _ = guild_id
            .edit_member(
                &ctx.http,
                user_id,
                EditMember::new().disable_communication_until_datetime(timeout_until),
            )
            .await;

        let point_service = PointService::new(&self.database);
        let new_points = point_service
            .penalize_soundboard(&user_id.to_string())
            .ok();
        let point_text = new_points
            .map(|points| format!(" Poin dikurangi 2 (Sisa poin: {points})."))
            .unwrap_or_else(|| " Poin gagal diperbarui.".to_string());
        let _ = channel_id
            .say(
                &ctx.http,
                format!(
                    "🚨 **TETOT!** <@{user_id}> kena tilang Timeout 1 menit karena spam Soundboard!{point_text}"
                ),
            )
            .await;

        let task_handler = self.clone();
        let task_ctx = ctx.clone();
        tokio::spawn(async move {
            if let Some(points) = new_points {
                task_handler
                    .sync_karma_role(&task_ctx, guild_id, user_id, points)
                    .await;
            }

            send_soundboard_admin_log(
                &task_ctx.http,
                &task_handler.config,
                channel_id,
                user_id,
            )
            .await;
            println!("🚨 Soundboard spam terdeteksi dari {user_id} di channel {channel_id}");
        });
    }
}

impl RozomHandler {
    async fn run_maintenance(&self, ctx: &Context) {
        println!("[Maintenance] Memulai pembersihan data sementara otomatis (24 jam)...");

        let now = Instant::now();
        let mut total_cleaned: usize = 0;
        let mut has_error = false;

        let chat_spam_cleaned = self.chat_anti_spam.clean(now);
        total_cleaned += chat_spam_cleaned;

        match self.chat_penalty_until.lock() {
            Ok(mut penalties) => {
                let before = penalties.len();
                penalties.retain(|_, until| now < *until);
                total_cleaned += before.saturating_sub(penalties.len());
            }
            Err(e) => {
                eprintln!("[Maintenance] Gagal membersihkan chat_penalty_until: {e}");
                has_error = true;
            }
        }

        match self.chat_strikes.lock() {
            Ok(mut strikes) => {
                let before = strikes.len();
                strikes.retain(|_, (_, reset_at)| now < *reset_at);
                total_cleaned += before.saturating_sub(strikes.len());
            }
            Err(e) => {
                eprintln!("[Maintenance] Gagal membersihkan chat_strikes: {e}");
                has_error = true;
            }
        }

        let soundboard_cleaned = self.voice_handler.clean_soundboard_tracker(now);
        total_cleaned += soundboard_cleaned;

        match self.rules_cooldown.lock() {
            Ok(mut cooldowns) => {
                let before = cooldowns.len();
                cooldowns.retain(|_, last_sent| now.duration_since(*last_sent) < Duration::from_secs(60));
                total_cleaned += before.saturating_sub(cooldowns.len());
            }
            Err(e) => {
                eprintln!("[Maintenance] Gagal membersihkan rules_cooldown: {e}");
                has_error = true;
            }
        }

        let guard_guilds: Vec<GuildId> = match self.guard_owner.lock() {
            Ok(owners) => owners.keys().copied().collect(),
            Err(e) => {
                eprintln!("[Maintenance] Gagal membaca guard_owner: {e}");
                has_error = true;
                Vec::new()
            }
        };

        let mut inactive_guard_guilds = Vec::new();
        match songbird::get(ctx).await {
            Some(manager) => {
                for guild_id in guard_guilds {
                    let is_active = match manager.get(guild_id) {
                        Some(call) => call.lock().await.current_channel().is_some(),
                        None => false,
                    };
                    if !is_active {
                        inactive_guard_guilds.push(guild_id);
                    }
                }
            }
            None => {
                eprintln!("[Maintenance] Songbird tidak tersedia, melewati pembersihan guard voice.");
                has_error = true;
            }
        }

        if !inactive_guard_guilds.is_empty() {
            match self.guard_owner.lock() {
                Ok(mut owners) => {
                    for guild_id in &inactive_guard_guilds {
                        if owners.remove(guild_id).is_some() {
                            total_cleaned += 1;
                        }
                    }
                }
                Err(e) => {
                    eprintln!("[Maintenance] Gagal membersihkan guard_owner: {e}");
                    has_error = true;
                }
            }
            match self.guard_empty_since.lock() {
                Ok(mut empty_since) => {
                    for guild_id in &inactive_guard_guilds {
                        if empty_since.remove(guild_id).is_some() {
                            total_cleaned += 1;
                        }
                    }
                }
                Err(e) => {
                    eprintln!("[Maintenance] Gagal membersihkan guard_empty_since: {e}");
                    has_error = true;
                }
            }
        }

        let ticket_channels: Vec<ChannelId> = match self.ticket_activity.lock() {
            Ok(activity) => activity.keys().copied().collect(),
            Err(e) => {
                eprintln!("[Maintenance] Gagal membaca ticket_activity: {e}");
                has_error = true;
                Vec::new()
            }
        };

        let mut dead_tickets = Vec::new();
        for ch_id in ticket_channels {
            if let Err(serenity::Error::Http(http_err)) = ch_id.to_channel(&ctx.http).await {
                if http_err.status_code().map(|s| s.as_u16()) == Some(404) {
                    dead_tickets.push(ch_id);
                }
            }
        }

        if !dead_tickets.is_empty() {
            match self.ticket_activity.lock() {
                Ok(mut activity) => {
                    for ch_id in dead_tickets {
                        if activity.remove(&ch_id).is_some() {
                            total_cleaned += 1;
                        }
                    }
                }
                Err(e) => {
                    eprintln!("[Maintenance] Gagal membersihkan ticket_activity: {e}");
                    has_error = true;
                }
            }
        }

        match self.pending_channel_deletions.lock() {
            Ok(mut pending) => {
                let before = pending.len();
                pending.retain(|_, (_, _, created_at)| created_at.elapsed() < Duration::from_secs(300));
                total_cleaned += before.saturating_sub(pending.len());
            }
            Err(e) => {
                eprintln!("[Maintenance] Gagal membersihkan pending_channel_deletions: {e}");
                has_error = true;
            }
        }

        println!("[Maintenance] Pembersihan selesai. Berhasil membersihkan {total_cleaned} data sementara.");
        if has_error {
            eprintln!("[Maintenance] Selesai dengan peringatan pada beberapa tracker.");
        } else {
            println!("[Maintenance] Siklus maintenance selesai, sistem optimal.");
        }
    }

    async fn sync_karma_role(&self, ctx: &Context, guild_id: GuildId, user_id: UserId, points: i64) {
        let karma_role_ids = RoleService::karma_role_ids(&self.config);
        let idx = RoleService::karma_tier_index(points);

        if idx < karma_role_ids.len() {
            if let Ok(target_role_u64) = karma_role_ids[idx].parse::<u64>() {
                    let target_role = RoleId::new(target_role_u64);
                    let member = match guild_id.member(&ctx.http, user_id).await {
                        Ok(member) => member,
                        Err(error) => {
                            eprintln!("Gagal membaca member untuk sinkronisasi role karma: {error}");
                            return;
                        }
                    };

                    if member.roles.contains(&target_role) {
                        return;
                    }

                    for (i, role_id_str) in karma_role_ids.iter().enumerate() {
                        if i != idx {
                            if let Ok(old_id) = role_id_str.parse::<u64>() {
                                let old_role = RoleId::new(old_id);
                                if member.roles.contains(&old_role) {
                                    let _ = ctx.http.remove_member_role(guild_id, user_id, old_role, Some("Karma role update")).await;
                                }
                            }
                        }
                    }

                    let _ = ctx.http.add_member_role(guild_id, user_id, target_role, Some("Karma role update")).await;
                }
            }
        }

    async fn handle_slash_command(&self, ctx: &Context, command: CommandInteraction) {
        let member = match &command.member {
            Some(member) => member,
            None => {
                let _ = command.create_response(&ctx.http, CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new().content("❌ Data member tidak ditemukan.").ephemeral(true)
                )).await;
                return;
            }
        };

        match command.data.name.as_str() {
            "info_bot" => {
                let info = &utility::INFO_BOT_DATA;
                let tampilkan = get_string_option(&command.data.options, "tampilkan").unwrap_or("privat");
                let requested_public = tampilkan == "publik";
                let is_public = requested_public && has_admin_access(member, &self.config);
                let access_notice = if requested_public && !is_public {
                    Some("⚠️ Akses tampilan publik ditolak. Info bot tetap ditampilkan secara privat karena kamu bukan Admin Besar atau Admin Magang.")
                } else {
                    None
                };
                let mut embed = CreateEmbed::new()
                    .title(info.title)
                    .url(info.url)
                    .description(info.description)
                    .color(info.color)
                    .footer(CreateEmbedFooter::new(info.footer_text));

                for field in info.fields {
                    embed = embed.field(field.name, field.value, field.inline);
                }

                if let Some(avatar) = member.user.avatar_url() {
                    embed = embed.author(CreateEmbedAuthor::new(&member.user.name).icon_url(avatar));
                }

                let logo_path = find_logo_path(self.config.logo_file_name);
                let attachment = match logo_path.as_ref() {
                    Some(path) => match CreateAttachment::path(path).await {
                        Ok(attachment) => Some(attachment),
                        Err(error) => {
                            eprintln!("Gagal membaca logo info_bot: {error}");
                            None
                        }
                    },
                    None => None,
                };

                if attachment.is_some() {
                    embed = embed.thumbnail(format!("attachment://{}", self.config.logo_file_name));
                }

                let mut response = CreateInteractionResponseMessage::new().embed(embed);
                if let Some(access_notice) = access_notice {
                    response = response.content(access_notice);
                }
                if let Some(attachment) = attachment {
                    response = response.add_file(attachment);
                }

                if let Err(error) = command
                    .create_response(&ctx.http, CreateInteractionResponse::Message(response.ephemeral(!is_public)))
                    .await
                {
                    eprintln!("Gagal mengirim respons info_bot: {error}");
                } else if is_public && !is_admin_besar(member, &self.config) {
                    log_magang_action(
                        &ctx.http,
                        &self.config,
                        member.user.id,
                        command.channel_id,
                        "/info_bot (tampilkan: publik)",
                    )
                    .await;
                }
            }

            "poin" => {
                let aksi = get_string_option(&command.data.options, "aksi").unwrap_or("cek");
                let tampilkan = get_string_option(&command.data.options, "tampilkan").unwrap_or("privat");
                let point_service = PointService::new(&self.database);

                match poin::parse_action(aksi) {
                    Some(PoinAction::Check) => {
                        let user_id_str = member.user.id.to_string();
                        match point_service.get_user_stats(&user_id_str) {
                            Ok(user) => {
                                let content = format!(
                                    "Wih, kamu sudah chat sebanyak {} kali di server ini dan total poinmu ada {}!",
                                    user.msg_count, user.points
                                );
                                let _ = command.create_response(&ctx.http, CreateInteractionResponse::Message(
                                    CreateInteractionResponseMessage::new().content(content).ephemeral(true)
                                )).await;
                            }
                            Err(_) => {
                                let _ = command.create_response(&ctx.http, CreateInteractionResponse::Message(
                                    CreateInteractionResponseMessage::new().content("❌ Yah, data poinnya gagal dibaca.").ephemeral(true)
                                )).await;
                            }
                        }
                    }
                    Some(PoinAction::Top) => {
                        let requested_public = tampilkan == "publik";
                        let is_public = requested_public && has_admin_access(member, &self.config);
                        let warning = if requested_public && !is_public {
                            Some("❌ *Eits! Cuma Admin yang bisa pamer top poin ke publik. Punya kamu aku bikin privat ya!*\n\n")
                        } else {
                            None
                        };

                        if is_public {
                            let _ = command.defer(&ctx.http).await;
                        } else {
                            let _ = command.defer_ephemeral(&ctx.http).await;
                        }

                        match point_service.get_top_points(50) {
                            Ok(top_users) => {
                                let guild_id = match command.guild_id {
                                    Some(guild_id) => guild_id,
                                    None => {
                                        let _ = command.edit_response(
                                            &ctx.http,
                                            EditInteractionResponse::new().content("❌ Command ini hanya bisa digunakan di server."),
                                        ).await;
                                        return;
                                    }
                                };

                                let bot_member_role = RoleId::new(self.config.bot_member_role_id.parse().unwrap_or(0));
                                let mut embed = CreateEmbed::new()
                                    .title("🏆 Papan Peringkat Poin GaCor")
                                    .color(0xF1C40F);
                                let mut rank = 1;

                                for user in top_users {
                                    if rank > 10 {
                                        break;
                                    }

                                    let user_id = match user.user_id.parse::<u64>() {
                                        Ok(user_id) => UserId::new(user_id),
                                        Err(_) => continue,
                                    };

                                    let target_member = match guild_id.member(&ctx.http, user_id).await {
                                        Ok(target_member) => target_member,
                                        Err(_) => {
                                            embed = embed.field(
                                                format!("Rank {rank}. Mantan Member"),
                                                format!("🪙 Poin: {} | 💬 Chat: {}", user.points, user.msg_count),
                                                false,
                                            );
                                            rank += 1;
                                            continue;
                                        }
                                    };

                                    if target_member.user.bot || target_member.roles.contains(&bot_member_role) {
                                        continue;
                                    }

                                    let display_name = target_member
                                        .nick
                                        .as_deref()
                                        .unwrap_or(&target_member.user.name);
                                    embed = embed.field(
                                        format!("Rank {rank}. {display_name}"),
                                        format!("🪙 Poin: {} | 💬 Chat: {}", user.points, user.msg_count),
                                        false,
                                    );
                                    rank += 1;
                                }

                                if rank == 1 {
                                    let content = format!("{}Belum ada member manusia yang mengumpulkan poin.", warning.unwrap_or(""));
                                    let _ = command.edit_response(
                                        &ctx.http,
                                        EditInteractionResponse::new().content(content),
                                    ).await;
                                    return;
                                }

                                if let Some(warning) = warning {
                                    embed = embed.description(warning);
                                }

                                let _ = command.edit_response(
                                    &ctx.http,
                                    EditInteractionResponse::new().embed(embed),
                                ).await;

                                if is_public && !is_admin_besar(member, &self.config) {
                                    log_magang_action(
                                        &ctx.http,
                                        &self.config,
                                        member.user.id,
                                        command.channel_id,
                                        "/poin top (tampilkan: publik)",
                                    )
                                    .await;
                                }
                            }
                            Err(_) => {
                                let _ = command.edit_response(
                                    &ctx.http,
                                    EditInteractionResponse::new().content("❌ Gagal membaca peringkat poin."),
                                ).await;
                            }
                        }
                    }
                    None => {}
                }
            }

            "admin_poin" => {
                if !has_admin_access(member, &self.config) {
                    let _ = command.create_response(&ctx.http, CreateInteractionResponse::Message(
                        CreateInteractionResponseMessage::new().content("❌ DITOLAK! Kamu tidak memiliki izin.").ephemeral(true)
                    )).await;
                    return;
                }

                let aksi = get_string_option(&command.data.options, "aksi").unwrap_or("beri");
                let jumlah = get_int_option(&command.data.options, "jumlah").unwrap_or(0);
                let target_user_ids: Vec<UserId> = admin_poin::MEMBER_OPTION_NAMES
                    .iter()
                    .filter_map(|name| get_user_id_option(&command.data.options, name))
                    .collect();

                if jumlah == 0 || target_user_ids.is_empty() {
                    let _ = command.create_response(&ctx.http, CreateInteractionResponse::Message(
                        CreateInteractionResponseMessage::new()
                            .content("❌ Pilih minimal satu member dan jumlah poin tidak boleh 0.")
                            .ephemeral(true),
                    )).await;
                    return;
                }

                if let Some(action) = admin_poin::parse_action(aksi) {
                    let _ = command.defer_ephemeral(&ctx.http).await;
                    let point_service = PointService::new(&self.database);
                    let mut success_ids = Vec::new();
                    let mut failed_ids = Vec::new();
                    let mut rejected_bot_ids = Vec::new();

                    for user_id in target_user_ids {
                        if let Some(guild_id) = command.guild_id {
                            if let Ok(target_member) = guild_id.member(&ctx.http, user_id).await {
                                if is_bot_target(&target_member, &self.config) {
                                    rejected_bot_ids.push(user_id);
                                    continue;
                                }
                            }
                        }

                        match admin_poin::apply(&point_service, action, &user_id.to_string(), jumlah) {
                            Ok(new_points) => {
                                if let Some(guild_id) = command.guild_id {
                                    self.sync_karma_role(ctx, guild_id, user_id, new_points).await;
                                }
                                success_ids.push((user_id, new_points));
                            }
                            Err(_) => failed_ids.push(user_id),
                        }
                    }

                    let verb = match action {
                        AdminPoinAction::Give => "menambahkan",
                        AdminPoinAction::Reduce => "mengurangi",
                    };
                    let amount = jumlah.abs();
                    let mut response = String::new();
                    if !success_ids.is_empty() {
                        let targets = success_ids
                            .iter()
                            .map(|(user_id, points)| format!("<@{user_id}> ({points})"))
                            .collect::<Vec<_>>()
                            .join(", ");
                        response.push_str(&format!("✅ Berhasil {verb} {amount} poin ke: {targets}."));
                    }
                    if !failed_ids.is_empty() {
                        let failed_targets = failed_ids
                            .iter()
                            .map(|user_id| format!("<@{user_id}>"))
                            .collect::<Vec<_>>()
                            .join(", ");
                        if !response.is_empty() {
                            response.push('\n');
                        }
                        response.push_str(&format!("❌ Gagal memproses: {failed_targets}."));
                    }
                    if !rejected_bot_ids.is_empty() {
                        let bot_targets = rejected_bot_ids
                            .iter()
                            .map(|user_id| format!("<@{user_id}>"))
                            .collect::<Vec<_>>()
                            .join(", ");
                        if !response.is_empty() {
                            response.push('\n');
                        }
                        response.push_str(&format!("🤖 Ditolak (Target adalah Bot / Bot Member): {bot_targets}."));
                    }

                    let _ = command.edit_response(&ctx.http, EditInteractionResponse::new().content(response)).await;
                }
            }

            "admin_role" => {
                if !is_admin_besar(member, &self.config) {
                    let _ = command.create_response(&ctx.http, CreateInteractionResponse::Message(
                        CreateInteractionResponseMessage::new().content("❌ DITOLAK! Khusus Admin Besar!").ephemeral(true)
                    )).await;
                    return;
                }

                let aksi = get_string_option(&command.data.options, "aksi").unwrap_or("lihat");
                let target_user_ids: Vec<UserId> = admin_role::MEMBER_OPTION_NAMES
                    .iter()
                    .filter_map(|name| get_user_id_option(&command.data.options, name))
                    .collect();
                let role_ids: Vec<RoleId> = admin_role::ROLE_OPTION_NAMES
                    .iter()
                    .filter_map(|name| get_role_id_option(&command.data.options, name))
                    .collect();
                let action = match admin_role::parse_action(aksi) {
                    Some(action) => action,
                    None => return,
                };
                let guild_id = match command.guild_id {
                    Some(guild_id) => guild_id,
                    None => return,
                };

                if target_user_ids.is_empty() {
                    let _ = command.create_response(&ctx.http, CreateInteractionResponse::Message(
                        CreateInteractionResponseMessage::new()
                            .content("❌ Pilih minimal satu member.")
                            .ephemeral(true),
                    )).await;
                    return;
                }

                match action {
                    AdminRoleAction::Add | AdminRoleAction::Remove if role_ids.is_empty() => {
                        let _ = command.create_response(&ctx.http, CreateInteractionResponse::Message(
                            CreateInteractionResponseMessage::new()
                                .content("❌ Pilih minimal satu role.")
                                .ephemeral(true),
                        )).await;
                    }
                    AdminRoleAction::Add | AdminRoleAction::Remove => {
                        let _ = command.defer_ephemeral(&ctx.http).await;
                        let mut successful_pairs = Vec::new();
                        let mut failed_pairs = Vec::new();
                        let mut skipped_pairs = Vec::new();
                        let mut bot_rejected = Vec::new();
                        let access_role_id = self
                            .config
                            .magang_role_id
                            .parse::<u64>()
                            .ok()
                            .map(RoleId::new);
                        for user_id in &target_user_ids {
                            let target_member = match guild_id.member(&ctx.http, *user_id).await {
                                Ok(target_member) => target_member,
                                Err(_) => {
                                    for role_id in &role_ids {
                                        failed_pairs.push((*user_id, *role_id));
                                    }
                                    continue;
                                }
                            };

                            if is_bot_target(&target_member, &self.config) {
                                if !bot_rejected.contains(user_id) {
                                    bot_rejected.push(*user_id);
                                }
                                continue;
                            }

                            for role_id in &role_ids {
                                if access_role_id == Some(*role_id) {
                                    skipped_pairs.push((*user_id, *role_id));
                                    continue;
                                }

                                let already_in_expected_state = match action {
                                    AdminRoleAction::Add => target_member.roles.contains(role_id),
                                    AdminRoleAction::Remove => !target_member.roles.contains(role_id),
                                    AdminRoleAction::List => false,
                                };
                                if already_in_expected_state {
                                    skipped_pairs.push((*user_id, *role_id));
                                    continue;
                                }

                                let result = match action {
                                    AdminRoleAction::Add => ctx.http.add_member_role(
                                        guild_id,
                                        *user_id,
                                        *role_id,
                                        Some("Admin role add"),
                                    ).await,
                                    AdminRoleAction::Remove => ctx.http.remove_member_role(
                                        guild_id,
                                        *user_id,
                                        *role_id,
                                        Some("Admin role remove"),
                                    ).await,
                                    AdminRoleAction::List => unreachable!(),
                                };
                                if result.is_ok() {
                                    successful_pairs.push((*user_id, *role_id));
                                } else {
                                    failed_pairs.push((*user_id, *role_id));
                                }
                            }
                        }
                        let verb = if matches!(action, AdminRoleAction::Add) {
                            "memberikan"
                        } else {
                            "mencabut"
                        };
                        let format_pairs = |pairs: &[(UserId, RoleId)]| {
                            let mut roles = Vec::new();
                            let mut members = Vec::new();
                            for (user_id, role_id) in pairs {
                                if !roles.contains(role_id) {
                                    roles.push(*role_id);
                                }
                                if !members.contains(user_id) {
                                    members.push(*user_id);
                                }
                            }
                            let role_mentions = roles
                                .iter()
                                .map(|role_id| format!("<@&{role_id}>"))
                                .collect::<Vec<_>>()
                                .join("\n");
                            let member_mentions = members
                                .iter()
                                .map(|user_id| format!("<@{user_id}>"))
                                .collect::<Vec<_>>()
                                .join("\n");
                            (role_mentions, member_mentions)
                        };
                        let mut sections = Vec::new();
                        if !successful_pairs.is_empty() {
                            let (roles, members) = format_pairs(&successful_pairs);
                            sections.push(format!(
                                "✅ **Berhasil {verb} role:**\n{roles}\n\n**Kepada member:**\n{members}"
                            ));
                        }
                        if !failed_pairs.is_empty() {
                            let (roles, members) = format_pairs(&failed_pairs);
                            sections.push(format!(
                                "❌ **Gagal {verb} role:**\n{roles}\n\n**Kepada member:**\n{members}"
                            ));
                        }
                        if !skipped_pairs.is_empty() {
                            let (roles, members) = format_pairs(&skipped_pairs);
                            sections.push(format!(
                                "⚠️ **Dilewati:**\n{roles}\n\n**Kepada member:**\n{members}"
                            ));
                        }
                        if !bot_rejected.is_empty() {
                            let members = bot_rejected
                                .iter()
                                .map(|user_id| format!("<@{user_id}>"))
                                .collect::<Vec<_>>()
                                .join("\n");
                            sections.push(format!(
                                "🤖 **Ditolak (Target adalah Bot / Bot Member):**\n{members}"
                            ));
                        }
                        let embed = CreateEmbed::new()
                            .color(0x5865F2)
                            .description(sections.join("\n────────────\n\n"));
                        let _ = command
                            .edit_response(&ctx.http, EditInteractionResponse::new().embed(embed))
                            .await;
                    }
                    AdminRoleAction::List => {
                        let _ = command.defer_ephemeral(&ctx.http).await;
                        let mut members = Vec::new();
                        for user_id in target_user_ids {
                            if let Ok(target_member) = guild_id.member(&ctx.http, user_id).await {
                                members.push(target_member);
                            }
                        }

                        if members.is_empty() {
                            let _ = command
                                .edit_response(
                                    &ctx.http,
                                    EditInteractionResponse::new()
                                        .content("❌ Tidak dapat mengambil data member."),
                                )
                                .await;
                        } else {
                            let mut embed = if members.len() == 1 {
                                let target_member = &members[0];
                                let display_name = target_member
                                    .nick
                                    .as_deref()
                                    .unwrap_or(&target_member.user.name);
                                let roles = target_member
                                    .roles
                                    .iter()
                                    .map(|role_id| format!("<@&{role_id}>"))
                                    .collect::<Vec<_>>();
                                let description = if roles.is_empty() {
                                    "Member ini tidak punya role apa-apa selain @everyone.".to_string()
                                } else {
                                    roles.join("\n")
                                };
                                CreateEmbed::new()
                                    .title(format!("🎭 Daftar Role: {display_name}"))
                                    .description(description)
                                    .color(0x3498DB)
                                    .footer(CreateEmbedFooter::new(format!(
                                        "Total: {} Role",
                                        target_member.roles.len()
                                    )))
                            } else {
                                let mut embed = CreateEmbed::new()
                                    .title("🎭 Daftar Role Member")
                                    .color(0x3498DB);
                                for target_member in &members {
                                    let display_name = target_member
                                        .nick
                                        .as_deref()
                                        .unwrap_or(&target_member.user.name);
                                    let roles = target_member
                                        .roles
                                        .iter()
                                        .map(|role_id| format!("<@&{role_id}>"))
                                        .collect::<Vec<_>>();
                                    let description = if roles.is_empty() {
                                        "Member ini tidak punya role apa-apa selain @everyone.".to_string()
                                    } else {
                                        roles.join("\n")
                                    };
                                    embed = embed.field(
                                        format!("🎭 Daftar Role: {display_name}"),
                                        description,
                                        false,
                                    );
                                }
                                embed.footer(CreateEmbedFooter::new(format!(
                                    "Total: {} Member",
                                    members.len()
                                )))
                            };

                            if members.len() == 1 {
                                if let Some(avatar) = members[0].user.avatar_url() {
                                    embed = embed.thumbnail(avatar);
                                }
                            }

                            let _ = command
                                .edit_response(&ctx.http, EditInteractionResponse::new().embed(embed))
                                .await;
                        }
                    }
                }
            }

            "akses_bot" => {
                if !is_admin_besar(member, &self.config) {
                    let _ = command.create_response(&ctx.http, CreateInteractionResponse::Message(
                        CreateInteractionResponseMessage::new().content("❌ DITOLAK! Khusus Admin Besar!").ephemeral(true)
                    )).await;
                    return;
                }

                let aksi = get_string_option(&command.data.options, "aksi").unwrap_or("list");
                let target_user_ids: Vec<UserId> = akses_bot::MEMBER_OPTION_NAMES
                    .iter()
                    .filter_map(|name| get_user_id_option(&command.data.options, name))
                    .collect();
                let guild_id = match command.guild_id {
                    Some(guild_id) => guild_id,
                    None => return,
                };
                let role_id = match self.config.magang_role_id.parse::<u64>() {
                    Ok(role_id) => RoleId::new(role_id),
                    Err(_) => {
                        let _ = command.create_response(&ctx.http, CreateInteractionResponse::Message(
                            CreateInteractionResponseMessage::new()
                                .content("❌ ID role Akses Bot tidak valid.")
                                .ephemeral(true),
                        )).await;
                        return;
                    }
                };

                match akses_bot::parse_action(aksi) {
                    Some(AksesBotAction::Give) => {
                        if target_user_ids.is_empty() {
                            let _ = command.create_response(&ctx.http, CreateInteractionResponse::Message(
                                CreateInteractionResponseMessage::new().content("❌ Pilih minimal satu member.").ephemeral(true)
                            )).await;
                            return;
                        }
                        let _ = command.defer_ephemeral(&ctx.http).await;
                        let mut successful = Vec::new();
                        let mut skipped = Vec::new();
                        let mut failed = Vec::new();
                        let mut bot_rejected = Vec::new();
                        for user_id in target_user_ids {
                            let target_member = match guild_id.member(&ctx.http, user_id).await {
                                Ok(target_member) => target_member,
                                Err(_) => {
                                    failed.push(user_id);
                                    continue;
                                }
                            };
                            if is_bot_target(&target_member, &self.config) {
                                bot_rejected.push(user_id);
                                continue;
                            }
                            if target_member.roles.contains(&role_id) {
                                skipped.push(user_id);
                                continue;
                            }
                            match ctx.http.add_member_role(guild_id, user_id, role_id, Some("Akses bot diberikan")).await {
                                Ok(()) => successful.push(user_id),
                                Err(_) => failed.push(user_id),
                            }
                        }
                        let mentions = |ids: &[UserId]| ids.iter().map(|id| format!("<@{id}>")).collect::<Vec<_>>().join("\n");
                        let mut sections = Vec::new();
                        if !successful.is_empty() {
                            sections.push(format!("✅ **Berhasil memberikan akses bot:**\n{}", mentions(&successful)));
                        }
                        if !failed.is_empty() {
                            sections.push(format!("❌ **Gagal memberikan akses bot:**\n{}", mentions(&failed)));
                        }
                        if !skipped.is_empty() {
                            sections.push(format!("⚠️ **Dilewati:**\n{}", mentions(&skipped)));
                        }
                        if !bot_rejected.is_empty() {
                            sections.push(format!("🤖 **Ditolak (Target adalah Bot / Bot Member):**\n{}", mentions(&bot_rejected)));
                        }
                        let _ = command.edit_response(&ctx.http, EditInteractionResponse::new().content(sections.join("\n\n────────────\n\n"))).await;
                    }
                    Some(AksesBotAction::Remove) => {
                        if target_user_ids.is_empty() {
                            let _ = command.create_response(&ctx.http, CreateInteractionResponse::Message(
                                CreateInteractionResponseMessage::new().content("❌ Pilih minimal satu member.").ephemeral(true)
                            )).await;
                            return;
                        }
                        let _ = command.defer_ephemeral(&ctx.http).await;
                        let mut successful = Vec::new();
                        let mut skipped = Vec::new();
                        let mut failed = Vec::new();
                        let mut bot_rejected = Vec::new();
                        for user_id in target_user_ids {
                            let target_member = match guild_id.member(&ctx.http, user_id).await {
                                Ok(target_member) => target_member,
                                Err(_) => {
                                    failed.push(user_id);
                                    continue;
                                }
                            };
                            if is_bot_target(&target_member, &self.config) {
                                bot_rejected.push(user_id);
                                continue;
                            }
                            if !target_member.roles.contains(&role_id) {
                                skipped.push(user_id);
                                continue;
                            }
                            match ctx.http.remove_member_role(guild_id, user_id, role_id, Some("Akses bot dicabut")).await {
                                Ok(()) => successful.push(user_id),
                                Err(_) => failed.push(user_id),
                            }
                        }
                        let mentions = |ids: &[UserId]| ids.iter().map(|id| format!("<@{id}>")).collect::<Vec<_>>().join("\n");
                        let mut sections = Vec::new();
                        if !successful.is_empty() {
                            sections.push(format!("✅ **Berhasil mencabut akses bot:**\n{}", mentions(&successful)));
                        }
                        if !failed.is_empty() {
                            sections.push(format!("❌ **Gagal mencabut akses bot:**\n{}", mentions(&failed)));
                        }
                        if !skipped.is_empty() {
                            sections.push(format!("⚠️ **Dilewati:**\n{}", mentions(&skipped)));
                        }
                        if !bot_rejected.is_empty() {
                            sections.push(format!("🤖 **Ditolak (Target adalah Bot / Bot Member):**\n{}", mentions(&bot_rejected)));
                        }
                        let _ = command.edit_response(&ctx.http, EditInteractionResponse::new().content(sections.join("\n\n────────────\n\n"))).await;
                    }
                    Some(AksesBotAction::List) => {
                        let _ = command.defer_ephemeral(&ctx.http).await;
                        match guild_id.members(&ctx.http, None, None).await {
                            Ok(members) => {
                                let users = members
                                    .iter()
                                    .filter(|target_member| target_member.roles.contains(&role_id))
                                    .map(|target_member| format!("• <@{}>", target_member.user.id))
                                    .collect::<Vec<_>>();
                                let description = if users.is_empty() {
                                    "Belum ada member dengan role Akses Bot.".to_string()
                                } else {
                                    users.join("\n")
                                };
                                let embed = CreateEmbed::new()
                                    .title("📋 Daftar Akses Bot")
                                    .description(description)
                                    .color(0x3498DB);
                                let _ = command.edit_response(&ctx.http, EditInteractionResponse::new().embed(embed)).await;
                            }
                            Err(error) => {
                                let _ = command.edit_response(&ctx.http, EditInteractionResponse::new().content(format!("❌ Gagal mengambil daftar role Akses Bot: {error}"))).await;
                            }
                        }
                    }
                    None => {}
                }
            }

            "hapus_channel" => {
                if !is_admin_besar(member, &self.config) {
                    let _ = command.create_response(&ctx.http, CreateInteractionResponse::Message(
                        CreateInteractionResponseMessage::new().content("❌ DITOLAK! Khusus Admin Besar!").ephemeral(true)
                    )).await;
                    return;
                }

                let mut channel_ids: Vec<ChannelId> = utility::CHANNEL_OPTION_NAMES
                    .iter()
                    .filter_map(|name| get_channel_id_option(&command.data.options, name))
                    .collect();
                if channel_ids.is_empty() {
                    channel_ids.push(command.channel_id);
                }

                let now_ms = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_millis())
                    .unwrap_or(0);
                let token = format!("{}_{}", member.user.id, now_ms);

                if let Ok(mut pending) = self.pending_channel_deletions.lock() {
                    pending.retain(|_, (_, _, created_at)| created_at.elapsed() < Duration::from_secs(300));
                    pending.insert(token.clone(), (member.user.id, channel_ids.clone(), Instant::now()));
                }

                let channels_list = channel_ids
                    .iter()
                    .map(|channel_id| format!("• <#{}>", channel_id))
                    .collect::<Vec<_>>()
                    .join("\n");

                let embed = CreateEmbed::new()
                    .title("⚠️ Konfirmasi Penghapusan Channel")
                    .description(format!(
                        "Apakah kamu yakin ingin menghapus channel berikut secara permanen?\n\n**Daftar Channel ({}):**\n{}\n\n*Peringatan: Tindakan ini permanen dan semua pesan di dalamnya tidak dapat dikembalikan!*",
                        channel_ids.len(),
                        channels_list
                    ))
                    .color(0xED4245);

                let row = CreateActionRow::Buttons(vec![
                    CreateButton::new(format!("hapus_ch:{token}"))
                        .label("Hapus")
                        .style(ButtonStyle::Danger)
                        .emoji('🗑'),
                    CreateButton::new(format!("batal_hapus_ch:{token}"))
                        .label("Batal")
                        .style(ButtonStyle::Secondary)
                        .emoji('❌'),
                ]);

                let _ = command.create_response(&ctx.http, CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .embed(embed)
                        .components(vec![row])
                        .ephemeral(true)
                )).await;
            }

            "bersihkan" => {
                if !has_admin_access(member, &self.config) {
                    let _ = command.create_response(&ctx.http, CreateInteractionResponse::Message(
                        CreateInteractionResponseMessage::new().content("❌ DITOLAK! Kamu bukan admin/magang.").ephemeral(true)
                    )).await;
                    return;
                }

                let mode_str = get_string_option(&command.data.options, "mode").unwrap_or("terbaru");
                let jumlah_raw = get_int_option(&command.data.options, "jumlah").unwrap_or(0);

                let amount = match utility::validate_clean_amount(jumlah_raw) {
                    Ok(val) => val,
                    Err(err) => {
                        let _ = command.create_response(&ctx.http, CreateInteractionResponse::Message(
                            CreateInteractionResponseMessage::new().content(err).ephemeral(true)
                        )).await;
                        return;
                    }
                };

                let _ = command.defer_ephemeral(&ctx.http).await;

                let channel_id = command.channel_id;
                let messages_result = if mode_str == "terbaru" {
                    channel_id.messages(&ctx.http, GetMessages::new().limit(amount as u8)).await
                } else {
                    channel_id.messages(&ctx.http, GetMessages::new().limit(amount as u8).after(MessageId::new(1))).await
                };

                match messages_result {
                    Ok(messages) if !messages.is_empty() => {
                        let count = messages.len();
                        let fourteen_days_ago = Timestamp::from_unix_timestamp(
                            Timestamp::now().unix_timestamp() - (14 * 86400),
                        ).unwrap_or(Timestamp::now());

                        let mut bulk_ids = Vec::new();
                        let mut old_ids = Vec::new();

                        for m in &messages {
                            if m.timestamp < fourteen_days_ago {
                                old_ids.push(m.id);
                            } else {
                                bulk_ids.push(m.id);
                            }
                        }

                        if !bulk_ids.is_empty() {
                            let _ = channel_id.delete_messages(&ctx.http, &bulk_ids).await;
                        }

                        for id in old_ids {
                            let _ = channel_id.delete_message(&ctx.http, id).await;
                            tokio::time::sleep(Duration::from_millis(50)).await;
                        }

                        if !is_admin_besar(member, &self.config) {
                            log_magang_action(
                                &ctx.http,
                                &self.config,
                                member.user.id,
                                channel_id,
                                &format!("/bersihkan {mode_str} {count} pesan"),
                            ).await;
                        }

                        let success_text = utility::clean_success_message(count, mode_str);
                        let _ = command.edit_response(&ctx.http, EditInteractionResponse::new().content(success_text)).await;
                    }
                    _ => {
                        let _ = command.edit_response(&ctx.http, EditInteractionResponse::new().content("❌ Gagal mengambil pesan atau channel sudah kosong.")).await;
                    }
                }
            }

            "admin_chat" => {
                if !has_admin_access(member, &self.config) {
                    let _ = command.create_response(&ctx.http, CreateInteractionResponse::Message(
                        CreateInteractionResponseMessage::new().content("❌ DITOLAK! Kamu bukan admin/magang.").ephemeral(true)
                    )).await;
                    return;
                }

                let aksi = get_string_option(&command.data.options, "aksi").unwrap_or("");
                if !is_admin_besar(member, &self.config) {
                    log_magang_action(
                        &ctx.http,
                        &self.config,
                        member.user.id,
                        command.channel_id,
                        &format!("/admin_chat {aksi}"),
                    )
                    .await;
                }

                match admin_chat::parse_action(aksi) {
                    Some(AdminChatAction::SetupTicket) => {
                        let embed = CreateEmbed::new()
                            .title(admin_chat::TICKET_PANEL_TITLE)
                            .description(admin_chat::TICKET_PANEL_DESC)
                            .color(admin_chat::TICKET_PANEL_COLOR);

                        let row = CreateActionRow::Buttons(vec![
                            CreateButton::new(admin_chat::TICKET_BUTTON_ID)
                                .label(admin_chat::TICKET_BUTTON_LABEL)
                                .style(ButtonStyle::Success)
                                .emoji('🎫'),
                        ]);

                        let _ = command.create_response(&ctx.http, CreateInteractionResponse::Message(
                            CreateInteractionResponseMessage::new().content("Panel tiket berhasil dimunculkan!").ephemeral(true)
                        )).await;

                        let _ = command.channel_id.send_message(&ctx.http, CreateMessage::new().embed(embed).components(vec![row])).await;
                    }
                    Some(AdminChatAction::Printer) => {
                        let teks = get_string_option(&command.data.options, "teks_printer").unwrap_or("");
                        match admin_chat::format_printer_text(teks) {
                            Ok(formatted) => {
                                let _ = command.create_response(&ctx.http, CreateInteractionResponse::Message(
                                    CreateInteractionResponseMessage::new().content(formatted)
                                )).await;
                            }
                            Err(err) => {
                                let _ = command.create_response(&ctx.http, CreateInteractionResponse::Message(
                                    CreateInteractionResponseMessage::new().content(err).ephemeral(true)
                                )).await;
                            }
                        }
                    }
                    Some(AdminChatAction::CallGuard) => {
                        let _ = command.defer_ephemeral(&ctx.http).await;
                        let guild_id = match command.guild_id {
                            Some(guild_id) => guild_id,
                            None => {
                                let _ = command.edit_response(&ctx.http, EditInteractionResponse::new().content("❌ Command ini hanya bisa dipakai di server." )).await;
                                return;
                            }
                        };
                        let caller_channel = ctx
                            .cache
                            .guild(guild_id)
                            .and_then(|guild| guild.voice_states.get(&member.user.id).cloned())
                            .and_then(|state| state.channel_id);
                        let caller_channel = match caller_channel {
                            Some(channel_id) => channel_id,
                            None => {
                                let _ = command.edit_response(&ctx.http, EditInteractionResponse::new().content(admin_chat::GUARD_NOT_IN_VC)).await;
                                return;
                            }
                        };
                        let manager = match songbird::get(&ctx).await {
                            Some(manager) => manager,
                            None => {
                                let _ = command.edit_response(&ctx.http, EditInteractionResponse::new().content("❌ Sistem voice belum siap.")).await;
                                return;
                            }
                        };
                        if let Some(call) = manager.get(guild_id) {
                            let current_channel = call.lock().await.current_channel();
                            if current_channel == Some(caller_channel.into()) {
                                let _ = command.edit_response(&ctx.http, EditInteractionResponse::new().content(admin_chat::GUARD_ALREADY_HERE)).await;
                                return;
                            }
                            if let Some(current_channel) = current_channel {
                                let _ = command.edit_response(&ctx.http, EditInteractionResponse::new().content(format!("🛡️ Aku sedang menjaga channel lain (<#{current_channel}>). Usir aku dulu jika ingin pindah."))).await;
                                return;
                            }
                        }
                        match manager.join(guild_id, caller_channel).await {
                            Ok(_) => {
                                if let Ok(mut owners) = self.guard_owner.lock() {
                                    owners.insert(guild_id, GuardOwner { is_admin_besar: is_admin_besar(member, &self.config) });
                                }
                                if let Ok(mut empty_since) = self.guard_empty_since.lock() {
                                    empty_since.remove(&guild_id);
                                }
                                let _ = command.edit_response(&ctx.http, EditInteractionResponse::new().content(format!("🛡️ Bot Anti-Spam siap! Aku sedang memantau di <#{caller_channel}>."))).await;
                            }
                            Err(err) => {
                                let _ = command.edit_response(&ctx.http, EditInteractionResponse::new().content(format!("❌ Gagal masuk Voice Channel: {err:?}"))).await;
                            }
                        }
                    }
                    Some(AdminChatAction::DismissGuard) => {
                        let _ = command.defer_ephemeral(&ctx.http).await;
                        let guild_id = match command.guild_id {
                            Some(guild_id) => guild_id,
                            None => return,
                        };
                        let owner = self.guard_owner.lock().ok().and_then(|owners| owners.get(&guild_id).copied());
                        if let Some(owner) = owner {
                            if owner.is_admin_besar && !is_admin_besar(member, &self.config) {
                                let _ = command.edit_response(&ctx.http, EditInteractionResponse::new().content("❌ Satpam ini dipanggil Admin Besar, jadi hanya Admin Besar yang boleh mengusirnya.")).await;
                                return;
                            }
                        }
                        let manager = match songbird::get(&ctx).await {
                            Some(manager) => manager,
                            None => {
                                let _ = command.edit_response(&ctx.http, EditInteractionResponse::new().content(admin_chat::GUARD_NOT_ACTIVE)).await;
                                return;
                            }
                        };
                        match manager.remove(guild_id).await {
                            Ok(_) => {
                                if let Ok(mut owners) = self.guard_owner.lock() {
                                    owners.remove(&guild_id);
                                }
                                if let Ok(mut empty_since) = self.guard_empty_since.lock() {
                                    empty_since.remove(&guild_id);
                                }
                                let _ = command.edit_response(&ctx.http, EditInteractionResponse::new().content(admin_chat::GUARD_DISMISSED)).await;
                            }
                            Err(_) => {
                                let _ = command.edit_response(&ctx.http, EditInteractionResponse::new().content(admin_chat::GUARD_NOT_ACTIVE)).await;
                            }
                        }
                    }
                    None => {}
                }
            }

            "pengingat" => {
                let aksi = get_string_option(&command.data.options, "aksi").unwrap_or("list");

                match aksi {
                    "tambah" => {
                        if !has_admin_access(member, &self.config) {
                            let _ = command.create_response(&ctx.http, CreateInteractionResponse::Message(
                                CreateInteractionResponseMessage::new().content("❌ DITOLAK! Menambah jadwal publik khusus Admin.").ephemeral(true)
                            )).await;
                            return;
                        }

                        let tugas = get_string_option(&command.data.options, "tugas").unwrap_or("");
                        let waktu = get_string_option(&command.data.options, "waktu").unwrap_or("");
                        let tampilkan = get_string_option(&command.data.options, "tampilkan").unwrap_or("privat");
                        let is_public = tampilkan == "publik";
                        let repo = ReminderRepository::new(&self.database);

                        match ReminderService::build(&member.user.id.to_string(), &command.channel_id.to_string(), tugas, waktu, is_public) {
                            Ok(rem) => {
                                match repo.create(&rem) {
                                    Ok(_) => {
                                        let mode = if is_public { "publik" } else { "privat" };
                                        let content = format!(
                                            "✅ Mantap! Pengingat **{}** berhasil disimpan untuk {}.\nMode: {}",
                                            tugas,
                                            ReminderService::display_datetime(waktu),
                                            mode,
                                        );
                                        let _ = command.create_response(&ctx.http, CreateInteractionResponse::Message(
                                            CreateInteractionResponseMessage::new().content(content).ephemeral(true)
                                        )).await;

                                        if !is_admin_besar(member, &self.config) {
                                            log_magang_action(
                                                &ctx.http,
                                                &self.config,
                                                member.user.id,
                                                command.channel_id,
                                                &format!("/pengingat tambah ({tugas}) - mode: {mode}"),
                                            ).await;
                                        }
                                    }
                                    Err(error) => {
                                        let _ = command.create_response(&ctx.http, CreateInteractionResponse::Message(
                                            CreateInteractionResponseMessage::new().content(format!("❌ Pengingat gagal disimpan: {error}")).ephemeral(true)
                                        )).await;
                                    }
                                }
                            }
                            Err(err) => {
                                let _ = command.create_response(&ctx.http, CreateInteractionResponse::Message(
                                    CreateInteractionResponseMessage::new().content(format!("❌ Gagal: {err}")).ephemeral(true)
                                )).await;
                            }
                        }
                    }
                    "hapus" => {
                        if !has_admin_access(member, &self.config) {
                            let _ = command.create_response(&ctx.http, CreateInteractionResponse::Message(
                                CreateInteractionResponseMessage::new().content("❌ DITOLAK! Menghapus jadwal khusus Admin.").ephemeral(true)
                            )).await;
                            return;
                        }

                        let ids: Vec<i64> = get_string_option(&command.data.options, "id")
                            .unwrap_or("")
                            .split(|character: char| character == ',' || character.is_whitespace())
                            .filter_map(|value| value.trim().parse::<i64>().ok())
                            .filter(|id| *id > 0)
                            .take(5)
                            .collect();
                        if ids.is_empty() {
                            let _ = command.create_response(&ctx.http, CreateInteractionResponse::Message(
                                CreateInteractionResponseMessage::new().content("❌ Isi minimal satu ID pengingat.").ephemeral(true)
                            )).await;
                            return;
                        }

                        let repo = ReminderRepository::new(&self.database);
                        let reminders = repo.list_all().unwrap_or_default();
                        let mut deleted_ids = Vec::new();
                        let mut missing_ids = Vec::new();
                        for id in ids {
                            let target = id.checked_sub(1).and_then(|index| reminders.get(index as usize));
                            if let Some(reminder) = target {
                                if repo.delete(reminder.id).unwrap_or(false) {
                                    deleted_ids.push(id);
                                } else {
                                    missing_ids.push(id);
                                }
                            } else {
                                missing_ids.push(id);
                            }
                        }

                        if !deleted_ids.is_empty() {
                            let _ = command.create_response(&ctx.http, CreateInteractionResponse::Message(
                                CreateInteractionResponseMessage::new().content(format!("✅ Pengingat ID **{}** berhasil dihapus!{}", 
                                    deleted_ids.iter().map(ToString::to_string).collect::<Vec<_>>().join(", "),
                                    if missing_ids.is_empty() { String::new() } else { format!("\n❌ ID tidak ditemukan/gagal: **{}**", missing_ids.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ")) }
                                )).ephemeral(true)
                            )).await;

                            if !is_admin_besar(member, &self.config) {
                                let deleted_str = deleted_ids.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ");
                                log_magang_action(
                                    &ctx.http,
                                    &self.config,
                                    member.user.id,
                                    command.channel_id,
                                    &format!("/pengingat hapus ID: {deleted_str}"),
                                ).await;
                            }
                        } else {
                            let _ = command.create_response(&ctx.http, CreateInteractionResponse::Message(
                                CreateInteractionResponseMessage::new().content(format!("❌ Nomor ID tidak ditemukan! **{}**", missing_ids.iter().map(ToString::to_string).collect::<Vec<_>>().join(", "))).ephemeral(true)
                            )).await;
                        }
                    }
                    _ => {
                        let tampilkan = get_string_option(&command.data.options, "tampilkan").unwrap_or("privat");
                        let is_admin = has_admin_access(member, &self.config);
                        let is_public = tampilkan == "publik" && is_admin;
                        let repo = ReminderRepository::new(&self.database);
                        let list = repo.list_all()
                            .map(|reminders| reminders.into_iter().filter(|reminder| is_admin || reminder.is_public).collect::<Vec<_>>())
                            .unwrap_or_default();
                        let desc = if list.is_empty() {
                            if is_admin { "Belum ada pengingat aktif." } else { "Belum ada jadwal publik nih." }.to_string()
                        } else {
                            list.iter().enumerate().map(|(index, r)| {
                                let mode = if r.is_public { "📢 Publik" } else { "🔒 Privat" };
                                format!("**ID: {} - {}**\n⏰ {} | {}", index + 1, r.task, ReminderService::display_datetime(&r.scheduled_at), mode)
                            }).collect::<Vec<_>>().join("\n")
                        };
                        let mut embed = CreateEmbed::new().title("📅 Daftar Deadline & Jadwal").color(0x3498DB);
                        if list.is_empty() {
                            embed = embed.description(desc);
                        } else {
                            for (index, reminder) in list.iter().enumerate() {
                                let mode = if reminder.is_public { "📢 Publik" } else { "🎫 Privat" };
                                embed = embed.field(
                                    format!("ID: {} - {}", index + 1, reminder.task),
                                    format!("⏰ {} | {}", ReminderService::display_datetime(&reminder.scheduled_at), mode),
                                    false,
                                );
                            }
                        }
                        if is_public {
                            let _ = command.create_response(&ctx.http, CreateInteractionResponse::Message(
                                CreateInteractionResponseMessage::new().embed(embed)
                            )).await;

                            if !is_admin_besar(member, &self.config) {
                                log_magang_action(
                                    &ctx.http,
                                    &self.config,
                                    member.user.id,
                                    command.channel_id,
                                    "/pengingat list (tampilkan: publik)",
                                ).await;
                            }
                        } else {
                            let _ = command.create_response(&ctx.http, CreateInteractionResponse::Message(
                                CreateInteractionResponseMessage::new().embed(embed).ephemeral(true)
                            )).await;
                        }
                    }
                }
            }

            "undian" => {
                let peserta_raw = get_string_option(&command.data.options, "peserta").unwrap_or("");
                let participants = undian::extract_user_mentions(peserta_raw);

                if let Err(err) = undian::validate_participants(&participants) {
                    let _ = command.create_response(&ctx.http, CreateInteractionResponse::Message(
                        CreateInteractionResponseMessage::new().content(err).ephemeral(true)
                    )).await;
                    return;
                }

                let _ = command.defer(&ctx.http).await;

                let winners = undian::shuffle_participants(participants);
                let mut result_text = String::new();

                for (index, winner) in winners.iter().enumerate() {
                    let remaining = winners.len() - index;
                    if remaining > 1 {
                        for tick in 0..4 {
                            let visual_index = index + (tick % remaining);
                            let description = undian::build_step_description(
                                &result_text,
                                &winners[visual_index],
                                index + 1,
                            );
                            let embed = CreateEmbed::new()
                                .title("🎲 Mengocok Nama...")
                                .description(description)
                                .color(0xE67E22);
                            let _ = command
                                .edit_response(&ctx.http, EditInteractionResponse::new().embed(embed))
                                .await;
                            tokio::time::sleep(Duration::from_millis(350)).await;
                        }
                    }

                    result_text.push_str(&format!("**{}.** <@{}> ✅\n", index + 1, winner));
                    let title = if index + 1 == winners.len() {
                        "🎉 Hasil Undian Selesai!"
                    } else {
                        "🎲 Mengocok Nama..."
                    };
                    let color = if index + 1 == winners.len() {
                        0xF1C40F
                    } else {
                        0xE67E22
                    };
                    let embed = CreateEmbed::new()
                        .title(title)
                        .description(format!(
                            "Jeng jeng! Inilah urutan hasil undiannya:\n\n{result_text}"
                        ))
                        .color(color);
                    let _ = command
                        .edit_response(&ctx.http, EditInteractionResponse::new().embed(embed))
                        .await;

                    if remaining > 1 {
                        tokio::time::sleep(Duration::from_millis(600)).await;
                    }
                }
            }

            "penjara" => {
                if !has_admin_access(member, &self.config) {
                    let _ = command.create_response(&ctx.http, CreateInteractionResponse::Message(
                        CreateInteractionResponseMessage::new().content("❌ DITOLAK! Khusus Admin dan Magang!").ephemeral(true)
                    )).await;
                    return;
                }

                let guild_id = match command.guild_id {
                    Some(id) => id,
                    None => {
                        let _ = command.create_response(&ctx.http, CreateInteractionResponse::Message(
                            CreateInteractionResponseMessage::new().content("❌ Perintah ini hanya bisa digunakan di server.").ephemeral(true)
                        )).await;
                        return;
                    }
                };

                let aksi = get_string_option(&command.data.options, "aksi").unwrap_or("penjara");
                let action = match penjara::parse_action(aksi) {
                    Some(act) => act,
                    None => return,
                };

                let repo = PrisonerRepository::new(&self.database);

                match action {
                    PenjaraAction::List => {
                        let prisoners = repo.list_all().unwrap_or_default();
                        let mut embed = CreateEmbed::new()
                            .title("⛓️ Daftar Tahanan Server")
                            .color(0x34495E);

                        if prisoners.is_empty() {
                            embed = embed.description("Saat ini tidak ada member yang sedang dipenjara. Server aman dan damai! 🕊️");
                        } else {
                            let mut desc = format!("Total Tahanan Aktif: **{}** orang\n\n", prisoners.len());
                            for (idx, p) in prisoners.iter().enumerate() {
                                let release_str = match p.release_at {
                                    Some(ts) => format!("<t:{ts}:f> (<t:{ts}:R>)"),
                                    None => "♾️ **Permanen (Infinite)**".to_string(),
                                };
                                desc.push_str(&format!(
                                    "**{}.** <@{}>\n• Dipenjara oleh: <@{}>\n• Waktu masuk: <t:{}:f> (<t:{}:R>)\n• Bebas pada: {}\n\n",
                                    idx + 1,
                                    p.user_id,
                                    p.jailed_by,
                                    p.jailed_at,
                                    p.jailed_at,
                                    release_str
                                ));
                            }
                            embed = embed.description(desc);
                        }

                        let _ = command.create_response(&ctx.http, CreateInteractionResponse::Message(
                            CreateInteractionResponseMessage::new().embed(embed).ephemeral(true)
                        )).await;
                    }

                    PenjaraAction::Jail => {
                        let target_user_ids: Vec<UserId> = penjara::MEMBER_OPTION_NAMES
                            .iter()
                            .filter_map(|name| get_user_id_option(&command.data.options, name))
                            .collect();

                        if target_user_ids.is_empty() {
                            let _ = command.create_response(&ctx.http, CreateInteractionResponse::Message(
                                CreateInteractionResponseMessage::new().content("❌ Pilih minimal satu member yang ingin dipenjara.").ephemeral(true)
                            )).await;
                            return;
                        }

                        let durasi_raw = get_string_option(&command.data.options, "durasi").unwrap_or("");
                        let duration_secs = if durasi_raw.trim().is_empty() {
                            None
                        } else {
                            penjara::parse_duration(durasi_raw)
                        };

                        let now = match std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
                            Ok(d) => d.as_secs() as i64,
                            Err(_) => 0,
                        };

                        let release_at = duration_secs.and_then(|secs| if secs > 0 { Some(now + secs) } else { None });

                        let criminal_role = match self.config.criminal_role_id.parse::<u64>() {
                            Ok(id) => RoleId::new(id),
                            Err(_) => {
                                let _ = command.create_response(&ctx.http, CreateInteractionResponse::Message(
                                    CreateInteractionResponseMessage::new().content("❌ ID role kriminal tidak valid di konfigurasi.").ephemeral(true)
                                )).await;
                                return;
                            }
                        };

                        let _ = command.defer_ephemeral(&ctx.http).await;

                        let is_caller_admin_besar = is_admin_besar(member, &self.config);
                        let mut success = Vec::new();
                        let mut rejected = Vec::new();
                        let mut skipped_existing = Vec::new();

                        for user_id in target_user_ids {
                            let user_id_str = user_id.to_string();

                            if user_id == ctx.cache.current_user().id {
                                rejected.push((user_id, "Bot tidak bisa dipenjara".to_string()));
                                continue;
                            }

                            // Anti-double input
                            if let Ok(true) = repo.exists(&user_id_str) {
                                skipped_existing.push(user_id);
                                continue;
                            }

                            let target_member = match guild_id.member(&ctx.http, user_id).await {
                                Ok(m) => m,
                                Err(_) => {
                                    rejected.push((user_id, "Member tidak ditemukan di server".to_string()));
                                    continue;
                                }
                            };

                            if is_bot_target(&target_member, &self.config) {
                                rejected.push((user_id, "Target adalah Bot / memiliki role Bot Member".to_string()));
                                continue;
                            }

                            // Role-access: Admin Besar tidak bisa dipenjara oleh siapapun
                            if is_admin_besar(&target_member, &self.config) {
                                rejected.push((user_id, "Target adalah Admin Besar (kebal penjara)".to_string()));
                                continue;
                            }

                            // Magang tidak bisa memenjarakan sesama Magang atau Admin Besar
                            if !is_caller_admin_besar && has_admin_access(&target_member, &self.config) {
                                rejected.push((user_id, "Admin Magang tidak boleh memenjarakan sesama Staff".to_string()));
                                continue;
                            }

                            // Simpan role asli member (kecualikan criminal_role jika sudah ada)
                            let saved_roles = target_member
                                .roles
                                .iter()
                                .filter(|r| **r != criminal_role)
                                .map(|r| r.to_string())
                                .collect::<Vec<_>>()
                                .join(",");

                            let prisoner = crate::models::prisoner::Prisoner::new(
                                &user_id_str,
                                saved_roles,
                                member.user.id.to_string(),
                                now,
                                release_at,
                            );

                            if let Err(e) = repo.insert(&prisoner) {
                                rejected.push((user_id, format!("Gagal menyimpan ke database: {e}")));
                                continue;
                            }

                            // Ganti role member jadi hanya role kriminal (1 request)
                            if let Err(e) = guild_id.edit_member(&ctx.http, user_id, EditMember::new().roles(vec![criminal_role])).await {
                                let _ = repo.delete(&user_id_str);
                                rejected.push((user_id, format!("Gagal mengubah role di Discord: {e}")));
                                continue;
                            }

                            success.push(user_id);
                        }

                        if !is_caller_admin_besar && !success.is_empty() {
                            let targets_str = success.iter().map(|id| format!("<@{id}>")).collect::<Vec<_>>().join(", ");
                            log_magang_action(
                                &ctx.http,
                                &self.config,
                                member.user.id,
                                command.channel_id,
                                &format!("/penjara ({targets_str})"),
                            ).await;
                        }

                        let mut response = String::new();
                        if !success.is_empty() {
                            let targets_str = success.iter().map(|id| format!("<@{id}>")).collect::<Vec<_>>().join(", ");
                            let dur_str = match release_at {
                                Some(ts) => format!("sampai <t:{ts}:f> (<t:{ts}:R>)"),
                                None => "secara **Permanen (Infinite)**".to_string(),
                            };
                            response.push_str(&format!("⚖️ **Berhasil memenjarakan:** {targets_str} {dur_str}!\n"));
                        }

                        if !skipped_existing.is_empty() {
                            let targets_str = skipped_existing.iter().map(|id| format!("<@{id}>")).collect::<Vec<_>>().join(", ");
                            response.push_str(&format!("⚠️ **Dilewati (Sudah berstatus tahanan):** {targets_str}\n"));
                        }

                        if !rejected.is_empty() {
                            let rejected_str = rejected
                                .iter()
                                .map(|(id, reason)| format!("<@{id}> ({reason})"))
                                .collect::<Vec<_>>()
                                .join(", ");
                            response.push_str(&format!("❌ **Ditolak:** {rejected_str}\n"));
                        }

                        let _ = command.edit_response(&ctx.http, EditInteractionResponse::new().content(response)).await;
                    }

                    PenjaraAction::Free => {
                        let target_user_ids: Vec<UserId> = penjara::MEMBER_OPTION_NAMES
                            .iter()
                            .filter_map(|name| get_user_id_option(&command.data.options, name))
                            .collect();

                        if target_user_ids.is_empty() {
                            let _ = command.create_response(&ctx.http, CreateInteractionResponse::Message(
                                CreateInteractionResponseMessage::new().content("❌ Pilih minimal satu member yang ingin dibebaskan.").ephemeral(true)
                            )).await;
                            return;
                        }

                        let _ = command.defer_ephemeral(&ctx.http).await;

                        let mut freed = Vec::new();
                        let mut not_found = Vec::new();

                        for user_id in target_user_ids {
                            let user_id_str = user_id.to_string();
                            match repo.get(&user_id_str) {
                                Ok(Some(prisoner)) => {
                                    let restored_roles: Vec<RoleId> = prisoner
                                        .saved_role_ids()
                                        .into_iter()
                                        .filter_map(|r| r.parse::<u64>().ok())
                                        .map(RoleId::new)
                                        .collect();

                                    let _ = guild_id.edit_member(&ctx.http, user_id, EditMember::new().roles(restored_roles)).await;
                                    let _ = repo.delete(&user_id_str);
                                    freed.push(user_id);
                                }
                                _ => {
                                    not_found.push(user_id);
                                }
                            }
                        }

                        if !is_admin_besar(member, &self.config) && !freed.is_empty() {
                            let targets_str = freed.iter().map(|id| format!("<@{id}>")).collect::<Vec<_>>().join(", ");
                            log_magang_action(
                                &ctx.http,
                                &self.config,
                                member.user.id,
                                command.channel_id,
                                &format!("/penjara bebaskan ({targets_str})"),
                            ).await;
                        }

                        let mut response = String::new();
                        if !freed.is_empty() {
                            let targets_str = freed.iter().map(|id| format!("<@{id}>")).collect::<Vec<_>>().join(", ");
                            response.push_str(&format!("🕊️ **Berhasil membebaskan dan mengembalikan role asli:** {targets_str}!\n"));
                        }

                        if !not_found.is_empty() {
                            let targets_str = not_found.iter().map(|id| format!("<@{id}>")).collect::<Vec<_>>().join(", ");
                            response.push_str(&format!("❌ **Bukan tahanan (Tidak ditemukan di database penjara):** {targets_str}\n"));
                        }

                        let _ = command.edit_response(&ctx.http, EditInteractionResponse::new().content(response)).await;
                    }
                }
            }

            _ => {}
        }
    }

    async fn handle_button_component(&self, ctx: &Context, component: ComponentInteraction) {
        match component.data.custom_id.as_str() {
            "tiket_bantuan" => {
                let member = match &component.member {
                    Some(m) => m,
                    None => return,
                };

                let guild_id = match component.guild_id {
                    Some(g) => g,
                    None => return,
                };

                let channel_name = TicketService::channel_name(&member.user.name);

                if let Ok(channels) = guild_id.channels(&ctx.http).await {
                    for (_id, ch) in channels {
                        if ch.name == channel_name {
                            let _ = component.create_response(&ctx.http, CreateInteractionResponse::Message(
                                CreateInteractionResponseMessage::new().content(format!("Eits, kamu masih punya tiket terbuka di <#{}>!", ch.id)).ephemeral(true)
                            )).await;
                            return;
                        }
                    }
                }

                let admin_role = RoleId::new(self.config.admin_role_id.parse().unwrap_or(0));

                let overwrites = vec![
                    PermissionOverwrite {
                        allow: Permissions::empty(),
                        deny: Permissions::VIEW_CHANNEL,
                        kind: PermissionOverwriteType::Role(guild_id.everyone_role()),
                    },
                    PermissionOverwrite {
                        allow: Permissions::VIEW_CHANNEL | Permissions::SEND_MESSAGES,
                        deny: Permissions::empty(),
                        kind: PermissionOverwriteType::Member(member.user.id),
                    },
                    PermissionOverwrite {
                        allow: Permissions::VIEW_CHANNEL | Permissions::SEND_MESSAGES,
                        deny: Permissions::empty(),
                        kind: PermissionOverwriteType::Role(admin_role),
                    },
                ];

                let builder = CreateChannel::new(&channel_name)
                    .kind(ChannelType::Text)
                    .permissions(overwrites);

                match guild_id.create_channel(&ctx.http, builder).await {
                    Ok(new_ch) => {
                        if let Ok(mut activity) = self.ticket_activity.lock() {
                            activity.insert(new_ch.id, Instant::now());
                        }
                        let close_row = CreateActionRow::Buttons(vec![
                            CreateButton::new(admin_chat::CLOSE_TICKET_BUTTON_ID)
                                .label(admin_chat::CLOSE_TICKET_BUTTON_LABEL)
                                .style(ButtonStyle::Danger)
                                .emoji('🔒'),
                        ]);

                        let _ = new_ch.send_message(&ctx.http, CreateMessage::new()
                            .content(format!("Halo <@{}>! Silakan sampaikan keluhan atau pertanyaanmu di sini. Admin akan segera membantumu.", member.user.id))
                            .components(vec![close_row])
                        ).await;

                        let _ = component.create_response(&ctx.http, CreateInteractionResponse::Message(
                            CreateInteractionResponseMessage::new().content(format!("✅ Tiket berhasil dibuat! Silakan ke <#{}>", new_ch.id)).ephemeral(true)
                        )).await;
                    }
                    Err(err) => {
                        let _ = component.create_response(&ctx.http, CreateInteractionResponse::Message(
                            CreateInteractionResponseMessage::new().content(format!("❌ Gagal membuat tiket: {err}")).ephemeral(true)
                        )).await;
                    }
                }
            }

            "tutup_tiket" => {
                let _ = component.create_response(&ctx.http, CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new().content("Tiket akan ditutup dan dihapus dalam 5 detik... ")
                )).await;

                let channel_id = component.channel_id;
                let http = ctx.http.clone();
                if let Ok(mut activity) = self.ticket_activity.lock() {
                    activity.remove(&channel_id);
                }

                tokio::spawn(async move {
                    tokio::time::sleep(Duration::from_secs(5)).await;
                    let _ = channel_id.delete(&http).await;
                });
            }

            custom_id if custom_id.starts_with("hapus_ch:") => {
                let token = custom_id.trim_start_matches("hapus_ch:");
                let caller_id = match &component.member {
                    Some(m) => m.user.id,
                    None => component.user.id,
                };

                let is_valid_admin = {
                    let pending = match self.pending_channel_deletions.lock() {
                        Ok(p) => p,
                        Err(_) => return,
                    };
                    pending.get(token).map(|(admin_id, _, _)| *admin_id == caller_id)
                };

                match is_valid_admin {
                    Some(true) => {
                        let modal = CreateModal::new(
                            format!("modal_hapus_ch:{token}"),
                            "Konfirmasi Hapus Channel",
                        )
                        .components(vec![CreateActionRow::InputText(
                            CreateInputText::new(
                                InputTextStyle::Short,
                                "Ketik 'HAPUS' untuk konfirmasi:",
                                "input_konfirmasi",
                            )
                            .placeholder("HAPUS")
                            .min_length(5)
                            .max_length(5)
                            .required(true),
                        )]);

                        let _ = component
                            .create_response(&ctx.http, CreateInteractionResponse::Modal(modal))
                            .await;
                    }
                    Some(false) => {
                        let _ = component
                            .create_response(
                                &ctx.http,
                                CreateInteractionResponse::Message(
                                    CreateInteractionResponseMessage::new()
                                        .content("❌ Hanya Admin yang menjalankan perintah ini yang boleh mengonfirmasi.")
                                        .ephemeral(true),
                                ),
                            )
                            .await;
                    }
                    None => {
                        let _ = component
                            .create_response(
                                &ctx.http,
                                CreateInteractionResponse::Message(
                                    CreateInteractionResponseMessage::new()
                                        .content("❌ Konfirmasi penghapusan ini sudah kedaluwarsa atau sudah diproses.")
                                        .ephemeral(true),
                                ),
                            )
                            .await;
                    }
                }
            }

            custom_id if custom_id.starts_with("batal_hapus_ch:") => {
                let token = custom_id.trim_start_matches("batal_hapus_ch:");
                let caller_id = match &component.member {
                    Some(m) => m.user.id,
                    None => component.user.id,
                };

                let target_data = {
                    let mut pending = match self.pending_channel_deletions.lock() {
                        Ok(p) => p,
                        Err(_) => return,
                    };
                    pending.remove(token)
                };

                if let Some((admin_id, channel_ids, _)) = target_data {
                    if caller_id != admin_id {
                        if let Ok(mut pending) = self.pending_channel_deletions.lock() {
                            pending.insert(token.to_string(), (admin_id, channel_ids, Instant::now()));
                        }
                        let _ = component.create_response(&ctx.http, CreateInteractionResponse::Message(
                            CreateInteractionResponseMessage::new()
                                .content("❌ Hanya Admin yang menjalankan perintah ini yang boleh membatalkan.")
                                .ephemeral(true)
                        )).await;
                        return;
                    }
                }

                let _ = component.create_response(&ctx.http, CreateInteractionResponse::UpdateMessage(
                    CreateInteractionResponseMessage::new()
                        .content("✅ Penghapusan channel telah dibatalkan. Semua channel aman!")
                        .components(vec![])
                )).await;
            }

            _ => {}
        }
    }

    async fn handle_modal_interaction(&self, ctx: &Context, modal: ModalInteraction) {
        if modal.data.custom_id.starts_with("modal_hapus_ch:") {
            let token = modal.data.custom_id.trim_start_matches("modal_hapus_ch:");
            let caller_id = match &modal.member {
                Some(m) => m.user.id,
                None => modal.user.id,
            };

            let mut input_text = String::new();
            for row in &modal.data.components {
                for comp in &row.components {
                    if let ActionRowComponent::InputText(text) = comp {
                        if text.custom_id == "input_konfirmasi" {
                            if let Some(val) = &text.value {
                                input_text = val.trim().to_string();
                            }
                        }
                    }
                }
            }

            if input_text != "HAPUS" {
                let _ = modal.create_response(&ctx.http, CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .content(format!("❌ Teks konfirmasi salah (kamu mengetik: `{input_text}`). Harus mengetik persis: `HAPUS`. Penghapusan dibatalkan demi keamanan!"))
                        .ephemeral(true)
                )).await;
                return;
            }

            let target_data = {
                let mut pending = match self.pending_channel_deletions.lock() {
                    Ok(p) => p,
                    Err(_) => return,
                };
                pending.remove(token)
            };

            let (admin_id, channel_ids, _) = match target_data {
                Some(data) => data,
                None => {
                    let _ = modal.create_response(&ctx.http, CreateInteractionResponse::Message(
                        CreateInteractionResponseMessage::new()
                            .content("❌ Sesi konfirmasi ini sudah kedaluwarsa atau sudah diproses.")
                            .ephemeral(true)
                    )).await;
                    return;
                }
            };

            if caller_id != admin_id {
                let _ = modal.create_response(&ctx.http, CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .content("❌ Hanya Admin yang menjalankan perintah ini yang boleh mengonfirmasi.")
                        .ephemeral(true)
                )).await;
                return;
            }

            let channels = channel_ids
                .iter()
                .map(|channel_id| format!("<#{}>", channel_id))
                .collect::<Vec<_>>()
                .join(", ");

            let notice = format!("🚨 Konfirmasi kata sandi diterima! Channel berikut akan dihapus dalam 3 detik... Bye bye!\n{channels}");
            let _ = modal.create_response(&ctx.http, CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .content(notice)
                    .ephemeral(true)
            )).await;

            let http = ctx.http.clone();
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_secs(3)).await;
                for channel_id in channel_ids {
                    let _ = channel_id.delete(&http).await;
                }
            });
        }
    }
}

fn is_admin_besar(member: &Member, config: &Config) -> bool {
    let admin_role_id = RoleId::new(config.admin_role_id.parse().unwrap_or(0));
    member.roles.contains(&admin_role_id)
}

fn has_admin_access(member: &Member, config: &Config) -> bool {
    if is_admin_besar(member, config) {
        return true;
    }
    let magang_role_id = RoleId::new(config.magang_role_id.parse().unwrap_or(0));
    member.roles.contains(&magang_role_id)
}

fn is_bot_target(member: &Member, config: &Config) -> bool {
    if member.user.bot {
        return true;
    }
    let bot_role_id = RoleId::new(config.bot_member_role_id.parse().unwrap_or(0));
    member.roles.contains(&bot_role_id)
}

async fn log_magang_action(http: &Http, config: &Config, user_id: UserId, channel_id: ChannelId, action: &str) {
    if let Ok(log_ch) = config.channel_log_admin.parse::<u64>() {
        let embed = CreateEmbed::new()
            .title("🕵️‍♂️ Log Aktivitas Admin Magang")
            .color(0x9B59B6)
            .field("Pelaku", format!("<@{user_id}>"), true)
            .field("Channel", format!("<#{channel_id}>"), true)
            .field("Aktivitas", format!("Menggunakan command: `{action}`"), false)
            .timestamp(Timestamp::now());

        let _ = ChannelId::new(log_ch).send_message(http, CreateMessage::new().embed(embed)).await;
    }
}

async fn send_toxic_admin_log(http: &Http, config: &Config, user_id: UserId, channel_id: ChannelId, content: &str) {
    if let Ok(log_ch) = config.channel_log_admin.parse::<u64>() {
        let truncated = if content.len() > 950 { &content[..950] } else { content };
        let embed = CreateEmbed::new()
            .title("🚨 Laporan Perilaku Buruk")
            .color(0xED4245)
            .field("Pelaku", format!("<@{user_id}>"), true)
            .field("Channel", format!("<#{channel_id}>"), true)
            .field("Isi Pesan", format!("```{truncated}```"), false)
            .footer(CreateEmbedFooter::new(format!("ID User: {user_id}")));

        let _ = ChannelId::new(log_ch).send_message(http, CreateMessage::new().embed(embed)).await;
    }
}

async fn send_soundboard_admin_log(
    http: &Http,
    config: &Config,
    channel_id: ChannelId,
    user_id: UserId,
) {
    if let Ok(log_ch) = config.channel_log_admin.parse::<u64>() {
        let embed = CreateEmbed::new()
            .title("🚨 Laporan Spam Soundboard")
            .color(0xE67E22)
            .field("Pelaku", format!("<@{user_id}>"), true)
            .field("Voice Channel", format!("<#{channel_id}>"), true)
            .field("Hukuman", "Timeout 1 menit, poin dikurangi 2", false)
            .footer(CreateEmbedFooter::new(format!("ID User: {user_id}")))
            .timestamp(Timestamp::now());

        let _ = ChannelId::new(log_ch).send_message(http, CreateMessage::new().embed(embed)).await;
    }
}

async fn send_spam_admin_log(
    http: &Http,
    config: &Config,
    user_id: UserId,
    channel_id: ChannelId,
    spam_type: &str,
    timeout_secs: u64,
    point_penalty: i64,
) {
    if let Ok(log_ch) = config.channel_log_admin.parse::<u64>() {
        let embed = CreateEmbed::new()
            .title("🚨 Laporan Spam Chat")
            .color(0xE67E22)
            .field("Pelaku", format!("<@{user_id}>"), true)
            .field("Channel", format!("<#{channel_id}>"), true)
            .field("Jenis Spam", spam_type, false)
            .field("Hukuman", format!("Timeout {timeout_secs} detik, poin dikurangi {point_penalty}"), false)
            .footer(CreateEmbedFooter::new(format!("ID User: {user_id}")))
            .timestamp(Timestamp::now());

        let _ = ChannelId::new(log_ch).send_message(http, CreateMessage::new().embed(embed)).await;
    }
}

fn get_rules_embed() -> CreateEmbed {
    let divider = "\n──────────────────────────────────────\n\u{200b}";
    CreateEmbed::new()
        .title("📜 PERATURAN RESMI SERVER GACOR")
        .description(format!("-# *Member hanya dapat memanggil aturan 1 kali setiap 1 menit.*\nHarap dibaca dan dipatuhi demi kenyamanan kita bersama di tongkrongan ini!{divider}"))
        .color(0xF1C40F)
        .field(
            "📃 Aturan Utama (General Rules)\n",
            format!("• **Hormati Sesama Member:**\nDilarang keras melakukan perundungan (*bullying*), pelecehan, atau ancaman kepada member lain. Gunakan bahasa yang sopan dan hargai opini orang lain.\n\n• **Dilarang Membahas SARA & Politik:**\nJauhkan server ini dari perdebatan sensitif terkait Suku, Agama, Ras, dan Antargolongan, serta politik praktis yang berpotensi memicu keributan.\n\n• **Dilarang Keras Mengirim Konten NSFW:**\nJangan mengirimkan gambar, video, atau tautan yang mengandung unsur pornografi, kekerasan ekstrem (*gore*), atau konten dewasa lainnya.{divider}"),
            false,
        )
        .field(
            "💬 Aturan Chat & Teks\n",
            format!("• **No Spamming:**\nDilarang mengirim pesan yang sama berulang-ulang, *flood text*, atau *spam mention* (seperti asal tag @everyone atau @here tanpa alasan).\n\n• **Dilarang Promosi Sembarangan (Self-Promo):**\nJangan mempromosikan server Discord lain, jualan, atau link pribadi di sembarang channel. Gunakan channel khusus promosi jika sudah disediakan.{divider}"),
            false,
        )
        .field(
            "🔈 Aturan Voice Channel & Mabar\n",
            format!("• **Jaga Etika Mic (No Mic Spam):**\nDilarang spam soundboard serta berteriak-teriak tidak jelas. Gunakan fitur *Push to Talk* jika background ruangan kamu sedang sangat berisik.\n\n• **Dilarang Toxic Berlebihan:**\nEmosi saat lagi push rank atau geregetan pas mabar itu wajar, tapi jangan sampai melontarkan makian kasar yang menyerang personal ke sesama member.{divider}"),
            false,
        )
        .footer(CreateEmbedFooter::new("Server GaCor - Main Bersih, Nongkrong Asik!"))
}

fn get_string_option<'a>(options: &'a [CommandDataOption], name: &str) -> Option<&'a str> {
    options.iter().find(|o| o.name == name).and_then(|o| o.value.as_str())
}

fn get_int_option(options: &[CommandDataOption], name: &str) -> Option<i64> {
    options.iter().find(|o| o.name == name).and_then(|o| o.value.as_i64())
}

fn get_user_id_option(options: &[CommandDataOption], name: &str) -> Option<UserId> {
    options.iter().find(|o| o.name == name).and_then(|o| match &o.value {
        CommandDataOptionValue::User(user_id) => Some(*user_id),
        _ => None,
    })
}

fn get_role_id_option(options: &[CommandDataOption], name: &str) -> Option<RoleId> {
    options.iter().find(|o| o.name == name).and_then(|o| match &o.value {
        CommandDataOptionValue::Role(role_id) => Some(*role_id),
        _ => None,
    })
}

fn get_channel_id_option(options: &[CommandDataOption], name: &str) -> Option<ChannelId> {
    options.iter().find(|o| o.name == name).and_then(|o| match &o.value {
        CommandDataOptionValue::Channel(channel_id) => Some(*channel_id),
        _ => None,
    })
}

fn find_logo_path(file_name: &str) -> Option<std::path::PathBuf> {
    let current_path = std::path::PathBuf::from(file_name);
    if current_path.is_file() {
        return Some(current_path);
    }

    let executable_path = std::env::current_exe().ok()?;
    let executable_directory = executable_path.parent()?;
    let bundled_path = executable_directory.join(file_name);

    bundled_path.is_file().then_some(bundled_path)
}
