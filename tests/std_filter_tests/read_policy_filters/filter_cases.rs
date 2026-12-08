//! The file-reading filter case table.
//!
//! The table is split from the policy harness so each file stays under the
//! module-size cap; `mod.rs` re-exports the cases so every `super::` path in
//! the child suites resolves unchanged.

/// One file-reading filter, addressed through the template call it registers.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FilterCase {
    /// Registered filter name, which also names each rendered template.
    pub(super) name: &'static str,
    /// Positional arguments the filter requires, without the parentheses.
    pub(super) positional: &'static str,
    /// Expected render for the `file` fixture (contents `data`) when the
    /// caller opts into following a symlink to it.
    pub(super) followed: &'static str,
    /// Expected render for the `exact.bin` fixture (`12345`) read at exactly
    /// its own length.
    pub(super) exact: &'static str,
    /// Expected render for an empty file read at a one-byte limit.
    pub(super) empty: &'static str,
    /// Expected render for the `sub/inner.txt` fixture (contents `inner`).
    pub(super) inner: &'static str,
    /// Expected render for the `sub/file` fixture (contents `linked\nparent`),
    /// which a `..` behind the `alias` link names.
    pub(super) linked: &'static str,
}

impl FilterCase {
    /// The template that reads `path` through this filter.
    pub(super) fn template(self) -> String {
        self.render(self.positional)
    }

    /// The template that reads `path` through this filter with `kwargs`.
    pub(super) fn template_with(self, kwargs: &str) -> String {
        let arguments = if self.positional.is_empty() {
            kwargs.to_owned()
        } else {
            format!("{}, {kwargs}", self.positional)
        };
        self.render(&arguments)
    }

    /// Wrap `arguments` in a template that pipes `path` through this filter.
    fn render(self, arguments: &str) -> String {
        if arguments.is_empty() {
            format!("{{{{ path | {} }}}}", self.name)
        } else {
            format!("{{{{ path | {}({arguments}) }}}}", self.name)
        }
    }

    /// A template name unique to this filter and `suffix`.
    pub(super) fn name_for(self, suffix: &str) -> String {
        format!("{}_{suffix}", self.name)
    }
}

/// The `contents` filter, which renders UTF-8 text.
pub(crate) const CONTENTS: FilterCase = FilterCase {
    name: "contents",
    positional: "",
    followed: "data",
    exact: "12345",
    empty: "",
    inner: "inner",
    linked: "linked\nparent",
};

/// The `linecount` filter, which counts lines in UTF-8 text.
pub(crate) const LINECOUNT: FilterCase = FilterCase {
    name: "linecount",
    positional: "",
    followed: "1",
    exact: "1",
    empty: "0",
    inner: "1",
    linked: "2",
};

/// The `hash` filter, which hashes raw bytes with the default algorithm.
pub(crate) const HASH: FilterCase = FilterCase {
    name: "hash",
    positional: "'sha256'",
    followed: "3a6eb0790f39ac87c94f3856b2dd2c5d110e6811602261a9a923d3bb23adc8b7",
    exact: "5994471abb01112afcc18159f6cc74b4f511b99806da59b3caf5a9c173cacfc5",
    empty: "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
    inner: "33bf6fbd7cd8379785a21e233d8e09f824e7bab459168a96312c1c882c1d7e1f",
    linked: "e6487c5f24c9b6c470cdefc1f7442b9b113de64d1ab559b31616332fb3772270",
};

/// The `digest` filter, which renders the requested prefix of a hash.
pub(crate) const DIGEST: FilterCase = FilterCase {
    name: "digest",
    positional: "8, 'sha256'",
    followed: "3a6eb079",
    exact: "5994471a",
    empty: "e3b0c442",
    inner: "33bf6fbd",
    linked: "e6487c5f",
};
