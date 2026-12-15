//! The colors of the shadow and the panel (docs/design/IDENTITY.md section 9).
//!
//! The notch takes its look from Windows: the app theme, the accent color and
//! the transparency setting. This module holds only the numbers; reading the
//! settings from the OS is the shell's work.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgb {
    pub r: f32,
    pub g: f32,
    pub b: f32,
}

impl Rgb {
    pub const WHITE: Rgb = Rgb::new(1.0, 1.0, 1.0);
    pub const BLACK: Rgb = Rgb::new(0.0, 0.0, 0.0);

    pub const fn new(r: f32, g: f32, b: f32) -> Self {
        Self { r, g, b }
    }

    /// From 8-bit channels.
    pub fn bytes(r: u8, g: u8, b: u8) -> Self {
        Self::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0)
    }

    /// The accent as `DWM\AccentColor` stores it: `0xAABBGGRR`.
    pub fn from_abgr(v: u32) -> Self {
        Self::bytes(v as u8, (v >> 8) as u8, (v >> 16) as u8)
    }

    /// The accent as `DWM\ColorizationColor` stores it: `0xAARRGGBB`.
    pub fn from_argb(v: u32) -> Self {
        Self::bytes((v >> 16) as u8, (v >> 8) as u8, v as u8)
    }

    /// `0.2126 R + 0.7152 G + 0.0722 B`, from 0 to 1.
    pub fn luminance(self) -> f32 {
        0.2126 * self.r + 0.7152 * self.g + 0.0722 * self.b
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgba {
    pub color: Rgb,
    pub alpha: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    Dark,
    Light,
}

/// What the OS settings say.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub theme: Theme,
    pub accent: Rgb,
    /// "Transparency effects" is on.
    pub transparency: bool,
}

/// Above this luminance an accent is light: the wing icons turn black.
const LIGHT_ACCENT: f32 = 0.6;
/// With transparency on, the tint covers 88 % of what is behind the panel.
const TINT_OPACITY: f32 = 0.88;

impl Look {
    /// The panel's tint: the grey of a Windows flyout.
    pub fn tint(&self) -> Rgb {
        match self.theme {
            Theme::Dark => Rgb::bytes(0x2D, 0x2E, 0x30),
            Theme::Light => Rgb::bytes(0xEC, 0xEC, 0xEE),
        }
    }

    /// How much of the tint shows: 88 % over a blurred copy of the desktop, or
    /// all of it when transparency is off.
    pub fn tint_opacity(&self) -> f32 {
        if self.transparency { TINT_OPACITY } else { 1.0 }
    }

    /// The 1 px stroke around the panel.
    pub fn stroke(&self) -> Rgba {
        match self.theme {
            Theme::Dark => Rgba {
                color: Rgb::WHITE,
                alpha: 0.058,
            },
            Theme::Light => Rgba {
                color: Rgb::BLACK,
                alpha: 0.09,
            },
        }
    }

    pub fn text_primary(&self) -> Rgb {
        match self.theme {
            Theme::Dark => Rgb::WHITE,
            Theme::Light => Rgb::bytes(0x1A, 0x1A, 0x1A),
        }
    }

    pub fn text_secondary(&self) -> Rgb {
        match self.theme {
            Theme::Dark => Rgb::bytes(0xC5, 0xC5, 0xC5),
            Theme::Light => Rgb::bytes(0x5F, 0x5F, 0x5F),
        }
    }

    /// The color of a wing icon: it has to read on the accent-colored shadow.
    pub fn wing_ink(&self) -> Rgb {
        if self.accent.luminance() > LIGHT_ACCENT {
            Rgb::BLACK
        } else {
            Rgb::WHITE
        }
    }
}

/// A wing icon's opacity: 80 %, and 100 % under the pointer.
pub fn wing_opacity(hovered: bool) -> f32 {
    if hovered { 1.0 } else { 0.8 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look(theme: Theme, transparency: bool) -> Look {
        Look {
            theme,
            accent: Rgb::bytes(0x68, 0x6B, 0xC6),
            transparency,
        }
    }

    #[test]
    fn the_accent_is_read_from_both_registry_layouts() {
        // The value read on the owner's machine: DWM\AccentColor 0xFFC66B68.
        let want = Rgb::bytes(0x68, 0x6B, 0xC6);
        assert_eq!(Rgb::from_abgr(0xFFC6_6B68), want);
        // The same color as DWM\ColorizationColor, 0xC4686BC6 on that machine.
        assert_eq!(Rgb::from_argb(0xC468_6BC6), want);
    }

    #[test]
    fn luminance_is_the_documented_weighting() {
        assert_eq!(Rgb::BLACK.luminance(), 0.0);
        assert!((Rgb::WHITE.luminance() - 1.0).abs() < 1e-6);
        assert!((Rgb::new(0.0, 1.0, 0.0).luminance() - 0.7152).abs() < 1e-6);
    }

    #[test]
    fn the_tint_follows_the_theme_and_the_transparency_setting() {
        assert_eq!(look(Theme::Dark, true).tint(), Rgb::bytes(0x2D, 0x2E, 0x30));
        assert_eq!(
            look(Theme::Light, true).tint(),
            Rgb::bytes(0xEC, 0xEC, 0xEE)
        );
        assert_eq!(look(Theme::Dark, true).tint_opacity(), 0.88);
        assert_eq!(look(Theme::Dark, false).tint_opacity(), 1.0);
    }

    #[test]
    fn text_and_stroke_follow_the_theme() {
        let d = look(Theme::Dark, true);
        let l = look(Theme::Light, true);
        assert_eq!(d.text_primary(), Rgb::WHITE);
        assert_eq!(l.text_primary(), Rgb::bytes(0x1A, 0x1A, 0x1A));
        assert_eq!(d.text_secondary(), Rgb::bytes(0xC5, 0xC5, 0xC5));
        assert_eq!(l.text_secondary(), Rgb::bytes(0x5F, 0x5F, 0x5F));
        assert_eq!(
            d.stroke(),
            Rgba {
                color: Rgb::WHITE,
                alpha: 0.058
            }
        );
        assert_eq!(
            l.stroke(),
            Rgba {
                color: Rgb::BLACK,
                alpha: 0.09
            }
        );
        // Text reads on the tint: well apart in luminance.
        for lk in [d, l] {
            let gap = (lk.text_primary().luminance() - lk.tint().luminance()).abs();
            assert!(gap > 0.7, "{lk:?} {gap}");
        }
    }

    #[test]
    fn a_wing_icon_turns_black_on_a_light_accent_only() {
        let mut lk = look(Theme::Dark, true);
        assert_eq!(lk.wing_ink(), Rgb::WHITE, "the owner's violet");
        lk.accent = Rgb::bytes(0xFF, 0xB9, 0x00); // a yellow Windows accent
        assert_eq!(lk.wing_ink(), Rgb::BLACK);
        lk.accent = Rgb::bytes(0x00, 0x78, 0xD4); // the default blue
        assert_eq!(lk.wing_ink(), Rgb::WHITE);
        assert_eq!(wing_opacity(false), 0.8);
        assert_eq!(wing_opacity(true), 1.0);
    }
}
