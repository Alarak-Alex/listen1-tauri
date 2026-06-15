use lofty::file::TaggedFileExt;
use serde::Serialize;
use std::path::Path;

#[derive(Debug, Serialize)]
pub struct AudioTags {
    pub title: String,
    pub album: String,
    pub artist: Vec<String>,
    pub picture: Option<Vec<u8>>,
    pub picture_mime: Option<String>,
    pub lyrics: Option<String>,
    pub error: Option<String>,
}

pub fn read_audio_tags(file_path: &str) -> AudioTags {
    let path = Path::new(file_path);
    let file_name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Unknown")
        .to_string();

    match lofty::read_from_path(file_path) {
        Ok(tagged_file) => {
            let all_tags: Vec<&lofty::tag::Tag> = tagged_file.tags().iter().collect();

            // Extract metadata from first available tag
            let (title, album, artist) = all_tags
                .iter()
                .find_map(|tag| {
                    let title = tag
                        .get_string(&lofty::tag::ItemKey::TrackTitle)
                        .map(|s| s.to_string());
                    let album = tag
                        .get_string(&lofty::tag::ItemKey::AlbumTitle)
                        .map(|s| s.to_string());
                    let artist: Vec<String> = tag
                        .get_strings(&lofty::tag::ItemKey::TrackArtist)
                        .map(|s| s.to_string())
                        .collect();
                    title.map(|t| (t, album.unwrap_or_default(), artist))
                })
                .unwrap_or_else(|| (file_name.clone(), String::new(), vec![]));

            // Read picture from any tag
            let (picture, picture_mime) = {
                let mut pic = (None, None);
                for tag in &all_tags {
                    if let Some(first_pic) = tag.pictures().first() {
                        pic = (
                            Some(first_pic.data().to_vec()),
                            Some(
                                first_pic
                                    .mime_type()
                                    .map(|m| m.to_string())
                                    .unwrap_or_else(|| "image/jpeg".to_string()),
                            ),
                        );
                        break;
                    }
                }
                pic
            };

            // Try to find lyrics from LRC file
            let lyrics = {
                let lrc_path = path.with_extension("lrc");
                if lrc_path.exists() {
                    std::fs::read_to_string(&lrc_path).ok()
                } else {
                    None
                }
            };

            AudioTags {
                title,
                album,
                artist,
                picture,
                picture_mime,
                lyrics,
                error: None,
            }
        }
        Err(e) => AudioTags {
            title: file_name,
            album: String::new(),
            artist: vec![],
            picture: None,
            picture_mime: None,
            lyrics: None,
            error: Some(format!("{:?}", e)),
        },
    }
}
