use std::borrow::Borrow;
use std::fmt::Display;
use std::ops::Deref;
use std::ops::DerefMut;

use rand::RngExt as _;
use rand::distr::Alphanumeric;
use rand::rng;
use serde::Deserialize;
use serde::Deserializer;
use serde::Serialize;
use serde::Serializer;

/// A wrapper around a String that ensures that the string is not empty.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct NonBlankString(pub String);

impl<'de> Deserialize<'de> for NonBlankString {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        if s.is_empty() {
            Err(serde::de::Error::custom("String cannot be left empty"))
        } else {
            Ok(NonBlankString(s))
        }
    }
}

impl Serialize for NonBlankString {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(self.0.as_str())
    }
}

impl Deref for NonBlankString {
    type Target = String;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl DerefMut for NonBlankString {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl From<String> for NonBlankString {
    fn from(s: String) -> Self {
        assert_ne!(s, "");
        NonBlankString(s)
    }
}

impl From<&String> for NonBlankString {
    fn from(s: &String) -> Self {
        s.clone().into()
    }
}

impl From<&str> for NonBlankString {
    fn from(s: &str) -> Self {
        s.to_string().into()
    }
}

impl Default for NonBlankString {
    /// Give a random value of length 10.
    fn default() -> Self {
        NonBlankString(
            rng()
                .sample_iter(Alphanumeric)
                .take(10)
                .map(char::from)
                .collect::<String>(),
        )
    }
}

impl AsRef<str> for NonBlankString {
    fn as_ref(&self) -> &str {
        self.0.as_str()
    }
}

impl Borrow<str> for NonBlankString {
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl Borrow<String> for NonBlankString {
    fn borrow(&self) -> &String {
        &self.0
    }
}

impl Display for NonBlankString {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

impl PartialEq<NonBlankString> for &str {
    fn eq(&self, other: &NonBlankString) -> bool {
        self.eq(&other.as_ref())
    }
}

impl PartialEq<NonBlankString> for String {
    fn eq(&self, other: &NonBlankString) -> bool {
        self.as_str().eq(other.as_ref())
    }
}

#[cfg(feature = "utoipa")]
mod utoipa_support {
    use super::*;
    use utoipa::openapi::ObjectBuilder;
    use utoipa::openapi::RefOr;
    use utoipa::openapi::Schema;

    impl utoipa::PartialSchema for NonBlankString {
        fn schema() -> RefOr<Schema> {
            ObjectBuilder::new()
                .schema_type(utoipa::openapi::schema::SchemaType::Type(
                    utoipa::openapi::schema::Type::String,
                ))
                .min_length(Some(1))
                .into()
        }
    }

    impl utoipa::ToSchema for NonBlankString {}
}

#[cfg(test)]
mod tests {
    use super::NonBlankString;

    #[test]
    fn de_not_blank_empty() {
        assert!(serde_json::from_str::<NonBlankString>(r#""""#).is_err());
    }

    #[test]
    fn de_not_blank_str_valid() {
        let res: NonBlankString = serde_json::from_str(r#""foo""#).unwrap();
        assert_eq!(res.0, "foo");
    }

    #[test]
    fn comparison_with_str() {
        let non_blank = NonBlankString("hello".into());
        assert_eq!("hello", non_blank);
        assert_ne!("bye", non_blank);
    }
}
