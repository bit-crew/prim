//! El theme: colores y fuentes del proyecto.
//!
//! Se resuelve en este orden:
//!
//! 1. `<proyecto>/.harness/theme.yaml` — el override del proyecto (gana).
//! 2. El default que viene con el harness.
//!
//! Los roles son los que usa D2 y las plantillas: `background`, `surface`,
//! `text`, `muted` y `accent`.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// El theme por defecto, embebido en el binario.
const DEFAULT_THEME: &str = include_str!("../../../theme/theme.yaml");

/// Las fuentes del theme.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Font {
    /// La familia de la marca.
    pub family: String,
    /// La pila de monospace del sistema, para cuando la fuente no está.
    pub fallback: String,
    /// El archivo de la fuente, relativo al theme. Opcional.
    #[serde(default)]
    pub regular: Option<String>,
}

/// Una paleta: un color por rol.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Palette {
    /// El fondo del lienzo.
    pub background: String,
    /// El relleno de las formas.
    pub surface: String,
    /// El texto principal.
    pub text: String,
    /// El texto secundario.
    pub muted: String,
    /// El color de acento: bordes y énfasis.
    pub accent: String,
}

/// Las formas: lo que no se permite en el material visual.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct Shape {
    /// El radio de las esquinas.
    #[serde(default)]
    pub radius: u32,
    /// Si se permiten sombras.
    #[serde(default)]
    pub shadow: bool,
    /// Si se permiten degradados.
    #[serde(default)]
    pub gradient: bool,
}

/// El theme completo.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Theme {
    /// Las fuentes.
    pub font: Font,
    /// Las paletas, por nombre (`light`, `dark`).
    pub palettes: BTreeMap<String, Palette>,
    /// Las formas.
    #[serde(default)]
    pub shape: Shape,
}

impl Theme {
    /// El theme por defecto, embebido.
    pub fn default_theme() -> Result<Theme, String> {
        serde_yaml::from_str(DEFAULT_THEME).map_err(|e| format!("theme por defecto inválido: {e}"))
    }

    /// El theme que aplica en un directorio: el override del proyecto si
    /// existe, si no el default.
    pub fn resolve(from: &Path) -> (Theme, Option<PathBuf>) {
        if let Some(path) = find_override(from) {
            if let Ok(text) = std::fs::read_to_string(&path) {
                if let Ok(theme) = serde_yaml::from_str::<Theme>(&text) {
                    return (theme, Some(path));
                }
            }
        }
        (
            Theme::default_theme().unwrap_or_else(|_| Theme {
                font: Font {
                    family: "monospace".to_string(),
                    fallback: "monospace".to_string(),
                    regular: None,
                },
                palettes: BTreeMap::new(),
                shape: Shape::default(),
            }),
            None,
        )
    }

    /// La paleta de un nombre, o la primera si no existe.
    pub fn palette(&self, name: &str) -> Option<&Palette> {
        self.palettes.get(name)
    }

    /// El archivo de la fuente, si el theme lo declara y el archivo existe.
    ///
    /// Se busca junto al theme, en su carpeta `fonts/` y en las fuentes que
    /// instala el harness.
    pub fn font_file(&self, theme_path: Option<&Path>) -> Option<PathBuf> {
        let name = self.font.regular.as_ref()?;
        if let Some(dir) = theme_path.and_then(|p| p.parent()) {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
            let candidate = dir.join("fonts").join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        let installed = harness_dir()?.join("fonts").join(name);
        installed.is_file().then_some(installed)
    }
}

/// El directorio donde el harness deja sus archivos.
fn harness_dir() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    Some(PathBuf::from(home).join(".local/share/prim/harness"))
}

/// El override del proyecto: `.harness/theme.yaml`, buscando hacia arriba.
fn find_override(from: &Path) -> Option<PathBuf> {
    let mut dir = Some(from);
    while let Some(current) = dir {
        let candidate = current.join(".harness").join("theme.yaml");
        if candidate.is_file() {
            return Some(candidate);
        }
        dir = current.parent();
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_theme_has_both_palettes() {
        let theme = Theme::default_theme().expect("theme por defecto");
        assert!(theme.palette("light").is_some());
        assert!(theme.palette("dark").is_some());
        assert_eq!(theme.shape.radius, 0);
        assert!(!theme.shape.shadow);
        assert!(!theme.shape.gradient);
    }

    #[test]
    fn a_project_override_wins() {
        let root = std::env::temp_dir().join(format!("visual_theme_{}", std::process::id()));
        let dir = root.join("sub");
        std::fs::create_dir_all(dir.join(".harness")).expect("dir");
        std::fs::write(
            dir.join(".harness/theme.yaml"),
            "font:\n  family: Test\n  fallback: mono\npalettes:\n  light:\n    background: \"#000000\"\n    surface: \"#111111\"\n    text: \"#222222\"\n    muted: \"#333333\"\n    accent: \"#444444\"\nshape:\n  radius: 0\n  shadow: false\n  gradient: false\n",
        )
        .expect("archivo");
        let (theme, path) = Theme::resolve(&dir);
        assert_eq!(theme.font.family, "Test");
        assert!(path.is_some());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn without_an_override_the_default_applies() {
        let root = std::env::temp_dir().join(format!("visual_theme_none_{}", std::process::id()));
        std::fs::create_dir_all(&root).expect("dir");
        let (theme, path) = Theme::resolve(&root);
        assert_eq!(theme.font.family, "Courier Prime");
        assert!(path.is_none());
        let _ = std::fs::remove_dir_all(&root);
    }
}
