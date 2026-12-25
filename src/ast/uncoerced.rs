//! Leaf readers that take the value the document holds, without coercion.
//!
//! Asked for a string, `serde_saphyr` hands back the spelling of any plain
//! scalar, so `42` or `true` would pass. Manifest entries have always typed the
//! scalar first and then rejected a non-string. These readers keep that rule by
//! asking the deserializer what it has (`deserialize_any`), and they stay on
//! the tracked deserializer so a failure keeps its field path.

use std::fmt;

use serde::{
    Deserialize,
    de::{
        Deserializer, Error, IgnoredAny, IntoDeserializer, MapAccess, Unexpected, Visitor,
        value::StrDeserializer,
    },
};
use serde_json::Value;

use super::CommandIsolation;

/// A string that the document spells as a string.
pub(super) struct UncoercedString(pub(super) String);

/// Accept a string and nothing that would need converting to one.
struct StringVisitor;

impl Visitor<'_> for StringVisitor {
    type Value = UncoercedString;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a string")
    }

    fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
        Ok(UncoercedString(value.to_owned()))
    }

    fn visit_string<E: Error>(self, value: String) -> Result<Self::Value, E> {
        Ok(UncoercedString(value))
    }
}

impl<'de> Deserialize<'de> for UncoercedString {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_any(StringVisitor)
    }
}

/// An isolation mode written as its name or as a one-entry mapping.
pub(super) struct UncoercedIsolation(pub(super) CommandIsolation);

/// The value beside a mode name, which must hold nothing.
///
/// The check runs while the mapping is being read, so a failure keeps the mode
/// name in its field path.
struct EmptyPayload;

impl<'de> Deserialize<'de> for EmptyPayload {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let payload = Value::deserialize(deserializer)?;
        // `{shared: {}}` has always counted as naming the mode, as `~` does.
        if !payload.as_object().is_some_and(serde_json::Map::is_empty) {
            <()>::deserialize(payload).map_err(Error::custom)?;
        }
        Ok(Self)
    }
}

/// Report a mapping that does not hold exactly one mode.
fn not_a_single_key<E: Error>() -> E {
    Error::invalid_value(Unexpected::Map, &"map with a single key")
}

/// Hand a name or mapping to the derived `CommandIsolation` reader.
struct IsolationVisitor;

impl<'de> Visitor<'de> for IsolationVisitor {
    type Value = UncoercedIsolation;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("string or map")
    }

    fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
        let name: StrDeserializer<'_, E> = value.into_deserializer();
        CommandIsolation::deserialize(name).map(UncoercedIsolation)
    }

    fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
    where
        A: MapAccess<'de>,
    {
        let name: String = map.next_key()?.ok_or_else(not_a_single_key)?;
        let mode = self.visit_str(&name)?;
        let EmptyPayload = map.next_value()?;
        if map.next_key::<IgnoredAny>()?.is_some() {
            return Err(not_a_single_key());
        }
        Ok(mode)
    }
}

impl<'de> Deserialize<'de> for UncoercedIsolation {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_any(IsolationVisitor)
    }
}
