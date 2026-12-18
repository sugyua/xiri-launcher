//! Whether the OS asks for fewer animations: Windows' "Animation effects" switched off, macOS'
//! "Reduce motion", a Linux or BSD desktop's animations setting. The UI asks about once a second
//! while it draws (`Host::reduce_motion`), so a change shows without a restart.

/// Does the OS ask for fewer animations? Animations stay on where it can't be told.
#[cfg(windows)]
pub fn reduced() -> bool {
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Control Panel\Desktop")
        .and_then(|desktop| desktop.get_raw_value("UserPreferencesMask"))
        .is_ok_and(|mask| animations_off(&mask.bytes))
}

/// Windows keeps `SPI_GETCLIENTAREAANIMATION` (the switch in Settings, and what browsers follow
/// for `prefers-reduced-motion`) as bit 33 of `UserPreferencesMask`. Reading the registry stands
/// in for `SystemParametersInfoW`, which needs `unsafe`. A mask too short for the bit says nothing.
#[cfg(any(windows, test))]
fn animations_off(mask: &[u8]) -> bool {
    mask.get(4).is_some_and(|byte| byte & 0b10 == 0)
}

/// Does the OS ask for fewer animations?
#[cfg(target_os = "macos")]
pub fn reduced() -> bool {
    objc2_app_kit::NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

/// Does the desktop ask for fewer animations? What its settings portal last said: the first call
/// starts a thread that asks it and then follows its changes, as an answer over D-Bus can take a
/// while and the UI must not wait for one. Animations stay on until it has answered, and where
/// there is no portal.
#[cfg(all(unix, not(target_os = "macos")))]
pub fn reduced() -> bool {
    use std::sync::Once;
    use std::sync::atomic::Ordering;
    static WATCH: Once = Once::new();
    WATCH.call_once(|| {
        std::thread::spawn(|| {
            if let Err(e) = portal::watch() {
                log::debug!("the desktop's animation setting can't be read: {e}");
            }
        });
    });
    portal::REDUCED.load(Ordering::Relaxed)
}

/// The XDG desktop portal's settings, which a sandboxed Flatpak can read as well.
#[cfg(all(unix, not(target_os = "macos")))]
mod portal {
    use std::sync::atomic::{AtomicBool, Ordering};

    use super::{PortalSetting, portal_wants_reduced};

    use zbus::blocking::{Connection, Proxy};
    use zbus::zvariant::{OwnedValue, Value};

    pub static REDUCED: AtomicBool = AtomicBool::new(false);

    /// Keeps [`REDUCED`] to what the portal says, for as long as the session bus is there.
    pub fn watch() -> zbus::Result<()> {
        let bus = Connection::session()?;
        let settings = Proxy::new(&bus, "org.freedesktop.portal.Desktop", "/org/freedesktop/portal/desktop", "org.freedesktop.portal.Settings")?;
        let changes = settings.receive_signal("SettingChanged")?;
        REDUCED.store(reduced(&settings), Ordering::Relaxed);
        for _ in changes {
            REDUCED.store(reduced(&settings), Ordering::Relaxed);
        }
        Ok(())
    }

    fn reduced(settings: &Proxy<'_>) -> bool {
        let read = |namespace: &str, key: &str| {
            // `ReadOne` is the newer call; older portals only have `Read`.
            ["ReadOne", "Read"].iter().find_map(|method| settings.call::<_, _, OwnedValue>(*method, &(namespace, key)).ok())
        };
        fn setting(value: &Option<OwnedValue>) -> Option<PortalSetting<'_>> {
            value.as_ref().map(|value| match plain(value) {
                Value::U32(n) => PortalSetting::U32(*n),
                Value::Bool(b) => PortalSetting::Bool(*b),
                Value::Str(s) => PortalSetting::Str(s.as_str()),
                Value::F64(f) => PortalSetting::F64(*f),
                _ => PortalSetting::Other,
            })
        }
        let reduced_motion = read("org.freedesktop.appearance", "reduced-motion");
        let enable_animations = read("org.gnome.desktop.interface", "enable-animations");
        let kde_factor = read("org.kde.kdeglobals.KDE", "AnimationDurationFactor");
        portal_wants_reduced(setting(&reduced_motion), setting(&enable_animations), setting(&kde_factor))
    }

    /// The value inside the variants the portal wraps it in (`Read` wraps it twice).
    fn plain<'v>(value: &'v Value<'v>) -> &'v Value<'v> {
        match value {
            Value::Value(inner) => plain(inner),
            other => other,
        }
    }
}

/// One animation setting as the portal reported it, unwrapped from the variants it arrives in.
/// Kept apart from the D-Bus types so the decision below can be tested on any platform: the
/// test suite runs on Windows, where there is no portal.
#[cfg(any(all(unix, not(target_os = "macos")), test))]
#[derive(Clone, Copy)]
enum PortalSetting<'a> {
    U32(u32),
    Bool(bool),
    Str(&'a str),
    F64(f64),
    Other,
}

/// Any one of the settings desktops keep this in asking for fewer animations is enough: the
/// portal's own `reduced-motion`, GNOME's `enable-animations` (which desktops built on GTK
/// share), and KDE's animation speed, where 0 is "instant". A setting that is missing, or that
/// arrives in a shape its desktop never sends, says nothing and leaves animations on.
#[cfg(any(all(unix, not(target_os = "macos")), test))]
fn portal_wants_reduced(
    reduced_motion: Option<PortalSetting<'_>>,
    enable_animations: Option<PortalSetting<'_>>,
    kde_factor: Option<PortalSetting<'_>>,
) -> bool {
    matches!(reduced_motion, Some(PortalSetting::U32(1)))
        || matches!(enable_animations, Some(PortalSetting::Bool(false)))
        || match kde_factor {
            Some(PortalSetting::Str(factor)) => factor.trim().parse::<f64>().is_ok_and(|f| f == 0.0),
            Some(PortalSetting::F64(factor)) => factor == 0.0,
            _ => false,
        }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_animation_setting_is_bit_33_of_the_mask() {
        // Windows' default mask, then one from a machine with "Animation effects" switched off.
        assert!(!animations_off(&[0x9E, 0x1E, 0x07, 0x80, 0x12, 0x00, 0x00, 0x00]));
        assert!(animations_off(&[0x90, 0x12, 0x03, 0x80, 0x10, 0x00, 0x00, 0x00]));
    }

    #[test]
    fn a_short_mask_leaves_animations_on() {
        assert!(!animations_off(&[]));
        assert!(!animations_off(&[0x90, 0x12, 0x03, 0x80]));
    }

    #[test]
    fn only_bit_33_of_the_mask_matters() {
        // Every other bit set, in this byte and the ones before it: bit 33 alone decides.
        assert!(!animations_off(&[0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF]));
        assert!(animations_off(&[0xFF, 0xFF, 0xFF, 0xFF, 0b1111_1101, 0xFF, 0xFF, 0xFF]));
        // And with every other bit clear, the same.
        assert!(!animations_off(&[0, 0, 0, 0, 0b10, 0, 0, 0]));
        assert!(animations_off(&[0, 0, 0, 0, 0, 0, 0, 0]));
    }

    #[test]
    fn a_mask_just_long_enough_or_longer_than_usual_reads_the_same() {
        // Five bytes is exactly enough to hold bit 33.
        assert!(!animations_off(&[0x9E, 0x1E, 0x07, 0x80, 0x12]));
        assert!(animations_off(&[0x90, 0x12, 0x03, 0x80, 0x10]));
        // Bytes past the usual eight change nothing, whatever they hold.
        assert!(!animations_off(&[0x9E, 0x1E, 0x07, 0x80, 0x12, 0x00, 0x00, 0x00, 0x00, 0x00]));
        assert!(animations_off(&[0x90, 0x12, 0x03, 0x80, 0x10, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF]));
    }

    #[test]
    fn portal_reduced_motion_is_exactly_one() {
        assert!(portal_wants_reduced(Some(PortalSetting::U32(1)), None, None));
        // 0 is "no preference"; anything else, or another shape entirely, says nothing.
        for setting in [PortalSetting::U32(0), PortalSetting::U32(2), PortalSetting::Bool(true), PortalSetting::Str("1"), PortalSetting::Other] {
            assert!(!portal_wants_reduced(Some(setting), None, None));
        }
        assert!(!portal_wants_reduced(None, None, None));
    }

    #[test]
    fn gnome_animations_switched_off_asks_for_less() {
        assert!(portal_wants_reduced(None, Some(PortalSetting::Bool(false)), None));
        for setting in [PortalSetting::Bool(true), PortalSetting::U32(0), PortalSetting::Str("false"), PortalSetting::Other] {
            assert!(!portal_wants_reduced(None, Some(setting), None));
        }
    }

    #[test]
    fn kde_animation_speed_of_zero_is_instant() {
        for setting in
            [PortalSetting::Str("0"), PortalSetting::Str(" 0.0 "), PortalSetting::Str("-0"), PortalSetting::F64(0.0), PortalSetting::F64(-0.0)]
        {
            assert!(portal_wants_reduced(None, None, Some(setting)));
        }
        // A speed above zero, text that is not a number, and shapes KDE never sends say nothing.
        for setting in [
            PortalSetting::Str("1"),
            PortalSetting::Str("0,5"),
            PortalSetting::Str(""),
            PortalSetting::Str("instant"),
            PortalSetting::Str("NaN"),
            PortalSetting::F64(0.5),
            PortalSetting::F64(f64::NAN),
            PortalSetting::U32(0),
            PortalSetting::Bool(false),
            PortalSetting::Other,
        ] {
            assert!(!portal_wants_reduced(None, None, Some(setting)));
        }
    }

    #[test]
    fn any_one_desktop_asking_is_enough() {
        // The other desktops' settings being absent, on, or unreadable does not veto the one
        // that asks.
        assert!(portal_wants_reduced(Some(PortalSetting::U32(1)), Some(PortalSetting::Bool(true)), Some(PortalSetting::Str("1"))));
        assert!(portal_wants_reduced(Some(PortalSetting::Other), Some(PortalSetting::Bool(false)), None));
        assert!(portal_wants_reduced(None, Some(PortalSetting::Other), Some(PortalSetting::F64(0.0))));
        assert!(!portal_wants_reduced(Some(PortalSetting::U32(0)), Some(PortalSetting::Bool(true)), Some(PortalSetting::Str("1"))));
    }
}
