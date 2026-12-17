# ROZON (Rust Discord Bot)

Bot Discord serbaguna yang ditulis menggunakan **Rust** (`serenity` + `songbird` + `rusqlite`) untuk membantu pengelolaan server Discord—mulai dari sistem poin & karma, moderasi penjara, pengingat deadline, tiket bantuan, undian, hingga penjaga anti-spam di Voice Channel.

---

## Fitur Utama

### 1. Sistem Poin, Karma & Role Otomatis
- Mencatat aktivitas pesan dan poin setiap member di database SQLite (`database.db`).
- Pemetaan tier **Karma Role** otomatis berdasarkan jumlah poin (`>= 100`, `>= 30`, `>= 0`, `>= -50`, `< -50`).
- Mendukung **Role Tingkatan** dan penalti poin otomatis untuk pelanggaran.

### 2. Sistem Tiket Bantuan
- Panel interaktif dengan tombol **Buat Tiket Bantuan** dan **Tutup Tiket** untuk membuat channel tiket privat antara member dan admin.

### 3. Satpam Anti-Spam Voice Channel
- Memanfaatkan `songbird` untuk bergabung ke Voice Channel.
- Memantau spam **Soundboard** (batas maksimal **5 kali dalam 10 detik**). Pelanggar akan terkena timeout selama **60 detik** dan penalti **-2 poin**.
- Otomatis keluar dari Voice Channel jika channel kosong selama **150 detik**.

### 4. Moderasi & Manajemen Server
- **Penjara Member**: Mengurung member dengan durasi fleksibel (`menit`/`m`, `jam`/`h`, `hari`/`d`, atau `permanen`/`infinite`), menyimpan role sebelumnya, dan memulihkannya saat dibebaskan.
- **Filter Teks**: Deteksi kata terlarang, sapaan, pamit, serta pemicu perintah teks (`ping`, `login`, `rules`).
- **Pembersihan Chat & Channel**: Hapus pesan massal (1–100 pesan terbaru/terlama) dan hapus banyak channel sekaligus.

### 5. Utilitas & Produktivitas
- **Pengingat / Deadline**: Simpan, lihat, dan hapus jadwal tugas (privat maupun publik).
- **Undian**: Acak urutan peserta undian secara bertahap (minimal 2 peserta dengan `@mention`).

---

## Daftar Perintah Slash (`/`)

### Member
| Perintah | Deskripsi |
| :--- | :--- |
| `/poin` | Cek statistik poin (`cek`) atau lihat peringkat teratas (`top`). |
| `/info_bot` | Menampilkan panduan lengkap dan daftar fitur bot. |
| `/pengingat` | Melihat jadwal atau deadline tugas secara privat. |
| `/undian` | Mengacak urutan peserta undian (minimal 2 peserta). |

### Admin Magang
| Perintah | Deskripsi |
| :--- | :--- |
| `/admin_chat` | Setup panel tiket (`setup_tiket`), cetak teks ANSI (`printer`), serta panggil/usir satpam voice (`panggil_satpam`, `usir_satpam`). |
| `/pengingat` | Menambah, menghapus, dan menampilkan jadwal secara publik. |
| `/bersihkan` | Menghapus 1–100 pesan secara massal (`terbaru` / `terlama`). |
| `/penjara` | Memenjarakan member (`penjara`), membebaskan (`bebaskan`), dan melihat daftar tahanan (`daftar`). |

### Admin Besar
| Perintah | Deskripsi |
| :--- | :--- |
| `/admin_poin` | Memberi (`beri`) atau mengurangi (`kurangi`) poin hingga 10 member sekaligus. |
| `/akses_bot` | Memberi (`beri`), mencabut (`cabut`), atau melihat (`list`) hak akses Admin Magang. |
| `/admin_role` | Menambah (`tambah`), mencabut (`cabut`), atau melihat (`lihat`) role member secara manual. |
| `/hapus_channel` | Menghapus hingga 10 channel sekaligus. |

---

## Teknologi yang Digunakan

- **[Rust](https://www.rust-lang.org/)** (Edition 2021)
- **[Serenity](https://crates.io/crates/serenity)** (`0.12`) — Discord API client & gateway
- **[Songbird](https://crates.io/crates/songbird)** (`0.6.1`) — Voice channel driver & event handler
- **[Rusqlite](https://crates.io/crates/rusqlite)** (`0.32`, bundled) — Database SQLite lokal dengan mode WAL
- **[Tokio](https://crates.io/crates/tokio)** (`1`) — Async runtime
- **[Dotenvy](https://crates.io/crates/dotenvy)** (`0.15`) — Loader file `.env`

---

## Struktur Proyek

```text
ROZON.Rust/
├── src/
│   ├── main.rs                 # Entry point aplikasi
│   ├── bot.rs                  # Handler utama Discord & registrasi slash command
│   ├── config.rs               # Konfigurasi ID server, channel, role, dan filter kata
│   ├── database.rs             # Koneksi SQLite & inisialisasi skema tabel
│   ├── commands/               # Definisi & helper slash command
│   ├── events/                 # Handler event (interaction, member, message, voice)
│   ├── models/                 # Struct model data (User, Reminder, Prisoner)
│   ├── repositories/           # Layer akses database (SQLite queries)
│   └── services/               # Logika bisnis (poin, role, anti-spam, filter, tiket, pengingat)
├── Cargo.toml                  # Manifest dependensi Rust
├── database.db                 # File database SQLite (otomatis dibuat saat dijalankan)
└── .env                        # Variabel lingkungan (DISCORD_TOKEN)
```

---

## Instalasi & Menjalankan Bot

### 1. Prasyarat
- **Rust & Cargo** (versi terbaru, install via [rustup](https://rustup.rs/))
- Token Bot Discord dari [Discord Developer Portal](https://discord.com/developers/applications)
  - Aktifkan **Privileged Gateway Intents** (Server Members Intent & Message Content Intent) pada pengaturan bot Discord Anda.

### 2. Konfigurasi `.env`
Buat file `.env` di root proyek dan isi token bot Discord Anda:

```env
DISCORD_TOKEN=masukkan_token_bot_discord_anda_di_sini
```

### 3. Konfigurasi ID Server, Channel, dan Role
Buka [`src/config.rs`](src/config.rs) dan sesuaikan nilai konfigurasi sesuai server Discord Anda:
- `guild_id`
- `channel_chat_lobby`, `channel_log_admin`, `channel_pengumuman`, `channel_admin`, `channel_chat_diskusi`
- `admin_role_id`, `magang_role_id`, `stage_show_role_id`, `member_role_id`, `bot_member_role_id`, `criminal_role_id`
- `ROLE_TINGKATAN_IDS`, `KARMA_ROLE_IDS`, serta daftar `KATA_BURUK` jika diperlukan.

### 4. Build & Jalankan
Jalankan perintah berikut di terminal dari direktori root proyek:

```bash
# Mode development
cargo run

# Atau build rilis untuk performa optimal
cargo build --release
./target/release/rozom
```

Database `database.db` beserta tabel `users`, `deadlines`, dan `penjara` akan otomatis dibuat saat pertama kali bot dijalankan.
