//! How this copy of Hermes was installed, so the update prompt knows whether
//! it can update in place (AppImage, NSIS, MSI) or must send the user to the
//! release page (.deb, .rpm, and anything unknown).

use tauri::utils::config::BundleType;

fn kind_name(bundle: Option<BundleType>) -> &'static str {
    match bundle {
        Some(BundleType::Deb) => "deb",
        Some(BundleType::Rpm) => "rpm",
        Some(BundleType::AppImage) => "appimage",
        Some(BundleType::Nsis) => "nsis",
        Some(BundleType::Msi) => "msi",
        _ => "unknown",
    }
}

#[tauri::command]
pub fn install_kind() -> &'static str {
    kind_name(tauri::utils::platform::bundle_type())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_each_bundle_type() {
        assert_eq!(kind_name(Some(BundleType::Deb)), "deb");
        assert_eq!(kind_name(Some(BundleType::Rpm)), "rpm");
        assert_eq!(kind_name(Some(BundleType::AppImage)), "appimage");
        assert_eq!(kind_name(Some(BundleType::Nsis)), "nsis");
        assert_eq!(kind_name(Some(BundleType::Msi)), "msi");
    }

    #[test]
    fn unknown_when_not_bundled_or_unsupported() {
        assert_eq!(kind_name(None), "unknown");
        assert_eq!(kind_name(Some(BundleType::Pacman)), "unknown");
    }
}
