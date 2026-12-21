//! The fonts installed on the machine the window runs on, for the user to choose from.

use serde::Serialize;

/// A font family the user can choose, by the name the page asks for it by.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct FontFamily {
    name: String,
    /// Whether its letters and digits are all the same width.
    monospace: bool,
}

/// The families installed here, in the order the system sorts them. Only macOS is
/// asked, so the list is empty anywhere else.
///
/// # Errors
///
/// Returns why when the read could not be run to its end.
#[tauri::command]
pub async fn list_fonts(activity: crate::activity::Activity) -> Result<Vec<FontFamily>, String> {
    activity
        .spawn_blocking(installed)
        .await
        .map_err(|_| "Listing the installed fonts stopped unexpectedly".into())
}

#[cfg(not(target_os = "macos"))]
const fn installed() -> Vec<FontFamily> {
    Vec::new()
}

#[cfg(target_os = "macos")]
fn installed() -> Vec<FontFamily> {
    use objc2_core_foundation::{CFArray, CFRetained, CFString};
    use objc2_core_text::CTFontManagerCopyAvailableFontFamilyNames;

    // SAFETY: Core Text may be called from any thread, and documents the array it
    // copies out here as one of strings.
    let names: CFRetained<CFArray<CFString>> =
        unsafe { CFRetained::cast_unchecked(CTFontManagerCopyAvailableFontFamilyNames()) };

    names
        .iter()
        .map(|name| FontFamily {
            monospace: is_monospace(&name),
            name: name.to_string(),
        })
        .collect()
}

/// Whether a thin letter, two wide ones and a digit of `family` are as wide as each
/// other. A family without them is not monospace.
///
/// The widths are compared because the trait a font declares misses monospace fonts
/// whose maker never set it, `PragmataPro` among them.
#[cfg(target_os = "macos")]
fn is_monospace(family: &objc2_core_foundation::CFString) -> bool {
    use std::ptr::{NonNull, null};

    use objc2_core_foundation::{CFDictionary, CGSize};
    use objc2_core_text::{
        CTFont, CTFontDescriptor, CTFontOrientation, kCTFontFamilyNameAttribute,
    };

    const SAMPLE: [u16; 4] = [b'i' as u16, b'W' as u16, b'm' as u16, b'0' as u16];
    const COUNT: isize = SAMPLE.len().cast_signed();
    /// How far apart two widths may be, in points, and still be the same one rounded.
    const SAME_WIDTH: f64 = 0.01;
    let mut glyphs = [0; SAMPLE.len()];
    let mut advances = [CGSize::ZERO; SAMPLE.len()];

    // SAFETY: the family attribute takes a string, no matrix is given, and each buffer
    // holds as many entries as the count says.
    let drawn = unsafe {
        let attributes = CFDictionary::from_slices(&[kCTFontFamilyNameAttribute], &[family]);
        let descriptor = CTFontDescriptor::with_attributes(attributes.as_opaque());
        let font = CTFont::with_font_descriptor(&descriptor, 12.0, null());

        let drawn = font.glyphs_for_characters(
            NonNull::from(&SAMPLE).cast(),
            NonNull::from(&mut glyphs).cast(),
            COUNT,
        );
        font.advances_for_glyphs(
            CTFontOrientation::Horizontal,
            NonNull::from(&glyphs).cast(),
            advances.as_mut_ptr(),
            COUNT,
        );
        drawn
    };

    drawn
        && advances
            .iter()
            .all(|advance| (advance.width - advances[0].width).abs() < SAME_WIDTH)
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    /// The families of `names` that are installed, in the order they are listed.
    fn found(names: &[&str]) -> Vec<FontFamily> {
        installed()
            .into_iter()
            .filter(|family| names.contains(&family.name.as_str()))
            .collect()
    }

    fn family(name: &str, monospace: bool) -> FontFamily {
        FontFamily {
            name: name.into(),
            monospace,
        }
    }

    #[test]
    fn lists_the_families_a_mac_comes_with_and_which_are_monospace() {
        assert_eq!(
            found(&["Menlo", "Helvetica", "Courier New"]),
            [
                family("Courier New", true),
                family("Helvetica", false),
                family("Menlo", true),
            ]
        );
    }

    #[test]
    fn takes_a_family_without_letters_for_one_that_is_not_monospace() {
        assert_eq!(found(&["Zapf Dingbats"]), [family("Zapf Dingbats", false)]);
    }
}
