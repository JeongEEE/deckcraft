//! Authenticated update packages for Slide, independent of the upstream publisher.
#![cfg(not(target_arch = "wasm32"))]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

#[allow(clippy::disallowed_methods)] // This crate is used only by native desktop targets.
pub fn instant() -> std::time::Instant {
    std::time::Instant::now()
}

pub mod manifest;

pub mod download;
pub mod helper;
pub mod install;
#[cfg(target_os = "macos")]
mod macos;
pub mod target;
#[cfg(windows)]
mod windows;

pub const APP: craft_update::app::App = craft_update::app::App {
    developer: "JeongEEE",
    bundle_id_override: Some("io.github.jeongeee.slide"),
    ..craft_update::app::App::new("slide", "Slide", "Presentations and slide design", manifest::REPOSITORY)
};

/// Whether another Slide process would make the update helper refuse to install. Only Windows
/// starts one process per opened file.
pub fn other_slide_running() -> bool {
    #[cfg(windows)]
    return windows::other_slide_running();
    #[cfg(not(windows))]
    false
}

/// Release builds pin this key in source. No environment variable may change an installed
/// application's trust root. A missing or malformed key fails closed.
pub fn public_key() -> Result<Vec<u8>, String> {
    pinned_key(include_str!("../public-key.hex"))
}

fn pinned_key(text: &str) -> Result<Vec<u8>, String> {
    let key = manifest::decode_hex(text.trim())?;
    if key.len() != 32 {
        return Err("Slide's update signing key has not been configured.".into());
    }
    Ok(key)
}

#[cfg(test)]
mod tests {
    #[test]
    fn empty_or_malformed_pinned_key_is_an_error_not_a_trust_root() {
        for bad in ["", "\n", "zz".repeat(32).as_str(), "ab".repeat(31).as_str(), "ab".repeat(33).as_str(), "abc"] {
            assert!(super::pinned_key(bad).is_err(), "{bad:?}");
        }
        assert_eq!(super::pinned_key(&format!("{}\n", "ab".repeat(32))).unwrap(), vec![0xab; 32]);
    }

    /// Slide's release public key is pinned in source. Changing it strands every installed copy
    /// (they would no longer trust new releases), so a change here must be deliberate.
    #[test]
    fn pinned_release_key_matches_owner_key() {
        let expected = "40e8c5e256a5a997475914c92d218b5dc561d8ffe71db0d154d9553e33991e83";
        assert_eq!(super::public_key().unwrap(), super::manifest::decode_hex(expected).unwrap());
    }
}
