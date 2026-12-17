use crate::models::reminder::Reminder;
use crate::repositories::reminder_repository::ReminderRepository;
use std::future::Future;
use std::time::Duration;

pub struct ReminderService;

pub struct ReminderScheduler;

impl ReminderScheduler {
    pub const CHECK_INTERVAL: Duration = Duration::from_secs(60);

    pub async fn wait_for_next_check() {
        tokio::time::sleep(Self::CHECK_INTERVAL).await;
    }

    pub async fn run<F, Fut>(mut check: F)
    where
        F: FnMut() -> Fut,
        Fut: Future<Output = ()>,
    {
        loop {
            Self::wait_for_next_check().await;
            check().await;
        }
    }

    pub fn process_due<F>(
        repository: &ReminderRepository<'_>,
        scheduled_at: &str,
        mut process: F,
    ) -> rusqlite::Result<usize>
    where
        F: FnMut(&Reminder) -> bool,
    {
        let reminders = repository.list_due(scheduled_at)?;
        let mut processed = 0;

        for reminder in reminders {
            if process(&reminder) && repository.delete(reminder.id)? {
                processed += 1;
            }
        }

        Ok(processed)
    }
}

impl ReminderService {
    pub fn build(
        user_id: &str,
        channel_id: &str,
        task: &str,
        scheduled_at: &str,
        is_public: bool,
    ) -> Result<Reminder, String> {
        if user_id.is_empty() || channel_id.is_empty() {
            return Err("User dan channel wajib diisi".to_string());
        }

        if task.trim().is_empty() {
            return Err("Nama tugas wajib diisi".to_string());
        }

        if !Self::is_valid_datetime(scheduled_at) {
            return Err("Format waktu harus DD-MM-YYYY HH:MM".to_string());
        }

        Ok(Reminder::new(
            user_id,
            channel_id,
            task.trim(),
            scheduled_at,
            is_public,
        ))
    }

    pub fn is_valid_datetime(value: &str) -> bool {
        let bytes = value.as_bytes();

        if bytes.len() != 16 || bytes[2] != b'-' || bytes[5] != b'-' || bytes[10] != b' ' || bytes[13] != b':' {
            return false;
        }

        if !bytes
            .iter()
            .enumerate()
            .all(|(index, byte)| matches!(index, 2 | 5 | 10 | 13) || byte.is_ascii_digit())
        {
            return false;
        }

        let day = value[0..2].parse::<u32>().ok();
        let month = value[3..5].parse::<u32>().ok();
        let year = value[6..10].parse::<u32>().ok();
        let hour = value[11..13].parse::<u32>().ok();
        let minute = value[14..16].parse::<u32>().ok();

        let (Some(day), Some(month), Some(year), Some(hour), Some(minute)) = (day, month, year, hour, minute) else {
            return false;
        };

        if !(1..=12).contains(&month) || hour > 23 || minute > 59 {
            return false;
        }

        let leap = year % 400 == 0 || (year % 4 == 0 && year % 100 != 0);
        let days_in_month = match month {
            2 if leap => 29,
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        };

        (1..=days_in_month).contains(&day)
    }

    pub fn dmy_to_ymd(dmy: &str) -> Option<String> {
        if !Self::is_valid_datetime(dmy) {
            return None;
        }
        let dd = &dmy[0..2];
        let mm = &dmy[3..5];
        let yyyy = &dmy[6..10];
        let time = &dmy[11..16];
        Some(format!("{yyyy}-{mm}-{dd} {time}"))
    }

    pub fn ymd_to_dmy(ymd: &str) -> String {
        if ymd.len() >= 16 && ymd.as_bytes().get(4) == Some(&b'-') && ymd.as_bytes().get(7) == Some(&b'-') {
            let yyyy = &ymd[0..4];
            let mm = &ymd[5..7];
            let dd = &ymd[8..10];
            let time = &ymd[11..16];
            format!("{dd}-{mm}-{yyyy} {time}")
        } else {
            ymd.to_string()
        }
    }

    pub fn display_datetime(value: &str) -> String {
        if value.len() >= 16
            && value.as_bytes().get(4) == Some(&b'-')
            && value.as_bytes().get(7) == Some(&b'-')
        {
            let year = &value[0..4];
            let month_number = &value[5..7];
            let day = &value[8..10];
            let time = &value[11..16];
            let month = match month_number {
                "01" => "January",
                "02" => "February",
                "03" => "March",
                "04" => "April",
                "05" => "May",
                "06" => "June",
                "07" => "July",
                "08" => "August",
                "09" => "September",
                "10" => "October",
                "11" => "November",
                "12" => "December",
                _ => return value.to_string(),
            };

            return format!("{day} {month} {year} {time}");
        }

        if value.len() < 16 {
            return value.to_string();
        }

        let month = match &value[3..5] {
            "01" => "January",
            "02" => "February",
            "03" => "March",
            "04" => "April",
            "05" => "May",
            "06" => "June",
            "07" => "July",
            "08" => "August",
            "09" => "September",
            "10" => "October",
            "11" => "November",
            "12" => "December",
            _ => return value.to_string(),
        };

        format!("{} {} {}", &value[0..2], month, &value[6..16])
    }

    pub fn display_date(value: &str) -> String {
        Self::display_datetime(value)
            .split_whitespace()
            .take(3)
            .collect::<Vec<_>>()
            .join(" ")
    }
}
