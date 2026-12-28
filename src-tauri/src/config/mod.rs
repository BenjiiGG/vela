//! Preferencias del usuario. Se guardan en SQLite como un único JSON; los
//! campos nuevos toman su valor por defecto al leer versiones antiguas.

use serde::{Deserialize, Serialize};

use crate::errors::{Result, VelaError};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub general: General,
    pub appearance: Appearance,
    pub playback: Playback,
    pub performance: Performance,
    /// Addons cuya integración con VELA está desactivada.
    pub disabled_providers: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct General {
    pub start_fullscreen: bool,
    /// Busca versiones nuevas de los addons al abrir. Nunca las instala.
    pub check_updates: bool,
}

impl Default for General {
    fn default() -> Self {
        Self {
            start_fullscreen: false,
            check_updates: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Appearance {
    pub accent: String,
    pub reduce_motion: bool,
    /// Escala de la interfaz en porcentaje.
    pub scale: u16,
    pub card_size: CardSize,
    pub tv_mode: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CardSize {
    Small,
    Medium,
    Large,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Playback {
    /// Pasa a pantalla completa al empezar un vídeo.
    pub fullscreen: bool,
    pub hardware_decoding: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Performance {
    /// Minutos durante los que una carpeta se da por buena sin refrescarla.
    pub directory_ttl_minutes: u32,
    pub image_cache_mb: u32,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            accent: "#8B9DFF".into(),
            reduce_motion: false,
            scale: 100,
            card_size: CardSize::Medium,
            tv_mode: false,
        }
    }
}

impl Default for Playback {
    fn default() -> Self {
        Self {
            fullscreen: true,
            hardware_decoding: true,
        }
    }
}

impl Default for Performance {
    fn default() -> Self {
        Self {
            directory_ttl_minutes: 30,
            image_cache_mb: 512,
        }
    }
}

impl Settings {
    pub fn validate(&self) -> Result<()> {
        let invalid = |message: &str| Err(VelaError::InvalidInput(message.into()));
        let accent = self.appearance.accent.as_bytes();
        if accent.len() != 7 || accent[0] != b'#' || !accent[1..].iter().all(u8::is_ascii_hexdigit)
        {
            return invalid("El color de acento debe tener el formato #RRGGBB.");
        }
        if !(75..=200).contains(&self.appearance.scale) {
            return invalid("El tamaño de la interfaz debe estar entre 75 % y 200 %.");
        }
        if !(32..=20_480).contains(&self.performance.image_cache_mb) {
            return invalid("La caché de imágenes debe ocupar entre 32 MB y 20 GB.");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_or_partial_settings_still_load() {
        let settings: Settings = serde_json::from_str(
            r#"{"kodi":{"port":9191},"general":{"startFullscreen":true},"antiguo":1}"#,
        )
        .unwrap_or_default();
        assert!(settings.general.start_fullscreen);
        assert_eq!(settings.appearance, Appearance::default());
    }

    #[test]
    fn rejects_bad_values() {
        let with = |change: fn(&mut Settings)| {
            let mut settings = Settings::default();
            change(&mut settings);
            settings.validate()
        };
        assert!(with(|_| {}).is_ok());
        assert!(with(|s| s.appearance.accent = "red;}".into()).is_err());
        assert!(with(|s| s.appearance.scale = 10).is_err());
        assert!(with(|s| s.performance.image_cache_mb = 0).is_err());
    }
}
