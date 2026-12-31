//! Alimentation de l'ordinateur.

/// Vrai si l'ordinateur tourne sur sa batterie. Faux dans le doute.
#[cfg(target_os = "linux")]
pub fn on_battery() -> bool {
    use std::fs;
    let Ok(dir) = fs::read_dir("/sys/class/power_supply") else {
        return false;
    };
    let read = |p: std::path::PathBuf| fs::read_to_string(p).unwrap_or_default();
    let (mut plugged, mut discharging) = (false, false);
    for d in dir.flatten().map(|d| d.path()) {
        match read(d.join("type")).trim() {
            "Mains" | "USB" => plugged |= read(d.join("online")).trim() == "1",
            // Une souris sans fil a aussi une batterie, dite « Device ».
            "Battery" if read(d.join("scope")).trim() != "Device" => {
                discharging |= read(d.join("status")).trim() == "Discharging";
            }
            _ => {}
        }
    }
    discharging && !plugged
}

#[cfg(target_os = "macos")]
pub fn on_battery() -> bool {
    std::process::Command::new("/usr/bin/pmset")
        .args(["-g", "batt"])
        .output()
        .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains("'Battery Power'"))
}

#[cfg(windows)]
pub fn on_battery() -> bool {
    backupme_account::on_battery()
}
