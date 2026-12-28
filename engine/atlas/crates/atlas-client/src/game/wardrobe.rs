//! A local look for the window's own player. Never modifies the login profile,
//! network properties or the textures of other players.
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

pub(super) struct Wardrobe {
    root: Option<PathBuf>,
    selected: Option<(String, Vec<u8>, bool)>,
}

impl Wardrobe {
    pub(super) fn from_launcher(primary_client: bool) -> Self {
        let mut wardrobe = Self {
            root: std::env::var_os("ATLAS_SKIN_ROOT").map(PathBuf::from),
            selected: None,
        };
        if primary_client && wardrobe.root.is_some() {
            let path = std::env::var_os("ATLAS_OFFLINE_SKIN").map(PathBuf::from);
            let model = std::env::var("ATLAS_OFFLINE_SKIN_MODEL").ok();
            wardrobe.select(path.as_deref(), model.as_deref());
        }
        wardrobe
    }

    /// No selection on a new account must clear the previous one's skin.
    pub(super) fn select(&mut self, path: Option<&Path>, model: Option<&str>) {
        self.selected = path.and_then(|path| {
            let root = self.root.as_ref()?;
            let id = path
                .strip_prefix(root)
                .ok()?
                .to_str()?
                .strip_suffix(".png")?;
            self.load(id, model?)
        });
    }

    pub(super) fn local(&self, profile_has_skin: bool) -> Option<(&str, &[u8], bool)> {
        if self.root.is_none() && !profile_has_skin {
            // Older launchers used the environment as a fallback only.
            let (rgba, slim) = atlas_client::skins::offline_skin()?;
            return Some(("atlas/offline_skin", rgba, *slim));
        }
        let (location, rgba, slim) = self.selected.as_ref()?;
        Some((location, rgba, *slim))
    }

    pub(super) fn location(id: &str, model: &str) -> Option<String> {
        if id.len() != 64
            || !id
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            || !matches!(model, "classic" | "slim")
        {
            return None;
        }
        Some(format!("atlas/wardrobe/{model}/{id}"))
    }

    pub(super) fn load(&self, id: &str, model: &str) -> Option<(String, Vec<u8>, bool)> {
        use std::io::Read;
        const MAX_BYTES: u64 = 1 << 20;
        let root = self.root.as_ref().filter(|p| p.is_absolute())?;
        let location = Self::location(id, model)?;
        let path = root.join(format!("{id}.png"));
        let meta = path.symlink_metadata().ok()?;
        if !meta.is_file() || meta.len() > MAX_BYTES {
            return None;
        }
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .ok()?
            .take(MAX_BYTES + 1)
            .read_to_end(&mut bytes)
            .ok()?;
        if bytes.len() as u64 > MAX_BYTES || format!("{:x}", Sha256::digest(&bytes)) != id {
            return None;
        }
        // Check the PNG header before allocating its pixel buffer.
        let mut decoder = png::Decoder::new(std::io::Cursor::new(&bytes));
        let info = decoder.read_header_info().ok()?;
        if info.width != 64 || !matches!((info.height, model), (64, _) | (32, "classic")) {
            return None;
        }
        let (w, h, rgba) = atlas_client::hud::decode_bytes(&bytes).ok()?;
        let skin = atlas_client::skins::process_legacy_skin(w, h, &rgba)?;
        Some((location, skin, model == "slim"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launcher_skin_overrides_own_profile_until_the_account_is_switched() {
        let dir = std::env::temp_dir().join(format!("atlas-wardrobe-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let mut wardrobe = Wardrobe {
            root: Some(dir.clone()),
            selected: None,
        };
        let write = |height: u32| {
            let mut bytes = Vec::new();
            let mut encoder = png::Encoder::new(&mut bytes, 64, height);
            encoder.set_color(png::ColorType::Rgba);
            encoder
                .write_header()
                .unwrap()
                .write_image_data(&vec![137; 64 * height as usize * 4])
                .unwrap();
            let path = dir.join(format!("{:x}.png", Sha256::digest(&bytes)));
            std::fs::write(&path, bytes).unwrap();
            path
        };
        let modern = write(64);
        let old = write(32);
        wardrobe.select(Some(&modern), Some("slim"));
        for has_online_skin in [true, false] {
            let (location, rgba, slim) = wardrobe.local(has_online_skin).unwrap();
            assert!(slim && location.contains("/slim/"));
            assert_eq!(&rgba[..4], &[137, 137, 137, 255]);
        }
        wardrobe.select(Some(&old), Some("classic"));
        let (_, rgba, slim) = wardrobe.local(true).unwrap();
        assert!(!slim);
        assert_eq!(rgba.len(), 64 * 64 * 4);
        wardrobe.select(None, None);
        assert!(wardrobe.local(false).is_none());
        assert!(wardrobe.local(true).is_none());

        for invalid in [
            &dir.join("..").join(old.file_name().unwrap()),
            &old,
            &write(16),
        ] {
            wardrobe.select(Some(invalid), Some("slim"));
            assert!(wardrobe.local(false).is_none());
        }
        std::fs::write(&modern, std::fs::read(&old).unwrap()).unwrap();
        wardrobe.select(Some(&modern), Some("classic"));
        assert!(wardrobe.local(false).is_none());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
