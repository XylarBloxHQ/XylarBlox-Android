//! What the engine calls itself in windows and which icon it asks for.

pub const NAME: &str = "XylarBlox";

/// The icon the AppImage installs, by name.
pub const ICON: &str = "org.xylarblox.XylarBlox.Android";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_package_installs_the_icon_the_window_asks_for() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../packaging/");
        let png = std::fs::read(format!("{root}icon.png")).expect("icon is readable");
        let side = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
        assert_eq!((side(16), side(20)), (256, 256));
        let script = std::fs::read_to_string(format!("{root}appimage/build-appimage.sh")).unwrap();
        assert!(script.contains(&format!("hicolor/256x256/apps/{ICON}.png")));
    }
}
