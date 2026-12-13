//! Hands-on checks: the user looks, listens and presses, and tells the app what they saw.
//! The app does the measuring where it can (keys pressed, sound level, drives plugged in).

use crate::model::{CheckResult, Mode, Status};

pub const CATEGORY: &str = "Hands-on";

/// (id, title, what a problem means, what to do about it)
const CHECKS: &[(&str, &str, &str, &str)] = &[
    ("test-screen", "Screen: dead pixels and backlight",
     "dots that stay one colour, or bright patches at the edges",
     "Dead pixels and backlight bleed do not go away. A new laptop can usually be returned for this; on a used one, a screen replacement is expensive, so negotiate."),
    ("test-keyboard", "Keyboard",
     "keys that do not respond",
     "Check the keys again with a text editor. A replacement keyboard costs money and labour: factor it into the price, or return a new laptop."),
    ("test-speakers", "Speakers",
     "a speaker that is silent or crackles",
     "Make sure the volume is up and no headphones are connected, then try again. A failed speaker needs repair."),
    ("test-mic", "Microphone",
     "the microphone did not pick up sound",
     "Check that the microphone is not muted (some laptops have a mute key), then try again. Otherwise video calls will need a headset."),
    ("test-camera", "Camera",
     "no picture, or a blurry, dark or discoloured picture",
     "Check for a privacy shutter or camera key, then try again. Otherwise video calls will need an external webcam."),
    ("test-usb", "USB ports",
     "a USB port that did not detect the drive",
     "Try the port again with another device. A dead port often means a damaged board: be careful with this laptop."),
];

pub fn placeholders() -> Vec<CheckResult> {
    CHECKS
        .iter()
        .map(|(id, title, _, _)| CheckResult {
            id: (*id).into(),
            category: CATEGORY.into(),
            title: (*title).into(),
            status: Status::NotTested,
            value: "Not run yet".into(),
            detail: "Open Tests and run this hands-on check. It takes under a minute.".into(),
            recommendation: None,
            source: "Your check in TrueSpecyLap".into(),
        })
        .collect()
}

/// "ok", "problem" or "missing" (no camera or microphone found).
pub fn result(id: &str, outcome: &str, note: &str, mode: Mode) -> Result<CheckResult, String> {
    let (_, title, problem, advice) = CHECKS
        .iter()
        .find(|c| c.0 == id)
        .ok_or_else(|| format!("Unknown check: {id}"))?;
    let note = note.trim();
    let mut c = CheckResult {
        id: id.into(),
        category: CATEGORY.into(),
        title: (*title).into(),
        status: Status::Pass,
        value: String::new(),
        detail: String::new(),
        recommendation: None,
        source: "Your check in TrueSpecyLap".into(),
    };
    match outcome {
        "ok" => {
            c.value = "Works".into();
            c.detail = if note.is_empty() { "You checked this and found no problem.".into() } else { format!("You checked this and found no problem. {note}") };
        }
        "problem" => {
            // A fault on a new laptop is a reason to return it; on a used one, to negotiate.
            c.status = if mode == Mode::New { Status::Fail } else { Status::Warning };
            c.value = "Problem found".into();
            c.detail = format!("You reported {problem}.{}", if note.is_empty() { String::new() } else { format!(" {note}") });
            c.recommendation = Some((*advice).into());
        }
        "missing" => {
            c.status = Status::Info;
            c.value = "Not found".into();
            c.detail = format!("Windows did not find a {}. Some laptops do not have one: check that the listing matches.", if id == "test-camera" { "camera" } else { "microphone" });
        }
        other => return Err(format!("Unknown outcome: {other}")),
    }
    Ok(c)
}

/// Drive letters of drives Windows can see right now (for the USB port check).
pub fn drive_letters() -> Vec<String> {
    use windows_sys::Win32::Storage::FileSystem::GetLogicalDrives;
    let mask = unsafe { GetLogicalDrives() };
    (0..26u8).filter(|i| mask & (1 << i) != 0).map(|i| format!("{}:", (b'A' + i) as char)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_problem_fails_a_new_laptop_but_warns_on_a_used_one() {
        assert_eq!(result("test-keyboard", "problem", "", Mode::New).unwrap().status, Status::Fail);
        assert_eq!(result("test-keyboard", "problem", "", Mode::Used).unwrap().status, Status::Warning);
        assert_eq!(result("test-screen", "ok", "", Mode::New).unwrap().status, Status::Pass);
        assert_eq!(result("test-camera", "missing", "", Mode::New).unwrap().status, Status::Info);
        assert!(result("test-nope", "ok", "", Mode::New).is_err());
    }

    #[test]
    fn every_check_has_a_placeholder() {
        assert_eq!(placeholders().len(), CHECKS.len());
        assert!(drive_letters().contains(&"C:".to_string()));
    }
}
