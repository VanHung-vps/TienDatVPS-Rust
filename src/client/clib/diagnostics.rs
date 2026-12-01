use std::fmt;

#[cfg(not(test))]
pub(crate) fn record(event: fmt::Arguments<'_>) {
    use std::fs::{self, OpenOptions};
    use std::io::Write;

    let dir = super::rms::local_rms_dir();
    if fs::create_dir_all(&dir).is_err() {
        return;
    }
    if let Ok(mut log) = OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("knight-diagnostics.log"))
    {
        let time = super::m_system::current_time_millis();
        let pid = std::process::id();
        let line = format!("{time} pid={pid} {event}\n");
        let _ = log.write_all(line.as_bytes());
    }
}

#[cfg(test)]
pub(crate) fn record(_: fmt::Arguments<'_>) {}
