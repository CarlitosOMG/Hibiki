use hibiki::lighting::{Change, Lighting, Palette, Thickness};
use windows::core::Result;
use winit::window::Window;

use super::popup::Popup;

pub(super) fn choose(window: &Window, light: &Lighting) -> Result<Option<Change>> {
    let mut menu = Popup::new()?;
    menu.item(
        "&Enable edge lighting",
        light.enabled(),
        Some(Change::Toggle),
    )?;
    menu.item(
        "&Preview for 2 seconds",
        false,
        light.can_preview().then_some(Change::Preview),
    )?;
    menu.separator()?;
    menu.item("Palette", false, None)?;
    for (palette, label) in [
        (Palette::Aurora, "&Aurora   ·   Cyan to violet"),
        (Palette::Sunset, "&Sunset   ·   Amber to rose"),
        (Palette::Lagoon, "&Lagoon   ·   Mint to teal"),
        (Palette::Frost, "&Frost   ·   White"),
    ] {
        menu.item(
            label,
            light.palette == palette,
            Some(Change::Palette(palette)),
        )?;
    }
    menu.separator()?;
    menu.item("Thickness", false, None)?;
    for (index, width) in [
        Thickness::Fine,
        Thickness::Medium,
        Thickness::Wide,
        Thickness::ExtraWide,
    ]
    .into_iter()
    .enumerate()
    {
        let title = format!("&{}. {} dip", index + 1, width.logical_pixels());
        menu.item(
            &title,
            light.thickness == width,
            Some(Change::Thickness(width)),
        )?;
    }
    menu.separator()?;
    menu.item("&Reset defaults", false, Some(Change::Reset))?;
    menu.show(window, false)
}
