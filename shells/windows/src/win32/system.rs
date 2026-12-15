//! What Windows says about the look: the app theme, the accent color, the
//! "Transparency effects" setting, the message font and the animation setting.
//!
//! The values are read from the registry keys the Settings app writes. Their
//! format is not documented; the documented route is the WinRT `UISettings`
//! class (open question in docs/DECISIONS.md, "Windows shell, left open").
//! Every read has a default, so a missing key never stops the shell.

use std::ffi::c_void;

use windows::{
    Win32::{
        Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME},
        Graphics::Gdi::LOGFONTW,
        System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW},
        UI::{
            HiDpi::{GetDpiForSystem, SystemParametersInfoForDpi},
            WindowsAndMessaging::{
                NONCLIENTMETRICSW, SPI_GETCLIENTAREAANIMATION, SPI_GETNONCLIENTMETRICS,
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
            },
        },
    },
    core::{BOOL, PCWSTR, w},
};

use crate::palette::{Look, Rgb, Theme};

const PERSONALIZE: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
const DWM: PCWSTR = w!("Software\\Microsoft\\Windows\\DWM");
/// The accent when Windows gives none: the default blue of Windows 11.
const FALLBACK_ACCENT: Rgb = Rgb::new(0.0, 0.47, 0.83);

fn dword(key: PCWSTR, name: PCWSTR) -> Option<u32> {
    let mut data: u32 = 0;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: `data` and `size` outlive the call, and `size` is the byte
    // size of `data`.
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key,
            name,
            RRF_RT_REG_DWORD,
            None,
            Some(&mut data as *mut u32 as *mut c_void),
            Some(&mut size),
        )
    };
    r.is_ok().then_some(data)
}

/// The theme, accent and transparency setting now.
pub fn read_look() -> Look {
    let theme = match dword(PERSONALIZE, w!("AppsUseLightTheme")) {
        Some(1) => Theme::Light,
        _ => Theme::Dark,
    };
    // DWM\AccentColor is 0xAABBGGRR; ColorizationColor, 0xAARRGGBB, is the
    // fallback.
    let accent = dword(DWM, w!("AccentColor"))
        .map(Rgb::from_abgr)
        .or_else(|| dword(DWM, w!("ColorizationColor")).map(Rgb::from_argb))
        .unwrap_or(FALLBACK_ACCENT);
    let transparency = dword(PERSONALIZE, w!("EnableTransparency")).is_none_or(|v| v != 0);
    Look {
        theme,
        accent,
        transparency,
    }
}

/// The user's display languages, most preferred first, as BCP 47 tags
/// (`fr-FR`). Empty if Windows does not say.
pub fn user_locales() -> Vec<String> {
    let mut count = 0u32;
    let mut len = 0u32;
    // SAFETY: the first call only asks for the buffer length.
    let sized =
        unsafe { GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, None, &mut len) };
    if sized.is_err() || len == 0 {
        return Vec::new();
    }
    let mut buffer = vec![0u16; len as usize];
    // SAFETY: `buffer` holds `len` units, as the first call asked.
    let read = unsafe {
        GetUserPreferredUILanguages(
            MUI_LANGUAGE_NAME,
            &mut count,
            Some(windows::core::PWSTR(buffer.as_mut_ptr())),
            &mut len,
        )
    };
    if read.is_err() {
        return Vec::new();
    }
    split_languages(&buffer)
}

/// A multi-string: tags each ended by a NUL, the list by an empty one.
fn split_languages(buffer: &[u16]) -> Vec<String> {
    buffer
        .split(|&c| c == 0)
        .take_while(|s| !s.is_empty())
        .map(String::from_utf16_lossy)
        .collect()
}

/// The user turned "Animation effects" off: the shape jumps instead of moving.
pub fn reduced_motion() -> bool {
    let mut on = BOOL(1);
    // SAFETY: the pointer is to a BOOL, which is what this action writes.
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some(&mut on as *mut BOOL as *mut c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    ok.is_ok() && !on.as_bool()
}

/// The font Windows draws its own messages with.
#[derive(Clone, Debug, PartialEq)]
pub struct Font {
    /// The face name, NUL-terminated UTF-16.
    pub face: Vec<u16>,
    /// The size in logical pixels (at 96 dpi).
    pub size: f32,
    pub weight: i32,
}

impl Font {
    fn fallback() -> Self {
        Self {
            face: "Segoe UI\0".encode_utf16().collect(),
            size: 12.0,
            weight: 400,
        }
    }
}

pub fn read_font() -> Font {
    // SAFETY: GetDpiForSystem takes nothing.
    let dpi = unsafe { GetDpiForSystem() };
    let mut m = NONCLIENTMETRICSW {
        cbSize: size_of::<NONCLIENTMETRICSW>() as u32,
        ..Default::default()
    };
    // SAFETY: `m` is a NONCLIENTMETRICSW with its size set, as this action asks.
    let ok = unsafe {
        SystemParametersInfoForDpi(
            SPI_GETNONCLIENTMETRICS.0,
            m.cbSize,
            Some(&mut m as *mut NONCLIENTMETRICSW as *mut c_void),
            0,
            dpi,
        )
    };
    if ok.is_err() || dpi == 0 {
        return Font::fallback();
    }
    font_from(&m.lfMessageFont, dpi)
}

fn font_from(f: &LOGFONTW, dpi: u32) -> Font {
    let n = f
        .lfFaceName
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(f.lfFaceName.len());
    if n == 0 {
        return Font::fallback();
    }
    let mut face = f.lfFaceName[..n].to_vec();
    face.push(0);
    Font {
        face,
        // lfHeight is in pixels at the system dpi, negative for a character height.
        size: f.lfHeight.unsigned_abs() as f32 * 96.0 / dpi as f32,
        weight: f.lfWeight,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reads_never_fail_and_stay_in_range() {
        let look = read_look();
        for c in [look.accent.r, look.accent.g, look.accent.b] {
            assert!((0.0..=1.0).contains(&c));
        }
        let font = read_font();
        assert_eq!(font.face.last(), Some(&0));
        assert!(font.size > 4.0 && font.size < 40.0, "size {}", font.size);
        assert!((100..=900).contains(&font.weight), "weight {}", font.weight);
        let _ = reduced_motion();
    }

    #[test]
    fn the_language_list_splits_on_nuls() {
        let b: Vec<u16> = "fr-FR\0en-US\0\0".encode_utf16().collect();
        assert_eq!(split_languages(&b), ["fr-FR", "en-US"]);
        assert!(split_languages(&[0, 0]).is_empty());
    }

    #[test]
    fn the_user_has_at_least_one_language() {
        assert!(!user_locales().is_empty());
    }

    #[test]
    fn an_empty_face_falls_back_to_segoe_ui() {
        let f = font_from(&LOGFONTW::default(), 96);
        assert_eq!(f, Font::fallback());
    }

    #[test]
    fn the_size_is_given_back_at_96_dpi() {
        let mut lf = LOGFONTW {
            lfHeight: -24,
            lfWeight: 400,
            ..Default::default()
        };
        for (i, c) in "Segoe UI".encode_utf16().enumerate() {
            lf.lfFaceName[i] = c;
        }
        let f = font_from(&lf, 192);
        assert_eq!(f.size, 12.0);
        assert_eq!(f.face.len(), 9);
    }
}
