use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::config::{DelimitersConfig, TemplatesConfig};
use super::sanitize::{sanitize_path, sanitize_segment};

/// Datos de una pista necesarios para renderizar cualquiera de las 4
/// plantillas del spec. Los campos son `Option`/`Vec` porque cada plantilla
/// usa un subconjunto distinto de placeholders.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TrackContext {
    pub artists: Vec<String>,
    pub album_artists: Vec<String>,
    pub album_title: Option<String>,
    pub track_title: String,
    pub album_track_num: Option<u32>,
    pub track_volume_num: Option<u32>,
    pub explicit: bool,
    pub playlist_name: Option<String>,
    pub list_pos: Option<u32>,
    pub mix_name: Option<String>,
}

fn explicit_marker(explicit: bool) -> String {
    if explicit {
        " [Explicit]".to_string()
    } else {
        String::new()
    }
}

/// Construye el mapa completo de placeholders soportados por el spec.
/// Se calculan todos a la vez (aunque una plantilla dada solo use un
/// subconjunto) para poder reutilizar la misma función tanto en los 4
/// renderers fijos como en la vista previa de una plantilla arbitraria.
///
/// Cada valor se sanea (`sanitize_segment`) **antes** de insertarse en el
/// mapa, no después de renderizar. Si un título trae un `/` (o cualquier
/// otro carácter ilegal) y se saneara recién al final sobre la ruta ya
/// unida, ese `/` se confundiría con un separador de directorio insertado
/// por la plantilla. Saneando el valor en origen se evita el problema sin
/// depender de que el renderizado final vuelva a partir por `/`.
fn build_map(delims: &DelimitersConfig, ctx: &TrackContext) -> HashMap<&'static str, String> {
    let mut map = HashMap::new();
    map.insert(
        "artist_name",
        sanitize_segment(&ctx.artists.join(&delims.filename_delimiter_artist)),
    );
    map.insert(
        "album_artist",
        sanitize_segment(
            &ctx.album_artists
                .join(&delims.filename_delimiter_album_artist),
        ),
    );
    map.insert(
        "album_title",
        sanitize_segment(&ctx.album_title.clone().unwrap_or_default()),
    );
    map.insert("track_title", sanitize_segment(&ctx.track_title));
    map.insert(
        "album_track_num",
        ctx.album_track_num.map(|n| n.to_string()).unwrap_or_default(),
    );
    map.insert(
        "track_volume_num_optional",
        ctx.track_volume_num
            .map(|v| format!("{v}-"))
            .unwrap_or_default(),
    );
    map.insert("album_explicit", explicit_marker(ctx.explicit));
    map.insert("track_explicit", explicit_marker(ctx.explicit));
    map.insert(
        "playlist_name",
        sanitize_segment(&ctx.playlist_name.clone().unwrap_or_default()),
    );
    map.insert(
        "list_pos",
        ctx.list_pos.map(|n| n.to_string()).unwrap_or_default(),
    );
    map.insert(
        "mix_name",
        sanitize_segment(&ctx.mix_name.clone().unwrap_or_default()),
    );
    map
}

fn apply(template: &str, map: &HashMap<&'static str, String>) -> String {
    let mut out = template.to_string();
    for (key, value) in map {
        out = out.replace(&format!("{{{key}}}"), value);
    }
    out
}

/// Renderiza y sanea una plantilla arbitraria contra un contexto — usada
/// tanto por los 4 renderers de abajo como por la vista previa en vivo que
/// la GUI de Ajustes ofrece al editar `config.toml`.
pub fn render_template(
    template: &str,
    delims: &DelimitersConfig,
    ctx: &TrackContext,
) -> String {
    let map = build_map(delims, ctx);
    sanitize_path(&apply(template, &map))
}

pub fn render_album_path(templates: &TemplatesConfig, delims: &DelimitersConfig, ctx: &TrackContext) -> String {
    render_template(&templates.format_album, delims, ctx)
}

pub fn render_track_path(templates: &TemplatesConfig, delims: &DelimitersConfig, ctx: &TrackContext) -> String {
    render_template(&templates.format_track, delims, ctx)
}

pub fn render_playlist_path(templates: &TemplatesConfig, delims: &DelimitersConfig, ctx: &TrackContext) -> String {
    render_template(&templates.format_playlist, delims, ctx)
}

pub fn render_mix_path(templates: &TemplatesConfig, delims: &DelimitersConfig, ctx: &TrackContext) -> String {
    render_template(&templates.format_mix, delims, ctx)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::path_router::config::AppConfig;

    fn sample_ctx() -> TrackContext {
        TrackContext {
            artists: vec!["Pink Floyd".to_string()],
            album_artists: vec!["Pink Floyd".to_string()],
            album_title: Some("The Wall".to_string()),
            track_title: "Another Brick in the Wall".to_string(),
            album_track_num: Some(1),
            track_volume_num: None,
            explicit: false,
            playlist_name: Some("Favoritos".to_string()),
            list_pos: Some(3),
            mix_name: Some("Rock Clásico".to_string()),
        }
    }

    #[test]
    fn renders_album_template_from_spec() {
        let cfg = AppConfig::defaults();
        let path = render_album_path(&cfg.templates, &cfg.delimiters, &sample_ctx());
        assert_eq!(
            path,
            "Pink Floyd/The Wall/1. Pink Floyd - Another Brick in the Wall"
        );
    }

    #[test]
    fn renders_track_template_from_spec() {
        let cfg = AppConfig::defaults();
        let path = render_track_path(&cfg.templates, &cfg.delimiters, &sample_ctx());
        assert_eq!(path, "Tracks/Pink Floyd - Another Brick in the Wall");
    }

    #[test]
    fn renders_playlist_template_from_spec() {
        let cfg = AppConfig::defaults();
        let path = render_playlist_path(&cfg.templates, &cfg.delimiters, &sample_ctx());
        assert_eq!(
            path,
            "Playlists/Favoritos/3. Pink Floyd - Another Brick in the Wall"
        );
    }

    #[test]
    fn renders_mix_template_from_spec() {
        let cfg = AppConfig::defaults();
        let path = render_mix_path(&cfg.templates, &cfg.delimiters, &sample_ctx());
        assert_eq!(path, "Mix/Rock Clásico/Pink Floyd - Another Brick in the Wall");
    }

    #[test]
    fn multiple_artists_are_joined_with_configured_delimiter() {
        let cfg = AppConfig::defaults();
        let mut ctx = sample_ctx();
        ctx.artists = vec!["David Gilmour".to_string(), "Roger Waters".to_string()];
        let path = render_track_path(&cfg.templates, &cfg.delimiters, &ctx);
        assert_eq!(
            path,
            "Tracks/David Gilmour, Roger Waters - Another Brick in the Wall"
        );
    }

    #[test]
    fn explicit_marker_is_appended_when_flagged() {
        let cfg = AppConfig::defaults();
        let mut ctx = sample_ctx();
        ctx.explicit = true;
        let path = render_track_path(&cfg.templates, &cfg.delimiters, &ctx);
        assert!(path.ends_with("[Explicit]"));
    }

    #[test]
    fn track_volume_prefixes_the_track_number_when_present() {
        let cfg = AppConfig::defaults();
        let mut ctx = sample_ctx();
        ctx.track_volume_num = Some(2);
        let path = render_album_path(&cfg.templates, &cfg.delimiters, &ctx);
        assert!(path.contains("/2-1. "));
    }

    #[test]
    fn illegal_characters_in_titles_are_sanitized_without_losing_separators() {
        let cfg = AppConfig::defaults();
        let mut ctx = sample_ctx();
        ctx.album_title = Some("Question: Why?".to_string());
        ctx.track_title = "A/B <Side>".to_string();
        let path = render_album_path(&cfg.templates, &cfg.delimiters, &ctx);
        assert!(!path.contains(['?', ':', '<', '>']));
        // Los '/' que separan directorios siguen intactos.
        assert_eq!(path.matches('/').count(), 2);
    }
}
