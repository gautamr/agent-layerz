//! The path style of the platform alz was built for (decision-53, TASK-175.6). `alz-core` takes
//! the style as a value and never asks which platform it runs on; this is the one place that
//! chooses it, so the rest of alz-io reads operating-system text through [`absolute_path`].

use alz_core::path::{AbsolutePath, PathStyle};

/// `Windows` in a Windows build, `Unix` everywhere else.
pub(crate) const NATIVE: PathStyle = if cfg!(windows) {
    PathStyle::Windows
} else {
    PathStyle::Unix
};

/// `text`, which the operating system gave, as an absolute path of this platform, or `None` when
/// it is not one.
pub(crate) fn absolute_path(text: &str) -> Option<AbsolutePath> {
    AbsolutePath::parse(text, NATIVE).ok()
}

#[cfg(test)]
mod tests {
    use super::{NATIVE, absolute_path};
    use alz_core::path::PathStyle;

    #[test]
    fn the_native_style_is_the_one_of_the_build() {
        assert_eq!(NATIVE == PathStyle::Windows, cfg!(windows));
    }

    #[test]
    fn text_is_read_in_the_native_style() {
        let (absolute, relative) = if cfg!(windows) {
            (r"C:\Users\p", "Users")
        } else {
            ("/home/p", "home")
        };
        assert!(absolute_path(absolute).is_some());
        assert!(absolute_path(relative).is_none());
        assert!(absolute_path("").is_none());
    }
}
