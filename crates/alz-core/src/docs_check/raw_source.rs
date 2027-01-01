//! DOC106: raw sources (spec §9.5 "Raw sources"), told by the extension or by the first 16 bytes.

/// The kind of raw source a finding names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Pdf,
    Image,
    AudioOrVideo,
    Office,
    Archive,
    Transcript,
}

impl Kind {
    /// The words of the finding.
    pub(super) const fn label(self) -> &'static str {
        match self {
            Self::Pdf => "PDF",
            Self::Image => "image",
            Self::AudioOrVideo => "audio or video",
            Self::Office => "office file",
            Self::Archive => "archive",
            Self::Transcript => "transcript or mail",
        }
    }
}

const OFFICE: [&str; 14] = [
    "doc", "docx", "odt", "rtf", "pages", "epub", "ppt", "pptx", "odp", "key", "xls", "xlsx",
    "ods", "numbers",
];
const IMAGE: [&str; 11] = [
    "png", "jpg", "jpeg", "gif", "webp", "bmp", "tif", "tiff", "heic", "heif", "avif",
];
const AUDIO_OR_VIDEO: [&str; 14] = [
    "mp3", "m4a", "wav", "ogg", "oga", "opus", "flac", "aac", "mp4", "m4v", "mov", "avi", "mkv",
    "webm",
];
const TRANSCRIPT: [&str; 5] = ["vtt", "srt", "eml", "msg", "mbox"];
const ARCHIVE: [&str; 6] = ["zip", "7z", "rar", "tar", "gz", "tgz"];

/// The kind the file name's extension says, ignoring ASCII case. A name that is only an extension
/// (`.pdf`) has none.
pub(super) fn by_name(path: &str) -> Option<Kind> {
    let (stem, extension) = path.rsplit('/').next()?.rsplit_once('.')?;
    let listed = |extensions: &[&str]| {
        extensions
            .iter()
            .any(|known| extension.eq_ignore_ascii_case(known))
    };
    if stem.is_empty() {
        None
    } else if extension.eq_ignore_ascii_case("pdf") {
        Some(Kind::Pdf)
    } else if listed(&OFFICE) {
        Some(Kind::Office)
    } else if listed(&IMAGE) {
        Some(Kind::Image)
    } else if listed(&AUDIO_OR_VIDEO) {
        Some(Kind::AudioOrVideo)
    } else if listed(&TRANSCRIPT) {
        Some(Kind::Transcript)
    } else if listed(&ARCHIVE) {
        Some(Kind::Archive)
    } else {
        None
    }
}

/// The brands of an `ftyp` box that name a still image (HEIC and AVIF); any other brand is video
/// or audio.
const IMAGE_BRANDS: [&[u8]; 6] = [b"heic", b"heix", b"mif1", b"msf1", b"avif", b"avis"];

/// The kind the first bytes of a file say.
pub(super) fn by_content(head: &[u8]) -> Option<Kind> {
    let starts = |signature: &[u8]| head.starts_with(signature);
    if starts(b"%PDF-") {
        Some(Kind::Pdf)
    } else if starts(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A])
        || starts(&[0xFF, 0xD8, 0xFF])
        || starts(b"GIF87a")
        || starts(b"GIF89a")
        || starts(&[0x49, 0x49, 0x2A, 0x00])
        || starts(&[0x4D, 0x4D, 0x00, 0x2A])
    {
        Some(Kind::Image)
    } else if starts(b"RIFF") {
        Some(if head.get(8..12) == Some(b"WEBP".as_slice()) {
            Kind::Image
        } else {
            Kind::AudioOrVideo
        })
    } else if head.get(4..8) == Some(b"ftyp".as_slice()) {
        Some(
            if head
                .get(8..12)
                .is_some_and(|brand| IMAGE_BRANDS.contains(&brand))
            {
                Kind::Image
            } else {
                Kind::AudioOrVideo
            },
        )
    } else if starts(b"OggS") || starts(b"fLaC") || starts(b"ID3") {
        Some(Kind::AudioOrVideo)
    } else if starts(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]) {
        Some(Kind::Office)
    } else if starts(&[0x50, 0x4B, 0x03, 0x04])
        || starts(&[0x1F, 0x8B])
        || starts(&[0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C])
        || starts(b"Rar!\x1A\x07")
    {
        Some(Kind::Archive)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{Kind, by_content, by_name};

    #[test]
    fn the_extension_names_the_kind_ignoring_ascii_case() {
        let kinds: Vec<_> = [
            "docs/kickoff.PDF",
            "a/b.docx",
            "diagram.Png",
            "call.mp4",
            "call.VTT",
            "bundle.tgz",
        ]
        .map(by_name)
        .into();
        assert_eq!(
            kinds,
            vec![
                Some(Kind::Pdf),
                Some(Kind::Office),
                Some(Kind::Image),
                Some(Kind::AudioOrVideo),
                Some(Kind::Transcript),
                Some(Kind::Archive)
            ]
        );
    }

    #[test]
    fn svg_text_csv_json_and_html_are_not_raw_sources() {
        for name in [
            "a.svg", "a.txt", "a.csv", "a.json", "a.html", "Makefile", ".pdf",
        ] {
            assert_eq!(by_name(name), None, "{name}");
        }
    }

    #[test]
    fn the_first_bytes_name_the_kind_when_the_name_does_not() {
        assert_eq!(by_content(b"%PDF-1.7"), Some(Kind::Pdf));
        assert_eq!(
            by_content(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]),
            Some(Kind::Image)
        );
        assert_eq!(by_content(&[0xFF, 0xD8, 0xFF, 0xE0]), Some(Kind::Image));
        assert_eq!(by_content(b"GIF89a"), Some(Kind::Image));
        assert_eq!(by_content(b"RIFF\0\0\0\0WEBPVP8 "), Some(Kind::Image));
        assert_eq!(
            by_content(b"RIFF\0\0\0\0WAVEfmt "),
            Some(Kind::AudioOrVideo)
        );
        assert_eq!(by_content(b"\0\0\0\x18ftypmp42"), Some(Kind::AudioOrVideo));
        assert_eq!(by_content(b"\0\0\0\x18ftypheic"), Some(Kind::Image));
        assert_eq!(by_content(b"OggS\0"), Some(Kind::AudioOrVideo));
        assert_eq!(by_content(b"ID3\x04"), Some(Kind::AudioOrVideo));
        assert_eq!(by_content(b"PK\x03\x04"), Some(Kind::Archive));
        assert_eq!(
            by_content(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]),
            Some(Kind::Office)
        );
        assert_eq!(by_content(&[0x1F, 0x8B, 0x08]), Some(Kind::Archive));
        assert_eq!(
            by_content(&[0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C]),
            Some(Kind::Archive)
        );
        assert_eq!(by_content(b"Rar!\x1A\x07\0"), Some(Kind::Archive));
    }

    #[test]
    fn plain_text_and_short_input_are_no_raw_source() {
        for head in [&b"# Title\n"[..], b"", b"PK", b"Rar!", b"{\"a\": 1}"] {
            assert_eq!(by_content(head), None, "{head:?}");
        }
    }
}
