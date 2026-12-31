use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AnimationPreference {
    #[default]
    SystemDefault,
    Enabled,
    Disabled,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub show_thumbnails: bool,
    pub list_view: bool, pub column_view: bool, pub show_hidden: bool, pub reverse_sort: bool,
    pub folders_first: bool, pub sort_by: usize, pub icon_size: usize,
    pub density: usize, pub filename_size: usize, pub show_sizes: bool,
    #[serde(default = "default_metadata_columns")]
    pub metadata_columns: Vec<String>,
    pub case_sensitive: bool, pub show_sidebar: bool,
    pub light_theme: bool, pub home_start: bool,
    pub last_location: Option<PathBuf>,
    pub last_tabs: Option<crate::windows::tabs::Session>,
    pub last_split: Option<crate::windows::split_view::Session>,
    pub custom_theme_path: String,
    pub custom_theme_enabled: bool,
    pub window_opacity: usize, pub sidebar_opacity: usize,
    pub corner_radius: usize,
    pub context_menu_blur_enabled: bool,
    pub context_menu_blur_size: f32,
    pub context_menu_blur_passes: u32,
    pub context_menu_blur_vibrancy: f32,
    pub context_menu_blur_noise: f32,
    #[serde(default)]
    pub animation_preference: AnimationPreference,
}
impl Default for Preferences {
    fn default() -> Self { Self { show_thumbnails:true, list_view:false, column_view:false, show_hidden:false, reverse_sort:false,
        folders_first:true, sort_by:0, icon_size:112, density:1, filename_size:12,
        show_sizes:true, metadata_columns:default_metadata_columns(), case_sensitive:false, show_sidebar:true,
        light_theme:false, home_start:false, last_location:None, last_tabs:None, last_split:None, custom_theme_path:String::new(), custom_theme_enabled:false, window_opacity:100, sidebar_opacity:100, corner_radius:8,
        context_menu_blur_enabled:true, context_menu_blur_size:6., context_menu_blur_passes:4, context_menu_blur_vibrancy:0.12, context_menu_blur_noise:0.035, animation_preference:AnimationPreference::SystemDefault } }
}
fn default_metadata_columns() -> Vec<String> { vec!["size".into(), "modified".into()] }
pub(crate) fn path() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config"))
        .join("veyra/settings.json")
}
impl Preferences {
    pub fn window_alpha(&self) -> f32 { self.window_opacity.min(100) as f32 / 100. }

    /// Shared alpha for raised grey surfaces throughout the interface.
    pub fn foreground_alpha(&self) -> f32 { self.sidebar_opacity.min(100) as f32 / 100. }

    fn sanitize_context_menu_appearance(&mut self) {
        self.context_menu_blur_size = finite_clamp(self.context_menu_blur_size, 1.0, 20.0, 6.0);
        self.context_menu_blur_passes = self.context_menu_blur_passes.clamp(1, 8);
        self.context_menu_blur_vibrancy = finite_clamp(self.context_menu_blur_vibrancy, 0.0, 1.0, 0.12);
        self.context_menu_blur_noise = finite_clamp(self.context_menu_blur_noise, 0.0, 0.15, 0.035);
    }

    pub fn load() -> Result<Self, String> {
        match fs::read(path()) {
            Ok(bytes) => {
                let has_custom_selection = serde_json::from_slice::<serde_json::Value>(&bytes)
                    .ok().and_then(|value| value.get("custom_theme_enabled").cloned()).is_some();
                let mut preferences: Self = serde_json::from_slice(&bytes)
                    .map_err(|e| format!("Could not read settings: {e}"))?;
                // Existing settings used a nonempty path to mean the custom theme was active.
                if !has_custom_selection && !preferences.custom_theme_path.trim().is_empty() {
                    preferences.custom_theme_enabled = true;
                }
                preferences.sanitize_context_menu_appearance();
                Ok(preferences)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("Could not read settings: {e}")),
        }
    }
    pub fn save(&self) -> Result<(), String> {
        let path = path();
        fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
        let bytes = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        let temp = path.with_extension("json.tmp");
        fs::write(&temp, bytes).and_then(|_| fs::rename(temp, path)).map_err(|e| format!("Could not save settings: {e}"))
    }
}

fn finite_clamp(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_finite() { value.clamp(min, max) } else { fallback }
}

#[cfg(test)]
mod tests {
    use super::Preferences;

    #[test]
    fn popup_opacity_uses_window_setting_even_with_legacy_menu_opacity() {
        let prefs: Preferences = serde_json::from_str(
            r#"{"window_opacity":40,"sidebar_opacity":90,"context_menu_background_opacity":0.8}"#,
        ).unwrap();
        assert_eq!(super::super::context_menu_appearance::appearance(&prefs).background_opacity, 0.4);
    }

    #[test]
    fn old_settings_receive_context_menu_defaults_and_values_round_trip() {
        let mut prefs: Preferences = serde_json::from_str("{}").unwrap();
        assert_eq!(prefs.animation_preference, super::AnimationPreference::SystemDefault);
        assert!(prefs.context_menu_blur_enabled);
        assert_eq!(prefs.context_menu_blur_size, 6.0);
        assert_eq!(prefs.context_menu_blur_passes, 4);
        assert_eq!(prefs.context_menu_blur_vibrancy, 0.12);
        assert_eq!(prefs.context_menu_blur_noise, 0.035);
        prefs.context_menu_blur_size = 11.0;
        prefs.context_menu_blur_passes = 7;
        prefs.animation_preference = super::AnimationPreference::Disabled;
        let restored: Preferences = serde_json::from_str(&serde_json::to_string(&prefs).unwrap()).unwrap();
        assert_eq!(restored.context_menu_blur_size, 11.0);
        assert_eq!(restored.context_menu_blur_passes, 7);
        assert_eq!(restored.animation_preference, super::AnimationPreference::Disabled);
    }

    #[test]
    fn menu_blur_preferences_are_clamped_to_supported_ranges() {
        let mut prefs = Preferences::default();
        prefs.context_menu_blur_size = f32::NAN;
        prefs.context_menu_blur_passes = 99;
        prefs.context_menu_blur_vibrancy = 2.0;
        prefs.context_menu_blur_noise = -1.0;
        prefs.sanitize_context_menu_appearance();
        assert_eq!(prefs.context_menu_blur_size, 6.0);
        assert_eq!(prefs.context_menu_blur_passes, 8);
        assert_eq!(prefs.context_menu_blur_vibrancy, 1.0);
        assert_eq!(prefs.context_menu_blur_noise, 0.0);
    }
}
