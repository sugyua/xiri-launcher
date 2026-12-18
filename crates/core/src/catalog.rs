//! The Xiri App Library: the thirteen apps the launcher knows about.
//!
//! The list is data so a later version can fetch it from an API; [`SUITE`] is the built-in copy.
//!
//! Text here is English, the source the UI translates from: each `tagline` has a catalog row
//! keyed by the app id (`tr_ctx(app.id, app.tagline)` in `ui-egui`).

/// One app in the suite.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CraftApp {
    /// Machine name: repo, binary, package and asset stem (`photocraft`).
    pub id: &'static str,
    /// Display name (`PhotoCraft`).
    pub name: &'static str,
    /// What it's for, in a few words (English; the UI translates it by app id).
    pub tagline: &'static str,
    /// Brand colour (sRGB), for surfaces: getartcraft.com's `--app`.
    pub color: [u8; 3],
    /// The brand colour for text on a light background (the site's light `--app-ink`).
    pub ink_light: [u8; 3],
    /// The brand colour for text on a dark background (the site's dark `--app-ink`).
    pub ink_dark: [u8; 3],
    /// GitHub `owner/repo`.
    pub repo: &'static str,
    /// Older names its release assets may carry (PdfCraft shipped as PrintCraft until 0.2.1).
    pub former_ids: &'static [&'static str],
    /// Older display names its installers registered (PdfCraft's MSI said PrintCraft until 0.2.1).
    pub former_names: &'static [&'static str],
    /// Full bundle/Flatpak/desktop id, when it is not `ai.storyteller.<id>` (the launcher's
    /// own is `io.github.sugyua.xiri-launcher`, as its packaging declares).
    pub app_id: Option<&'static str>,
}

impl CraftApp {
    /// macOS bundle id, Flatpak id and Linux desktop-file id: [`CraftApp::app_id`] when the
    /// app declares one, else `ai.storyteller.<id>`.
    pub fn bundle_id(&self) -> String {
        self.app_id.map_or_else(|| format!("ai.storyteller.{}", self.id), str::to_string)
    }

    pub fn releases_url(&self) -> String {
        format!("https://github.com/{}/releases", self.repo)
    }

    pub fn repo_url(&self) -> String {
        format!("https://github.com/{}", self.repo)
    }

    /// The app's page on getartcraft.com.
    pub fn website(&self) -> String {
        format!("https://getartcraft.com/apps/{}", self.id)
    }

    /// Asset stems this app's releases may use, current first.
    pub fn stems(&self) -> impl Iterator<Item = &'static str> + '_ {
        std::iter::once(self.id).chain(self.former_ids.iter().copied())
    }

    /// Display names this app's installers may have registered, current first.
    pub fn names(&self) -> impl Iterator<Item = &'static str> + '_ {
        std::iter::once(self.name).chain(self.former_names.iter().copied())
    }

    pub fn by_id(id: &str) -> Option<&'static CraftApp> {
        SUITE.iter().find(|a| a.id == id)
    }
}

const fn app(
    id: &'static str,
    name: &'static str,
    tagline: &'static str,
    [color, ink_light, ink_dark]: [[u8; 3]; 3],
    repo: &'static str,
) -> CraftApp {
    CraftApp { id, name, tagline, color, ink_light, ink_dark, repo, former_ids: &[], former_names: &[], app_id: None }
}

/// The Xiri App Library, in display order matching getartcraft.com:
pub const SUITE: [CraftApp; 13] = [
    app("photocraft", "PhotoCraft", "Image editing", [[0x2f, 0x7b, 0xf5], [0x1a, 0x5b, 0xc4], [0x7f, 0xb0, 0xff]], "storytold/photocraft"),
    app("vectorcraft", "VectorCraft", "Vector illustration", [[0xe8, 0x57, 0x3f], [0xb8, 0x3a, 0x24], [0xff, 0x8a, 0x70]], "storytold/vectorcraft"),
    app(
        "filmcraft",
        "FilmCraft",
        "Video editing, color and sound",
        [[0x8b, 0x5c, 0xf6], [0x6a, 0x3f, 0xd6], [0xb6, 0x9c, 0xff]],
        "storytold/filmcraft",
    ),
    app(
        "lightcraft",
        "LightCraft",
        "Photo library and raw development",
        [[0xf2, 0xa5, 0x16], [0x8a, 0x58, 0x00], [0xff, 0xc1, 0x4d]],
        "storytold/lightcraft",
    ),
    CraftApp {
        former_ids: &["printcraft"],
        former_names: &["PrintCraft"],
        ..app(
            "pdfcraft",
            "PdfCraft",
            "Reading, organizing and protecting PDFs",
            [[0x12, 0xa5, 0x8a], [0x0a, 0x75, 0x63], [0x3f, 0xd6, 0xb8]],
            "storytold/pdfcraft",
        )
    },
    app(
        "effectcraft",
        "EffectCraft",
        "Motion graphics and visual effects",
        [[0xe0, 0x36, 0x8f], [0xb0, 0x20, 0x6c], [0xff, 0x7a, 0xb8]],
        "storytold/effectcraft",
    ),
    app(
        "designcraft",
        "DesignCraft",
        "Page layout and publishing",
        [[0x7b, 0xb5, 0x1c], [0x45, 0x70, 0x08], [0xa6, 0xe0, 0x4a]],
        "storytold/designcraft",
    ),
    app(
        "figcraft",
        "FigCraft",
        "Interface design and prototyping",
        [[0x02, 0xda, 0x96], [0x04, 0x7a, 0x56], [0x4f, 0xe8, 0xb6]],
        "storytold/figcraft",
    ),
    app("wordcraft", "WordCraft", "Writing and document design", [[0x3f, 0x5f, 0xe0], [0x2a, 0x44, 0xb8], [0x8e, 0xa2, 0xff]], "storytold/wordcraft"),
    app(
        "soundcraft",
        "SoundCraft",
        "Recording, editing and mixing audio",
        [[0x1f, 0xa5, 0xc9], [0x0e, 0x72, 0x90], [0x5f, 0xd0, 0xee]],
        "storytold/soundcraft",
    ),
    app(
        "deckcraft",
        "DeckCraft",
        "Presentations and slide shows",
        [[0xf0, 0x7a, 0x1e], [0xa8, 0x4f, 0x0a], [0xff, 0xa0, 0x60]],
        "storytold/deckcraft",
    ),
    app(
        "cadcraft",
        "CADCraft",
        "Computer-aided design and drafting",
        [[0x3e, 0xa6, 0xe8], [0x1a, 0x6f, 0xa8], [0x7c, 0xc8, 0xff]],
        "storytold/cadcraft",
    ),
    app("gridcraft", "GridCraft", "Spreadsheets and data", [[0x1f, 0x9d, 0x55], [0x12, 0x70, 0x3a], [0x4f, 0xd6, 0x8a]], "storytold/gridcraft"),
];

/// ArtCraft's website.
pub const WEBSITE_URL: &str = "https://github.com/sugyua";
/// The GitHub account every Craft App's repository lives under: the only one the launcher
/// installs from, whatever the release feed says.
pub const GITHUB_OWNER: &str = "storytold";
/// ArtCraft on GitHub: every Craft App's source.
pub const GITHUB_URL: &str = "https://github.com/sugyua";
/// ArtCraft's social accounts: (service, URL). Shown as small icons, less prominent than Discord.
pub const SOCIAL: [(&str, &str); 0] = [];

/// The ArtCraft community on Discord.
pub const DISCORD_URL: &str = "https://github.com/sugyua";
/// Deep link into the Discord application for the ArtCraft server invite.
pub const DISCORD_APP_URL: &str = "https://github.com/sugyua";

/// Xiri Launcher itself, described like a Craft App so it can update itself with the same
/// machinery (asset names `xiri-launcher-<ver>-…`, bundle id `io.github.sugyua.xiri-launcher`,
/// `Xiri Launcher.app`). Not part of [`SUITE`].
pub const LAUNCHER: CraftApp = CraftApp {
    app_id: Some(LAUNCHER_BUNDLE_ID),
    ..app(
        "xiri-launcher",
        "Xiri Launcher",
        "Installs and updates the Xiri App Library",
        [[0x0b, 0x0b, 0x0c], [0x0b, 0x0b, 0x0c], [0xf2, 0xf1, 0xee]],
        "sugyua/xiri-launcher",
    )
};

/// The launcher's own repo, checked so it can say when a newer launcher is out.
pub const LAUNCHER_REPO: &str = "sugyua/xiri-launcher";
/// The launcher's own asset stem.
pub const LAUNCHER_ID: &str = "xiri-launcher";
/// The launcher's own bundle/Flatpak/desktop id, as its packaging declares it (macOS
/// `Info.plist`, the Flatpak manifests, the Linux desktop file) — not `ai.storyteller.…`.
pub const LAUNCHER_BUNDLE_ID: &str = "io.github.sugyua.xiri-launcher";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suite_has_thirteen_apps_with_unique_ids() {
        assert_eq!(SUITE.len(), 13);
        let mut ids: Vec<_> = SUITE.iter().map(|a| a.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), SUITE.len());
        for a in &SUITE {
            assert_eq!(a.repo, format!("storytold/{}", a.id));
            assert_eq!(a.name.to_lowercase(), a.id);
        }
    }

    #[test]
    fn pdfcraft_also_answers_to_printcraft() {
        let pdf = CraftApp::by_id("pdfcraft").unwrap();
        assert_eq!(pdf.stems().collect::<Vec<_>>(), ["pdfcraft", "printcraft"]);
        assert_eq!(pdf.names().collect::<Vec<_>>(), ["PdfCraft", "PrintCraft"]);
        assert_eq!(pdf.website(), "https://getartcraft.com/apps/pdfcraft");
        assert_eq!(CraftApp::by_id("wordcraft").unwrap().website(), "https://getartcraft.com/apps/wordcraft");
    }

    #[test]
    fn urls_and_bundle_id_follow_the_id_and_repo() {
        for a in &SUITE {
            assert_eq!(a.bundle_id(), format!("ai.storyteller.{}", a.id));
            assert_eq!(a.repo_url(), format!("https://github.com/storytold/{}", a.id));
            assert_eq!(a.releases_url(), format!("https://github.com/storytold/{}/releases", a.id));
            assert_eq!(a.website(), format!("https://getartcraft.com/apps/{}", a.id));
            assert_eq!(CraftApp::by_id(a.id), Some(a));
        }
        // Lookup is exact: no case folding, no former ids, and the launcher is not in the suite.
        assert_eq!(CraftApp::by_id("PhotoCraft"), None);
        assert_eq!(CraftApp::by_id("printcraft"), None);
        assert_eq!(CraftApp::by_id("xiri-launcher"), None);
        assert_eq!(CraftApp::by_id(""), None);
    }

    #[test]
    fn only_pdfcraft_carries_former_names_and_every_app_is_fully_described() {
        let mut names: Vec<_> = SUITE.iter().map(|a| a.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), SUITE.len());
        let mut colors: Vec<_> = SUITE.iter().map(|a| a.color).collect();
        colors.sort_unstable();
        colors.dedup();
        assert_eq!(colors.len(), SUITE.len());
        for a in &SUITE {
            assert!(!a.tagline.is_empty(), "{} has no tagline", a.id);
            assert_ne!(a.ink_light, a.ink_dark, "{} reuses one ink for both themes", a.id);
            if a.id != "pdfcraft" {
                assert_eq!(a.stems().collect::<Vec<_>>(), [a.id]);
                assert_eq!(a.names().collect::<Vec<_>>(), [a.name]);
            }
        }
    }

    #[test]
    fn suite_display_order_is_locked() {
        let ids: Vec<_> = SUITE.iter().map(|a| a.id).collect();
        assert_eq!(
            ids,
            [
                "photocraft",
                "vectorcraft",
                "filmcraft",
                "lightcraft",
                "pdfcraft",
                "effectcraft",
                "designcraft",
                "figcraft",
                "wordcraft",
                "soundcraft",
                "deckcraft",
                "cadcraft",
                "gridcraft"
            ]
        );
    }

    #[test]
    fn launcher_constants_agree_with_each_other() {
        assert_eq!(LAUNCHER.id, LAUNCHER_ID);
        assert_eq!(LAUNCHER.repo, LAUNCHER_REPO);
        assert_eq!(LAUNCHER.repo_url(), "https://github.com/sugyua/xiri-launcher");
        assert_eq!(LAUNCHER.releases_url(), "https://github.com/sugyua/xiri-launcher/releases");
        // Its bundle id is the one the packaging declares, not the suite's
        // `ai.storyteller.<id>` shape: self-update matches the macOS bundle, the Flatpak
        // app and the Arch package by it, so the suite shape would never match any of them.
        assert_eq!(LAUNCHER.bundle_id(), "io.github.sugyua.xiri-launcher");
        assert_eq!(LAUNCHER.bundle_id(), LAUNCHER_BUNDLE_ID);
        assert_eq!(LAUNCHER.stems().collect::<Vec<_>>(), ["xiri-launcher"]);
        assert_eq!(LAUNCHER.names().collect::<Vec<_>>(), ["Xiri Launcher"]);
        assert!(!SUITE.contains(&LAUNCHER));
        assert_eq!(GITHUB_OWNER, "storytold");
        for a in &SUITE {
            assert!(a.repo.starts_with(&format!("{GITHUB_OWNER}/")), "{} lives outside {GITHUB_OWNER}", a.id);
        }
    }
}
