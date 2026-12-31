use directories::ProjectDirs;
use diskglint_engine::{Metric, Options};
use serde::{Deserialize, Serialize};
use std::{fs, io, path::PathBuf, time::Duration};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Preferences {
    pub appearance: Appearance,
    pub metric: Metric,
    pub binary: bool,
    pub exclusions: String,
    pub threads: usize,
    pub map_ratio: f32,
    pub types_ratio: f32,
    pub show_types: bool,
    pub show_map: bool,
    pub map_types: bool,
    pub reduced_motion: bool,
    pub compact: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            appearance: Appearance::System,
            metric: Metric::Logical,
            binary: false,
            exclusions: String::new(),
            threads: 0,
            map_ratio: Self::DEFAULT_MAP_RATIO,
            types_ratio: 0.29,
            show_types: true,
            show_map: true,
            map_types: false,
            reduced_motion: false,
            compact: false,
        }
    }
}

impl Preferences {
    pub const DEFAULT_MAP_RATIO: f32 = 0.444;

    pub fn options(&self) -> Options {
        Options {
            threads: (self.threads != 0).then_some(self.threads),
            patterns: self
                .exclusions
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(str::to_string)
                .collect(),
        }
    }

    fn path() -> io::Result<PathBuf> {
        let project = ProjectDirs::from("ca", "AustinGarrod", "Diskglint")
            .ok_or_else(|| io::Error::other("Could not locate the settings folder."))?;
        Ok(project.config_local_dir().join("preferences.json"))
    }

    pub fn read() -> io::Result<Self> {
        match fs::read(Self::path()?) {
            Ok(bytes) => {
                let mut prefs: Self = serde_json::from_slice(&bytes).map_err(io::Error::other)?;
                prefs.map_ratio = prefs.map_ratio.clamp(0.1, 0.85);
                prefs.types_ratio = prefs.types_ratio.clamp(0.15, 0.6);
                prefs.threads = prefs.threads.min(32);
                Ok(prefs)
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e),
        }
    }

    pub fn write(&self) -> io::Result<()> {
        let path = Self::path()?;
        let parent = path.parent().unwrap();
        fs::create_dir_all(parent)?;
        let mut output = tempfile::NamedTempFile::new_in(parent)?;
        serde_json::to_writer_pretty(output.as_file_mut(), self).map_err(io::Error::other)?;
        output.as_file().sync_all()?;
        output.persist(path)?;
        Ok(())
    }

    pub fn delta(&self, before: u64, after: u64) -> String {
        let sign = match after.cmp(&before) {
            std::cmp::Ordering::Equal => "",
            std::cmp::Ordering::Greater => "+",
            std::cmp::Ordering::Less => "−",
        };
        format!("{sign}{}", self.bytes(after.abs_diff(before)))
    }

    pub fn bytes(&self, value: u64) -> String {
        let (step, labels) = if self.binary {
            (1024., ["B", "KiB", "MiB", "GiB", "TiB", "PiB", "EiB"])
        } else {
            (1000., ["B", "KB", "MB", "GB", "TB", "PB", "EB"])
        };
        let mut scaled = value as f64;
        let mut index = 0;
        while scaled >= step && index < 6 {
            scaled /= step;
            index += 1;
        }
        let suffix = labels[index];
        if index == 0 || scaled >= 100. {
            format!("{scaled:.0} {suffix}")
        } else {
            format!("{scaled:.1} {suffix}")
        }
    }
}

pub fn number(value: impl Into<u64>) -> String {
    let digits = value.into().to_string();
    let mut result = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            result.push(',');
        }
        result.push(c);
    }
    result
}

pub fn percent(share: f64) -> String {
    if share > 0. && share < 0.001 {
        "<0.1%".into()
    } else {
        format!("{:.1}%", 100. * share)
    }
}

/// Integer units keep the clock from rounding up to 60 seconds just
/// before a minute boundary.
pub fn elapsed_time(time: Duration) -> String {
    let seconds = time.as_secs();
    match seconds {
        0..60 => format!("{seconds}.{} s", time.subsec_millis() / 100),
        60..3600 => format!("{}m {:02}s", seconds / 60, seconds % 60),
        _ => format!(
            "{}h {:02}m {:02}s",
            seconds / 3600,
            seconds / 60 % 60,
            seconds % 60
        ),
    }
}

pub fn scan_time(time: Duration) -> String {
    if time.as_secs() == 0 {
        format!("{} ms", time.as_millis())
    } else {
        elapsed_time(time)
    }
}

#[test]
fn scan_times_roll_over_at_minutes_and_hours() {
    let ms = Duration::from_millis;
    assert_eq!(scan_time(ms(48)), "48 ms");
    assert_eq!(elapsed_time(ms(48)), "0.0 s");
    assert_eq!(elapsed_time(ms(59_999)), "59.9 s");
    assert_eq!(scan_time(ms(60_000)), "1m 00s");
    assert_eq!(elapsed_time(ms(3_599_999)), "59m 59s");
    assert_eq!(elapsed_time(ms(3_600_000)), "1h 00m 00s");
    assert_eq!(scan_time(ms(90_125_500)), "25h 02m 05s");
}

#[test]
fn formats_counts_and_sizes_without_wrapping() {
    let mut prefs = Preferences::default();
    assert_eq!(number(u64::MAX), "18,446,744,073,709,551,615");
    assert_eq!(prefs.bytes(1_000_000), "1.0 MB");
    prefs.binary = true;
    assert_eq!(prefs.bytes(1_048_576), "1.0 MiB");
    assert_eq!(prefs.bytes(u64::MAX), "16.0 EiB");
    assert_eq!(percent(0.0003), "<0.1%");
}
