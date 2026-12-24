//! Leaf readers that take the value the document holds, without coercion.
//!
//! Asked for a string, `serde_saphyr` hands back the spelling of any plain
//! scalar, so `42` or `true` would pass. Manifest entries have always typed the
//! scalar first and then rejected a non-string. These readers keep that rule by
//! asking the deserializer what it has (`deserialize_any`), and they stay on
//! the tracked deserializer so a failure keeps its field path.

use std::{collections::BTreeMap, fmt};

use serde::{
    Deserialize,
    de::{
        Deserializer, Error, IntoDeserializer, MapAccess, Unexpected, Visitor,
        value::{MapAccessDeserializer, StrDeserializer},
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

    fn visit_map<A>(self, map: A) -> Result<Self::Value, A::Error>
    where
        A: MapAccess<'de>,
    {
        let entries = BTreeMap::<String, Value>::deserialize(MapAccessDeserializer::new(map))?;
        let mut remaining = entries.into_iter();
        let (Some((name, payload)), None) = (remaining.next(), remaining.next()) else {
            return Err(Error::invalid_value(
                Unexpected::Map,
                &"map with a single key",
            ));
        };
        let mode = self.visit_str(&name)?;
        // `{shared: {}}` has always counted as naming the mode, as `~` does.
        if !payload.as_object().is_some_and(serde_json::Map::is_empty) {
            <()>::deserialize(payload).map_err(Error::custom)?;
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
