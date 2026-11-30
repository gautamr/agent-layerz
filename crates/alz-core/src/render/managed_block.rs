//! The block that alz keeps inside a file it does not own (`.gitignore`, `.gitattributes`; spec
//! §4.3): found between two marker lines, replaced whole, and every byte outside it kept. Text in,
//! text out; the writer reads and writes the file.

/// The marker lines of one kind of block.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Markers {
    /// The start lines a block can open with: the current name and any earlier one. Each is a
    /// prefix of the real line, which also holds a note after it.
    pub starts: &'static [&'static str],
    /// The end lines a block can close with.
    pub ends: &'static [&'static str],
}

impl Markers {
    /// `text` with its first block replaced by `block`, or with `block` added at the end. `block`
    /// is the whole block, its marker lines and the line feed that ends the last one included. A
    /// line feed is added before a new block when the text before it does not end with one.
    pub(crate) fn replaced(&self, text: &str, block: &str) -> String {
        let without = self.without(text);
        let separator = if without.is_empty() || without.ends_with('\n') {
            ""
        } else {
            "\n"
        };
        format!("{without}{separator}{block}")
    }

    /// `text` without its first block.
    ///
    /// The block is the first one found: from a start line to the next end line and the line end
    /// after it. A carriage return before that line feed belongs to the line end, so a block in
    /// a file checked out with CR LF line ends is found and removed whole. Every other byte
    /// stays.
    pub(crate) fn without(&self, text: &str) -> String {
        self.span(text).map_or_else(
            || text.to_owned(),
            |(from, to)| {
                format!(
                    "{}{}",
                    text.get(..from).unwrap_or_default(),
                    text.get(to..).unwrap_or_default()
                )
            },
        )
    }

    /// Where the first block lies: the byte of its start marker and the byte after its end line,
    /// line end included. A start with no end after its own line is skipped.
    fn span(&self, text: &str) -> Option<(usize, usize)> {
        markers(text, 0, self.starts).find_map(|(from, _)| {
            let line_end = text
                .get(from..)?
                .find('\n')?
                .checked_add(from)?
                .checked_add(1)?;
            let (at, marker) = markers(text, line_end, self.ends).next()?;
            let after = at.checked_add(marker.len())?;
            let rest = text.get(after..)?;
            let to = if rest.starts_with("\r\n") {
                after.checked_add(2)?
            } else if rest.starts_with('\n') {
                after.checked_add(1)?
            } else {
                after
            };
            Some((from, to))
        })
    }
}

/// The offsets at or after `from` where one of `markers` starts, with the marker, in order.
fn markers<'a>(
    text: &'a str,
    from: usize,
    markers: &'a [&'a str],
) -> impl Iterator<Item = (usize, &'a str)> + 'a {
    text.char_indices()
        .map(|(at, _)| at)
        .skip_while(move |at| *at < from)
        .filter_map(move |at| {
            let rest = text.get(at..)?;
            markers
                .iter()
                .find(|marker| rest.starts_with(**marker))
                .map(|marker| (at, *marker))
        })
}
