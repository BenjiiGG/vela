//! De lo que devuelve un addon al modelo común.

use sha2::{Digest, Sha256};

use super::raw::RawItem;
use crate::models::{CastMember, MediaItem, MediaKind, PlayMode, Resume};
use crate::services::images;

const MAX_CAST: usize = 24;

pub fn non_empty(text: String) -> Option<String> {
    (!text.is_empty()).then_some(text)
}

/// Identificador estable y seguro para usar como clave.
pub fn stable_id(provider: &str, path: &str) -> String {
    let digest = Sha256::digest(format!("{provider}\n{path}").as_bytes());
    digest[..12]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Quita las etiquetas de formato de Kodi (`[COLOR red]`, `[B]`...) y deja
/// intactos los corchetes que forman parte del texto, como `[1080p]`.
pub fn clean_text(text: &str) -> String {
    const TAGS: [&str; 7] = [
        "B",
        "I",
        "LIGHT",
        "UPPERCASE",
        "LOWERCASE",
        "CAPITALIZE",
        "COLOR",
    ];
    let mut clean = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('[') {
        clean.push_str(&rest[..start]);
        rest = &rest[start..];
        let Some(end) = rest.find(']') else { break };
        // `[[COLOR red]a]`: el primer corchete es texto y dentro hay otro.
        if let Some(inner) = rest[1..end].rfind('[') {
            clean.push_str(&rest[..=inner]);
            rest = &rest[inner + 1..];
            continue;
        }
        let tag = rest[1..end].trim_start_matches('/');
        let name = tag.split(' ').next().unwrap_or_default();
        let has_argument = tag.len() > name.len();
        if name == "CR" && !has_argument {
            clean.push('\n');
        } else if !(TAGS.contains(&name) && (!has_argument || name == "COLOR")) {
            clean.push_str(&rest[..=end]);
        }
        rest = &rest[end + 1..];
    }
    clean.push_str(rest);
    clean
        .lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_owned()
}

/// Deja la imagen en una ruta que VELA puede cargar, o `None` si es uno de los
/// iconos genéricos de Kodi, que no aportan nada en una tarjeta.
pub fn image(raw: &str) -> Option<String> {
    images::unwrap_kodi_url(raw)
        .filter(|source| source.starts_with("http") || source.contains(['/', '\\']))
}

fn positive(value: i64) -> Option<u32> {
    u32::try_from(value).ok().filter(|value| *value > 0)
}

fn kind_of(raw: &RawItem, is_folder: bool) -> MediaKind {
    match raw.kind.as_str() {
        "movie" => MediaKind::Movie,
        "tvshow" => MediaKind::Series,
        "season" => MediaKind::Season,
        "episode" => MediaKind::Episode,
        _ if raw.episode.is_some_and(|number| number > 0) => MediaKind::Episode,
        _ if is_folder => MediaKind::Folder,
        _ => MediaKind::Video,
    }
}

fn play_mode(raw: &RawItem, is_folder: bool) -> PlayMode {
    if is_folder {
        return PlayMode::None;
    }
    let is_playable = raw
        .customproperties
        .as_object()
        .and_then(|properties| {
            properties
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case("isplayable"))
        })
        .and_then(|(_, value)| value.as_str())
        .is_some_and(|value| value.eq_ignore_ascii_case("true"));
    if raw.file.starts_with("plugin://") && !is_playable {
        PlayMode::RunPlugin
    } else {
        PlayMode::Open
    }
}

/// Letras y cifras, sin mayúsculas ni tildes.
fn folded(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .filter(|letter| letter.is_alphanumeric())
        .map(|letter| match letter {
            'á' | 'à' | 'ä' | 'â' | 'ã' | 'å' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            other => other,
        })
        .collect()
}

pub fn media_item(provider: &str, raw: RawItem) -> Option<MediaItem> {
    if raw.file.is_empty() {
        return None;
    }
    let is_folder = raw.filetype == "directory";
    let kind = kind_of(&raw, is_folder);
    let play_mode = play_mode(&raw, is_folder);
    // `label` es lo que el addon quiere enseñar; `title` puede faltar. Pero si
    // es el mismo nombre sin tildes ni mayúsculas, se enseña el bien escrito.
    let [label, name] = [&raw.label, &raw.title].map(|text| clean_text(text).replace('\n', " "));
    let title = if label.is_empty() || folded(&label) == folded(&name) {
        name
    } else {
        label
    };
    if title.is_empty() {
        return None;
    }
    let art = raw.art;
    let first = |candidates: &[&Option<String>]| {
        candidates
            .iter()
            .filter_map(|candidate| candidate.as_deref())
            .find_map(image)
    };
    let year = positive(raw.year)
        .or_else(|| raw.premiered.get(..4)?.parse().ok())
        .filter(|year| (1870..2200).contains(year));
    Some(MediaItem {
        id: stable_id(provider, &raw.file),
        provider_id: provider.to_owned(),
        kind,
        play_mode,
        original_title: non_empty(clean_text(&raw.originaltitle)).filter(|name| *name != title),
        title,
        show_title: non_empty(clean_text(&raw.showtitle)),
        plot: [&raw.plot, &raw.outline]
            .into_iter()
            .find_map(|text| non_empty(clean_text(text))),
        year,
        runtime_seconds: positive(raw.runtime),
        rating: (raw.rating > 0.0 && raw.rating <= 10.0).then_some(raw.rating),
        genres: raw
            .genre
            .into_iter()
            .filter(|name| !name.is_empty())
            .collect(),
        directors: raw
            .director
            .into_iter()
            .filter(|name| !name.is_empty())
            .collect(),
        cast: raw
            .cast
            .into_iter()
            .filter(|member| !member.name.is_empty())
            .take(MAX_CAST)
            .map(|member| CastMember {
                name: member.name,
                role: member.role.and_then(non_empty),
                thumbnail: member.thumbnail.as_deref().and_then(image),
            })
            .collect(),
        trailer: non_empty(raw.trailer),
        season: raw.season.and_then(|number| u32::try_from(number).ok()),
        episode: raw.episode.and_then(positive),
        poster: first(&[&art.poster, &art.show_poster]),
        thumbnail: first(&[&art.thumb, &art.landscape, &Some(raw.thumbnail), &art.icon]),
        backdrop: first(&[&art.fanart, &art.show_fanart, &Some(raw.fanart)]),
        watched: raw.playcount > 0,
        resume: (raw.resume.position > 0.0 && raw.resume.total > 0.0).then_some(Resume {
            position: raw.resume.position,
            total: raw.resume.total,
        }),
        path: raw.file,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn removes_kodi_markup_but_keeps_real_brackets() {
        assert_eq!(
            clean_text("[COLOR 0xFF58D3F7]Novedades[/COLOR]"),
            "Novedades"
        );
        assert_eq!(
            clean_text("[COLOR gold][B]Ver[/B][/COLOR] [1080p]"),
            "Ver [1080p]"
        );
        assert_eq!(
            clean_text("[[COLOR yellow]?[/COLOR]] [[COLOR red]Torrent[/COLOR]]"),
            "[?] [Torrent]"
        );
        assert_eq!(clean_text("uno[CR]dos"), "uno\ndos");
        assert_eq!(clean_text("sin cerrar [COLOR red"), "sin cerrar [COLOR red");
        assert_eq!(clean_text("«Ñandú» [I]é[/I]"), "«Ñandú» é");
    }

    fn item(value: serde_json::Value) -> Option<MediaItem> {
        media_item("plugin.video.x", serde_json::from_value(value).ok()?)
    }

    #[test]
    fn tolerates_missing_and_broken_metadata() {
        let folder = item(json!({
            "label": "[B]Series[/B]", "file": "plugin://plugin.video.x/?a", "filetype": "directory",
            "type": "unknown", "season": -1, "episode": -1, "year": 0, "genre": null, "cast": "?",
            "art": { "thumb": "image://DefaultFolder.png/", "fanart": "" },
        }))
        .unwrap_or_else(|| panic!("elemento válido"));
        assert_eq!(folder.title, "Series");
        assert_eq!(folder.kind, MediaKind::Folder);
        assert_eq!(folder.play_mode, PlayMode::None);
        assert_eq!(
            (folder.season, folder.episode, folder.year),
            (None, None, None)
        );
        assert_eq!(folder.thumbnail, None);
    }

    #[test]
    fn chooses_how_to_play_from_is_playable() {
        let link =
            json!({ "label": "x", "file": "plugin://plugin.video.x/?p", "filetype": "file" });
        assert_eq!(
            item(link.clone()).map(|i| i.play_mode),
            Some(PlayMode::RunPlugin)
        );
        let mut playable = link;
        playable["customproperties"] = json!({ "isplayable": "true" });
        assert_eq!(item(playable).map(|i| i.play_mode), Some(PlayMode::Open));
        let local = json!({ "label": "x", "file": "D:\\v.mkv", "filetype": "file" });
        assert_eq!(item(local).map(|i| i.play_mode), Some(PlayMode::Open));
    }

    #[test]
    fn drops_items_without_path_or_name() {
        assert!(item(json!({ "label": "x", "file": "" })).is_none());
        assert!(item(json!({ "label": "[B][/B]", "file": "plugin://a/" })).is_none());
    }

    #[test]
    fn prefers_the_well_written_title() {
        let title = |label: &str, title: &str| {
            let raw = json!({ "file": "plugin://a/", "label": label, "title": title });
            media_item("a", serde_json::from_value(raw).unwrap_or_default()).map(|item| item.title)
        };
        let written = "El señor de los anillos: Las dos torres";
        assert_eq!(
            title("[B]el senor de los anillos las dos torres[/B]", written).as_deref(),
            Some(written)
        );
        assert_eq!(title("Ver ahora", written).as_deref(), Some("Ver ahora"));
        assert_eq!(title("Solo etiqueta", "").as_deref(), Some("Solo etiqueta"));
        assert_eq!(title("", ""), None);
    }

    #[test]
    fn ids_are_stable_and_distinct() {
        assert_eq!(stable_id("a", "b"), stable_id("a", "b"));
        assert_ne!(stable_id("a", "b"), stable_id("ab", ""));
    }
}
