//! Toolchain documents shared by the reader fixture matrix.
//!
//! Each case is a named constant rather than an indexed table entry: the
//! workspace denies `indexing_slicing`, and a named constant points a failure
//! at the exact document it describes.

/// The channel every valid fixture declares.
pub const CHANNEL: &str = "nightly-2030-01-02";

/// A plain table.
pub const PLAIN: &str = "[toolchain]\nchannel = \"nightly-2030-01-02\"\n";

/// Boundary whitespace around the table and the key.
pub const BOUNDARY_WHITESPACE: &str =
    "  [toolchain]  \n\tchannel   =   \"nightly-2030-01-02\"   \n";

/// Comments on their own lines and after a header, value and array.
pub const COMMENTS: &str = concat!(
    "# a leading comment\n",
    "[toolchain] # a table comment\n",
    "# another comment\n",
    "channel = \"nightly-2030-01-02\" # a trailing comment\n",
    "components = [\"rustfmt\"] # [a bracket in a comment]\n",
    "# a final comment\n",
);

/// A single-line components array.
pub const COMPONENTS_INLINE: &str = concat!(
    "[toolchain]\n",
    "channel = \"nightly-2030-01-02\"\n",
    "components = [\"rustfmt\", \"clippy\"]\n",
);

/// A multi-line components array and another ignored key.
pub const COMPONENTS_MULTILINE: &str = concat!(
    "[toolchain]\n",
    "channel = \"nightly-2030-01-02\"\n",
    "components = [\n",
    "  \"rustfmt\",\n",
    "  \"clippy\",\n",
    "]\n",
    "profile = \"minimal\"\n",
);

/// A CRLF checkout must read as its LF twin.
pub const CRLF: &str =
    "[toolchain]\r\nchannel = \"nightly-2030-01-02\"\r\ncomponents = [\"rustfmt\"]\r\n";

/// A channel in another table is ignored.
pub const CHANNEL_IN_ANOTHER_TABLE: &str = concat!(
    "[toolchain]\n",
    "channel = \"nightly-2030-01-02\"\n",
    "[other]\n",
    "channel = \"nightly-2040-01-01\"\n",
);

/// Brackets inside array strings are data, not array depth.
pub const QUOTED_BRACKETS: &str = concat!(
    "[toolchain]\n",
    "channel = \"nightly-2030-01-02\"\n",
    "extra = [\"[\"]\n",
    "other = [\"]\"]\n",
);

/// An escaped quote before a hash keeps the hash inside the string.
pub const ESCAPED_QUOTE_COMMENT: &str = concat!(
    "[toolchain]\n",
    "channel = \"nightly-2030-01-02\"\n",
    "extra = [\"a\\\"#b\"] # a real comment\n",
);

/// Other keys before and after the channel are ignored.
pub const OTHER_KEYS: &str = concat!(
    "[toolchain]\n",
    "profile = \"minimal\"\n",
    "channel = \"nightly-2030-01-02\"\n",
    "extra = [1, 2]\n",
);

/// No file exists at the requested path.
pub const MISSING: Option<&str> = None;

/// A table without a channel key.
pub const CHANNEL_LESS: Option<&str> = Some("[toolchain]\ncomponents = []\n");

/// A channel with no `[toolchain]` table around it.
pub const NO_TOOLCHAIN_TABLE: Option<&str> = Some("channel = \"nightly-2030-01-02\"\n");

/// Two `[toolchain]` tables.
pub const DUPLICATE_TABLE: Option<&str> = Some(concat!(
    "[toolchain]\n",
    "channel = \"nightly-2030-01-02\"\n",
    "[toolchain]\n",
    "profile = \"minimal\"\n",
));

/// Two channel keys in one table.
pub const DUPLICATE_CHANNEL: Option<&str> = Some(concat!(
    "[toolchain]\n",
    "channel = \"nightly-2030-01-02\"\n",
    "channel = \"nightly-2030-01-03\"\n",
));

/// A channel that exists only in another table.
pub const CHANNEL_ONLY_IN_ANOTHER_TABLE: Option<&str> =
    Some("[other]\nchannel = \"nightly-2030-01-02\"\n");

/// A second channel declared as an array is still a duplicate.
pub const DUPLICATE_CHANNEL_ARRAY: Option<&str> = Some(concat!(
    "[toolchain]\n",
    "channel = \"nightly-2030-01-02\"\n",
    "channel = [\n",
    "  \"nightly-2030-01-03\",\n",
    "]\n",
));

/// A multiline string that hides a toolchain table from the line reader.
pub const MULTILINE_STRING: Option<&str> = Some(concat!(
    "[other]\n",
    "note = \"\"\"\n",
    "[toolchain]\n",
    "channel = \"nightly-2030-01-02\"\n",
    "# \"\"\"\n",
));

/// A multiline string inside an ignored array, whose contents could close the
/// array early and expose a channel-looking line.
pub const MULTILINE_STRING_IN_ARRAY: Option<&str> = Some(concat!(
    "[toolchain]\n",
    "components = [\n",
    "  \"\"\"\n",
    "  ]\n",
    "  channel = \"nightly-2030-01-02\"\n",
    "  \"\"\",\n",
    "]\n",
));

/// A triple-quote sequence inside an ordinary quoted string, which is data.
pub const TRIPLE_QUOTE_IN_STRING: Option<&str> = Some(concat!(
    "[toolchain]\n",
    "channel = \"nightly-2030-01-02\"\n",
    "notes = [\n",
    "  \"'''\",\n",
    "]\n",
));

/// A dotted key, which this reader does not model.
pub const DOTTED_KEY: Option<&str> = Some("[toolchain]\nchannel.value = \"nightly-2030-01-02\"\n");

/// A single-quoted channel.
pub const SINGLE_QUOTED: Option<&str> = Some("[toolchain]\nchannel = 'nightly-2030-01-02'\n");

/// An unquoted channel.
pub const UNQUOTED: Option<&str> = Some("[toolchain]\nchannel = nightly-2030-01-02\n");

/// An empty channel.
pub const EMPTY: Option<&str> = Some("[toolchain]\nchannel = \"\"\n");

/// A stable channel rather than a dated nightly.
pub const STABLE: Option<&str> = Some("[toolchain]\nchannel = \"stable\"\n");

/// A nightly channel with no date.
pub const UNDATED_NIGHTLY: Option<&str> = Some("[toolchain]\nchannel = \"nightly\"\n");

/// A month outside 01-12.
pub const MONTH_OUT_OF_RANGE: Option<&str> =
    Some("[toolchain]\nchannel = \"nightly-2030-13-02\"\n");

/// A month of zero, outside 01-12.
pub const MONTH_ZERO: Option<&str> = Some("[toolchain]\nchannel = \"nightly-2030-00-02\"\n");

/// A day outside 01-31.
pub const DAY_OUT_OF_RANGE: Option<&str> = Some("[toolchain]\nchannel = \"nightly-2030-01-32\"\n");

/// A day of zero, outside 01-31.
pub const DAY_ZERO: Option<&str> = Some("[toolchain]\nchannel = \"nightly-2030-01-00\"\n");

/// The last month and day the reader accepts.
pub const LAST_VALID_DATE: Option<&str> = Some("[toolchain]\nchannel = \"nightly-2030-12-31\"\n");

/// Text after the closing quote.
pub const TRAILING_TEXT: Option<&str> =
    Some("[toolchain]\nchannel = \"nightly-2030-01-02\" junk\n");

/// An unterminated section header.
pub const MALFORMED_HEADER: Option<&str> = Some("[toolchain\nchannel = \"nightly-2030-01-02\"\n");

/// An unterminated quoted value.
pub const MALFORMED_VALUE: Option<&str> = Some("[toolchain]\nchannel = \"nightly-2030-01-02\n");
