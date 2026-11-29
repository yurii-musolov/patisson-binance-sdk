use std::{
    any::type_name,
    cell::RefCell,
    collections::HashSet,
    fmt::Write as _,
    sync::{LazyLock, Mutex},
};

use serde::{Deserialize, Deserializer, Serialize, de::DeserializeOwned};
use serde_json::value::RawValue;

/// Parse a Binance payload as `T`.
///
/// Fields `T` doesn't model are ignored, so a field Binance adds doesn't
/// break the SDK; each one is reported once per process with
/// `tracing::warn!` (see [`report_unmodelled`]).
pub fn deserialize_json<'de, T>(
    json: &'de str,
) -> Result<T, serde_path_to_error::Error<serde_json::Error>>
where
    T: Deserialize<'de>,
{
    let (result, unmodelled) = deserialize_tracking(json);
    if result.is_ok() {
        for (type_name, field) in &unmodelled {
            report_unmodelled(type_name, field);
        }
    }
    result
}

/// A field the SDK ignored: the type that ignored it and the path inside
/// that type.
#[doc(hidden)]
pub type Unmodelled = Vec<(&'static str, String)>;

/// Parse `json` as `T` and collect every field ignored on the way, with
/// array indices collapsed (`symbols[].newField`). Enums implemented with
/// [`internally_tagged!`] and [`untagged!`] report the fields of their
/// variants too.
fn deserialize_tracking<'de, T>(
    json: &'de str,
) -> (
    Result<T, serde_path_to_error::Error<serde_json::Error>>,
    Unmodelled,
)
where
    T: Deserialize<'de>,
{
    scoped(|| {
        let deserializer = &mut serde_json::Deserializer::from_str(json);
        let mut track = |path: serde_ignored::Path| record(type_name::<T>(), field_path(&path));
        let deserializer = serde_ignored::Deserializer::new(deserializer, &mut track);

        serde_path_to_error::deserialize(deserializer).inspect_err(|err| {
            #[cfg(debug_assertions)]
            tracing::debug!(?err, ?json);
        })
    })
}

thread_local! {
    /// One collector per parse in progress on this thread; nested parses
    /// (an `untagged!` variant attempt) push their own.
    static COLLECTORS: RefCell<Vec<Unmodelled>> = const { RefCell::new(Vec::new()) };
}

/// Run `f` with a fresh collector and return what it collected.
#[doc(hidden)]
pub fn scoped<R>(f: impl FnOnce() -> R) -> (R, Unmodelled) {
    struct Pop;
    impl Drop for Pop {
        fn drop(&mut self) {
            COLLECTORS.with_borrow_mut(|c| c.pop());
        }
    }

    COLLECTORS.with_borrow_mut(|c| c.push(Vec::new()));
    let _pop = Pop;
    let result = f();
    let collected = COLLECTORS.with_borrow_mut(|c| c.last_mut().map(std::mem::take));
    (result, collected.unwrap_or_default())
}

/// Note an ignored field in the innermost collector. Outside
/// [`deserialize_json`] (a caller using `serde_json` directly) there is
/// none and the field is dropped.
fn record(type_name: &'static str, field: String) {
    COLLECTORS.with_borrow_mut(|c| {
        if let Some(current) = c.last_mut()
            && !current.iter().any(|(t, f)| *t == type_name && *f == field)
        {
            current.push((type_name, field));
        }
    });
}

/// Move fields collected by [`scoped`] into the enclosing collector.
#[doc(hidden)]
pub fn record_all(unmodelled: Unmodelled) {
    for (type_name, field) in unmodelled {
        record(type_name, field);
    }
}

/// A JSON object as its keys and the raw text of each value, borrowed from
/// a buffered payload: what [`internally_tagged!`] and [`untagged!`] look
/// at before choosing a variant.
///
/// The payload is buffered as text (`Box<RawValue>`, one copy) and the
/// chosen variant re-parses it; serde's own buffer (`Content`) isn't public,
/// and a `serde_json::Value` tree costs an allocation per key and string.
#[doc(hidden)]
pub struct RawObject<'a> {
    fields: Vec<(std::borrow::Cow<'a, str>, &'a RawValue)>,
}

impl<'a> RawObject<'a> {
    /// The fields of `raw`, or `None` when it isn't an object.
    pub fn parse(raw: &'a RawValue) -> Option<Self> {
        if !raw.get().trim_start().starts_with('{') {
            return None;
        }
        let fields = serde_json::from_str::<Fields<'a>>(raw.get()).ok()?.0;
        Some(Self { fields })
    }

    pub fn has(&self, key: &str) -> bool {
        self.fields.iter().any(|(k, _)| k == key)
    }

    /// `{"tag": <tag>, "value": {<other fields>}}` and the raw tag, for an
    /// internally tagged payload; `None` without `key`. That adjacently
    /// tagged form is what the enum's private copy reads without buffering.
    pub fn adjacent(&self, key: &str) -> Option<(String, &'a str)> {
        let (_, tag) = self.fields.iter().find(|(k, _)| k == key)?;
        let len: usize = self
            .fields
            .iter()
            .map(|(k, v)| k.len() + v.get().len() + 4)
            .sum();
        let mut text = String::with_capacity(len + 24);
        text.push_str(r#"{"tag":"#);
        text.push_str(tag.get());
        text.push_str(r#","value":{"#);
        let mut first = true;
        for (k, v) in &self.fields {
            if k == key {
                continue;
            }
            if !first {
                text.push(',');
            }
            first = false;
            push_json_string(&mut text, k);
            text.push(':');
            text.push_str(v.get());
        }
        text.push_str("}}");
        Some((text, tag.get()))
    }
}

/// `{"tag": <raw tag>}`: what a unit variant (or `#[serde(other)]`) parses.
#[doc(hidden)]
pub fn unit_variant(raw_tag: &str) -> String {
    format!(r#"{{"tag":{raw_tag}}}"#)
}

/// Append `s` as a JSON string.
fn push_json_string(out: &mut String, s: &str) {
    if s.bytes().any(|b| b == b'"' || b == b'\\' || b < 0x20) {
        out.push_str(&serde_json::to_string(s).unwrap_or_default());
    } else {
        out.push('"');
        out.push_str(s);
        out.push('"');
    }
}

/// `(key, raw value)` pairs of a JSON object, keys borrowed when they have
/// no escapes.
struct Fields<'a>(Vec<(std::borrow::Cow<'a, str>, &'a RawValue)>);

impl<'de> Deserialize<'de> for Fields<'de> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        use serde::de::{MapAccess, Visitor};
        use std::{borrow::Cow, fmt};

        struct Key<'de>(Cow<'de, str>);
        impl<'de> Deserialize<'de> for Key<'de> {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                struct KeyVisitor;
                impl<'de> Visitor<'de> for KeyVisitor {
                    type Value = Key<'de>;
                    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                        f.write_str("an object key")
                    }
                    fn visit_borrowed_str<E>(self, v: &'de str) -> Result<Key<'de>, E> {
                        Ok(Key(Cow::Borrowed(v)))
                    }
                    fn visit_str<E>(self, v: &str) -> Result<Key<'de>, E> {
                        Ok(Key(Cow::Owned(v.to_owned())))
                    }
                }
                deserializer.deserialize_str(KeyVisitor)
            }
        }

        struct FieldsVisitor;
        impl<'de> Visitor<'de> for FieldsVisitor {
            type Value = Fields<'de>;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("an object")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Fields<'de>, A::Error> {
                let mut fields = Vec::with_capacity(map.size_hint().unwrap_or(16));
                while let Some((Key(k), v)) = map.next_entry::<Key<'de>, &'de RawValue>()? {
                    fields.push((k, v));
                }
                Ok(Fields(fields))
            }
        }
        deserializer.deserialize_map(FieldsVisitor)
    }
}

/// Parse `json` as `T`, a variant of the untagged enum `owner`, collecting
/// what it ignores. On success the fields join the enclosing collector; on
/// failure they are dropped, so a variant `untagged!` tries and rejects
/// reports nothing.
#[doc(hidden)]
pub fn attempt<T: DeserializeOwned>(owner: &'static str, json: &str) -> Option<T> {
    let (result, collected) = scoped(|| {
        let mut track = |path: serde_ignored::Path| record(owner, field_path(&path));
        let deserializer = &mut serde_json::Deserializer::from_str(json);
        T::deserialize(serde_ignored::Deserializer::new(deserializer, &mut track))
    });
    let parsed = result.ok()?;
    record_all(collected);
    Some(parsed)
}

/// Record a field ignored inside a variant of an `internally_tagged!` enum:
/// `value.newField` becomes `<tag>.newField`.
#[doc(hidden)]
pub fn record_variant(type_name: &'static str, raw_tag: &str, path: &serde_ignored::Path) {
    let field = field_path(path);
    let field = match field.strip_prefix("value") {
        Some(rest) => {
            let tag =
                serde_json::from_str::<String>(raw_tag).unwrap_or_else(|_| raw_tag.to_owned());
            format!("{tag}{rest}")
        }
        None => field,
    };
    record(type_name, field);
}

/// Defines an internally tagged enum whose `Deserialize` reports the fields
/// Binance adds inside a variant. serde's own internally tagged derive
/// buffers the payload before choosing the variant, and `serde_ignored`
/// can't see into the buffer.
///
/// The enum is written as usual inside the macro, without `Deserialize` in
/// its derives and without the tag attribute:
///
/// ```ignore
/// crate::serde::internally_tagged! {
///     tag = "e", remote = "StreamMessage";
///     #[derive(Debug, PartialEq)]
///     pub enum StreamMessage { ... }
/// }
/// ```
///
/// Container options go after `remote`: `serde(rename_all = "...")`.
///
/// The `Deserialize` impl rewrites `{"e": "trade", ...}` as
/// `{"tag": "trade", "value": {...}}` and parses it with a private
/// adjacently tagged copy of the enum, which serde reads without
/// buffering. The enum itself also derives `Deserialize` with
/// `remote = "Self"`: that keeps its serde attributes valid and gives it an
/// inherent `deserialize` with the plain internally tagged behaviour.
macro_rules! internally_tagged {
    (
        tag = $tag:literal, remote = $remote:literal $(, serde($($container:tt)*))?;
        $(#[$attr:meta])*
        $vis:vis enum $name:ident { $($body:tt)* }
    ) => {
        $(#[$attr])*
        #[derive(::serde::Deserialize)]
        #[serde(remote = "Self", tag = $tag $(, $($container)*)?)]
        $vis enum $name { $($body)* }

        const _: () = {
            #[derive(::serde::Deserialize)]
            #[serde(remote = $remote, tag = "tag", content = "value" $(, $($container)*)?)]
            #[allow(dead_code, clippy::large_enum_variant)]
            enum Adjacent { $($body)* }

            impl<'de> ::serde::Deserialize<'de> for $name {
                fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                    use ::serde::de::Error as _;

                    let raw = <Box<::serde_json::value::RawValue>>::deserialize(deserializer)?;
                    let object = $crate::serde::RawObject::parse(&raw)
                        .ok_or_else(|| D::Error::custom(concat!("expected an object with `", $tag, "`")))?;
                    let (json, raw_tag) =
                        object.adjacent($tag).ok_or_else(|| D::Error::missing_field($tag))?;
                    let type_name = ::std::any::type_name::<$name>();
                    let mut track = |path: ::serde_ignored::Path| {
                        $crate::serde::record_variant(type_name, raw_tag, &path)
                    };
                    let (parsed, unmodelled) = $crate::serde::scoped(|| {
                        let deserializer = &mut ::serde_json::Deserializer::from_str(&json);
                        Adjacent::deserialize(::serde_ignored::Deserializer::new(deserializer, &mut track))
                    });
                    match parsed {
                        Ok(parsed) => {
                            $crate::serde::record_all(unmodelled);
                            Ok(parsed)
                        }
                        // A unit variant, `#[serde(other)]` included, takes no
                        // content: tried only when the variant with content fails.
                        Err(err) => ::serde_json::from_str::<::serde_json::Value>(&$crate::serde::unit_variant(raw_tag))
                            .and_then(Adjacent::deserialize)
                            .map_err(|_| D::Error::custom(err)),
                    }
                }
            }
        };
    };
}
pub(crate) use internally_tagged;

/// `Deserialize` for an untagged enum of newtype variants: each variant is
/// tried in order, as `#[serde(untagged)]` does, and only the fields the
/// chosen variant ignores are reported.
///
/// `Variant(Type) if "key"` skips the variant unless the object has `key`:
/// a cheap check for frames on a hot path, where every rejected attempt
/// costs a parse and an error.
///
/// ```ignore
/// #[derive(Debug)] // no Deserialize, no #[serde(untagged)]
/// pub enum SymbolPriceTickers { One(SymbolPriceTicker), Many(Vec<SymbolPriceTicker>) }
/// crate::serde::untagged!(SymbolPriceTickers { One(SymbolPriceTicker), Many(Vec<SymbolPriceTicker>) });
/// ```
macro_rules! untagged {
    ($ty:ident { $($variant:ident($inner:ty) $(if $key:literal)?),+ $(,)? }) => {
        impl<'de> ::serde::Deserialize<'de> for $ty {
            fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                use ::serde::de::Error as _;

                let raw = <Box<::serde_json::value::RawValue>>::deserialize(deserializer)?;
                #[allow(unused_variables)]
                let object = $crate::serde::RawObject::parse(&raw);
                $(
                    if true $(&& object.as_ref().is_some_and(|o| o.has($key)))?
                        && let Some(inner) =
                            $crate::serde::attempt::<$inner>(::std::any::type_name::<Self>(), raw.get())
                    {
                        return Ok(Self::$variant(inner));
                    }
                )+
                Err(D::Error::custom(concat!(
                    "data did not match any variant of untagged enum ",
                    stringify!($ty)
                )))
            }
        }
    };
}
pub(crate) use untagged;

/// For the crate's strict fixture tests: parse `json` as `T` and list
/// every field ignored anywhere inside, without logging. A field of `T`
/// itself is its path (`symbols[].newField`); one inside an enum variant is
/// prefixed with the enum (`Filter: PRICE_FILTER.newField`).
#[doc(hidden)]
pub fn unmodelled_fields<T: DeserializeOwned>(json: &str) -> Result<(T, Vec<String>), String> {
    let (result, unmodelled) = deserialize_tracking::<T>(json);
    let value = result.map_err(|e| e.to_string())?;
    let fields = unmodelled
        .into_iter()
        .map(|(owner, field)| {
            if owner == type_name::<T>() {
                field
            } else {
                format!("{}: {field}", short_type_name(owner))
            }
        })
        .collect();
    Ok((value, fields))
}

/// `alloc::vec::Vec<binance::spot::Filter>` as `Vec<Filter>`.
fn short_type_name(name: &str) -> String {
    let mut out = String::new();
    let mut segment = String::new();
    for c in name.chars() {
        if c.is_alphanumeric() || c == '_' || c == ':' {
            segment.push(c);
        } else {
            out.push_str(segment.rsplit("::").next().unwrap_or_default());
            segment.clear();
            out.push(c);
        }
    }
    out.push_str(segment.rsplit("::").next().unwrap_or_default());
    out
}

/// `symbols.0.newField` as `symbols[].newField`, so one new field in a list
/// of 3000 symbols is one report.
fn field_path(path: &serde_ignored::Path) -> String {
    use serde_ignored::Path;

    fn write(out: &mut String, path: &Path) {
        match path {
            Path::Root => {}
            Path::Seq { parent, .. } => {
                write(out, parent);
                out.push_str("[]");
            }
            Path::Map { parent, key } => {
                write(out, parent);
                if !out.is_empty() {
                    out.push('.');
                }
                let _ = write!(out, "{key}");
            }
            Path::Some { parent }
            | Path::NewtypeStruct { parent }
            | Path::NewtypeVariant { parent } => write(out, parent),
        }
    }

    let mut out = String::new();
    write(&mut out, path);
    if out.is_empty() {
        out.push('?');
    }
    out
}

/// At most this many distinct fields are remembered (and reported).
const MAX_REPORTED: usize = 256;

static REPORTED: LazyLock<Mutex<HashSet<(&'static str, String)>>> =
    LazyLock::new(|| Mutex::new(HashSet::new()));

/// Warn, once per `(type, field)` per process, that Binance sent a field
/// this SDK version doesn't model. The value is dropped; nothing else
/// changes, so the warning only says the SDK is behind the API and an
/// update may expose the field.
///
/// Returns whether this call logged.
fn report_unmodelled(type_name: &'static str, field: &str) -> bool {
    let mut reported = REPORTED.lock().unwrap_or_else(|e| e.into_inner());
    if reported.len() >= MAX_REPORTED || reported.contains(&(type_name, field.to_owned())) {
        return false;
    }
    reported.insert((type_name, field.to_owned()));
    drop(reported);
    tracing::warn!(
        r#type = type_name,
        field,
        "Binance sent a field this SDK version does not model; it is ignored"
    );
    true
}

/// For an `Option` field whose key must be present, even as `null`:
/// `#[serde(deserialize_with = "crate::serde::present")]`. A missing key is
/// an error instead of `None`.
pub fn present<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::deserialize(deserializer)
}

#[inline]
pub fn serialize_json<T>(msg: &T) -> serde_json::Result<String>
where
    T: ?Sized + Serialize,
{
    serde_json::to_string(msg)
}

#[inline]
pub fn serialize_query<T>(msg: &T) -> Result<String, serde_urlencoded::ser::Error>
where
    T: ?Sized + Serialize,
{
    serde_urlencoded::to_string(msg)
}

/// A timestamp Binance sends as `-1` (or any negative value) while it is
/// not set yet, e.g. `workingTime` of an untriggered stop order: `None`.
pub fn timestamp_or_unset<'de, D>(deserializer: D) -> Result<Option<crate::Timestamp>, D::Error>
where
    D: Deserializer<'de>,
{
    let value = i64::deserialize(deserializer)?;
    Ok(u64::try_from(value).ok())
}

/// Deserializer for use with `#[serde(deserialize_with = ...)]` on
/// [`Decimal`](rust_decimal::Decimal) fields Binance sends as JSON numbers
/// (e.g. `"makerCommission": 15`) rather than strings. A fractional number is
/// converted through its shortest round-trip decimal form, so `0.001` becomes
/// exactly `0.001`. Strings are accepted too.
pub fn decimal_from_number<'de, D>(deserializer: D) -> Result<rust_decimal::Decimal, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use rust_decimal::Decimal;
    use serde::de::{Error, Visitor};
    use std::{fmt, str::FromStr};

    struct DecimalVisitor;

    impl Visitor<'_> for DecimalVisitor {
        type Value = Decimal;

        fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
            f.write_str("a decimal number or numeric string")
        }

        fn visit_i64<E: Error>(self, v: i64) -> Result<Decimal, E> {
            Ok(Decimal::from(v))
        }

        fn visit_u64<E: Error>(self, v: u64) -> Result<Decimal, E> {
            Ok(Decimal::from(v))
        }

        fn visit_f64<E: Error>(self, v: f64) -> Result<Decimal, E> {
            Decimal::from_str(&v.to_string()).map_err(E::custom)
        }

        fn visit_str<E: Error>(self, v: &str) -> Result<Decimal, E> {
            Decimal::from_str(v).map_err(E::custom)
        }
    }

    deserializer.deserialize_any(DecimalVisitor)
}

/// Deserializer for integer fields Binance sends either as a JSON number or
/// as a numeric string (e.g. the event time of `listenKeyExpired`).
pub fn u64_from_number_or_string<'de, D>(deserializer: D) -> Result<u64, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::de::{Error, Visitor};
    use std::fmt;

    struct U64Visitor;

    impl Visitor<'_> for U64Visitor {
        type Value = u64;

        fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
            f.write_str("an unsigned integer or a numeric string")
        }

        fn visit_u64<E: Error>(self, v: u64) -> Result<u64, E> {
            Ok(v)
        }

        fn visit_i64<E: Error>(self, v: i64) -> Result<u64, E> {
            u64::try_from(v).map_err(E::custom)
        }

        fn visit_str<E: Error>(self, v: &str) -> Result<u64, E> {
            v.parse().map_err(E::custom)
        }
    }

    deserializer.deserialize_any(U64Visitor)
}

/// Optional decimal that Binance may send as a number, a numeric string, or
/// as a placeholder for "no value": `null`, `""` or even the string
/// `"null"` (seen in the Algo Order API). Placeholders become `None`.
pub fn decimal_opt_lenient<'de, D>(
    deserializer: D,
) -> Result<Option<rust_decimal::Decimal>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use std::str::FromStr;
    let value = Option::<serde_json::Value>::deserialize(deserializer)?;
    match value {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(serde_json::Value::String(s)) if s.is_empty() || s == "null" => Ok(None),
        Some(serde_json::Value::String(s)) => rust_decimal::Decimal::from_str(&s)
            .map(Some)
            .map_err(serde::de::Error::custom),
        Some(serde_json::Value::Number(n)) => rust_decimal::Decimal::from_str(&n.to_string())
            .map(Some)
            .map_err(serde::de::Error::custom),
        Some(other) => Err(serde::de::Error::custom(format!(
            "expected a decimal, got {other}"
        ))),
    }
}

/// Optional string where `null`, `""` and `"null"` mean "no value"; numbers
/// are kept as their decimal text.
pub fn string_opt_lenient<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = Option::<serde_json::Value>::deserialize(deserializer)?;
    match value {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(serde_json::Value::String(s)) if s.is_empty() || s == "null" => Ok(None),
        Some(serde_json::Value::String(s)) => Ok(Some(s)),
        Some(serde_json::Value::Number(n)) => Ok(Some(n.to_string())),
        Some(other) => Err(serde::de::Error::custom(format!(
            "expected a string, got {other}"
        ))),
    }
}

/// Serializer for use with `#[serde(serialize_with = ...)]` on fields that
/// Binance expects as a JSON-array literal in a URL query — e.g.
/// `symbols=["BTC","ETH"]` rather than the repeated `symbols=BTC&symbols=ETH`
/// that `serde_urlencoded` would emit for `Vec<T>`.
pub fn serialize_option_as_json<S, T>(value: &Option<T>, serializer: S) -> Result<S::Ok, S::Error>
where
    S: serde::Serializer,
    T: serde::Serialize,
{
    match value {
        Some(v) => {
            let json = serde_json::to_string(v).map_err(serde::ser::Error::custom)?;
            serializer.serialize_some(&json)
        }
        None => serializer.serialize_none(),
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal::dec;

    use crate::spot::ws::*;

    use super::*;

    #[derive(Debug, Deserialize)]
    #[allow(dead_code)]
    struct Info {
        symbols: Vec<Symbol>,
        server: Option<Server>,
    }

    #[derive(Debug, Deserialize)]
    #[allow(dead_code)]
    struct Symbol {
        symbol: String,
    }

    #[derive(Debug, Deserialize)]
    #[allow(dead_code)]
    struct Server {
        time: u64,
    }

    /// `Type: path`, with the module path of the type dropped.
    fn fields(unmodelled: &Unmodelled) -> Vec<String> {
        unmodelled
            .iter()
            .map(|(t, f)| format!("{}: {f}", short_type_name(t)))
            .collect()
    }

    internally_tagged! {
        tag = "e", remote = "Event";
        #[derive(Debug, PartialEq)]
        enum Event {
            #[serde(rename = "trade")]
            Trade(Trade),
            #[serde(rename = "LOT", rename_all = "camelCase")]
            Lot { step_size: u64 },
            #[serde(rename = "ping")]
            Ping,
            #[serde(other)]
            Unknown,
        }
    }

    #[derive(Debug, PartialEq, Deserialize)]
    struct Trade {
        p: u64,
    }

    #[derive(Debug, PartialEq)]
    enum OneOrMany {
        One(Trade),
        Many(Vec<Trade>),
    }
    untagged!(OneOrMany { One(Trade), Many(Vec<Trade>) });

    #[derive(Debug, PartialEq, Deserialize)]
    struct Envelope {
        events: Vec<Event>,
        data: OneOrMany,
    }

    #[test]
    fn internally_tagged_parses_every_variant_kind() {
        let parse = |json| deserialize_json::<Event>(json).unwrap();
        assert_eq!(
            parse(r#"{"e":"trade","p":1}"#),
            Event::Trade(Trade { p: 1 })
        );
        assert_eq!(
            parse(r#"{"stepSize":2,"e":"LOT"}"#),
            Event::Lot { step_size: 2 }
        );
        assert_eq!(parse(r#"{"e":"ping"}"#), Event::Ping);
        assert_eq!(parse(r#"{"e":"new","x":1}"#), Event::Unknown);
        assert!(deserialize_json::<Event>(r#"{"p":1}"#).is_err());
        assert!(deserialize_json::<Event>(r#"{"e":"trade"}"#).is_err());
    }

    #[test]
    fn inherent_deserialize_keeps_the_internally_tagged_format() {
        let mut de = serde_json::Deserializer::from_str(r#"{"e":"trade","p":1}"#);
        assert_eq!(
            Event::deserialize(&mut de).unwrap(),
            Event::Trade(Trade { p: 1 })
        );
    }

    #[test]
    fn untagged_tries_variants_in_order() {
        let parse = |json| deserialize_json::<OneOrMany>(json).unwrap();
        assert_eq!(parse(r#"{"p":1}"#), OneOrMany::One(Trade { p: 1 }));
        assert_eq!(parse(r#"[{"p":1}]"#), OneOrMany::Many(vec![Trade { p: 1 }]));
        let err = deserialize_json::<OneOrMany>(r#""x""#).unwrap_err();
        assert!(err.to_string().contains("untagged enum OneOrMany"), "{err}");
    }

    #[test]
    fn fields_inside_enum_variants_are_collected() {
        let json = r#"{
            "events": [
                {"e": "trade", "p": 1, "new": 1},
                {"e": "LOT", "stepSize": 1, "other": 2},
                {"e": "unknownEvent", "x": 1}
            ],
            "data": [{"p": 1, "many": true}]
        }"#;
        let (parsed, unmodelled) = deserialize_tracking::<Envelope>(json);
        parsed.unwrap();
        assert_eq!(
            fields(&unmodelled),
            ["Event: trade.new", "Event: LOT.other", "OneOrMany: [].many"]
        );
    }

    #[test]
    fn a_rejected_untagged_variant_reports_nothing() {
        #[derive(Debug, PartialEq, Deserialize)]
        struct Full {
            p: u64,
            q: u64,
        }
        #[derive(Debug, PartialEq)]
        enum FullOrMini {
            Full(Full),
            Mini(Trade),
        }
        untagged!(FullOrMini { Full(Full), Mini(Trade) });

        // `Full` fails on the missing `q` after it ignored `extra`; only
        // `Mini`'s view counts.
        let (parsed, unmodelled) = deserialize_tracking::<FullOrMini>(r#"{"p":1,"extra":1}"#);
        assert_eq!(parsed.unwrap(), FullOrMini::Mini(Trade { p: 1 }));
        assert_eq!(fields(&unmodelled), ["FullOrMini: extra"]);
    }

    #[test]
    fn nothing_is_collected_outside_deserialize_json() {
        let _: Envelope =
            serde_json::from_str(r#"{"events":[{"e":"trade","p":1,"new":1}],"data":{"p":1}}"#)
                .unwrap();
        COLLECTORS.with_borrow(|c| assert!(c.is_empty()));
    }

    #[test]
    fn unmodelled_fields_are_collected_once_with_collapsed_indices() {
        let json = r#"{
            "symbols": [{"symbol": "A", "new": 1}, {"symbol": "B", "new": 2}],
            "server": {"time": 1, "zone": "UTC"},
            "top": true
        }"#;
        let (info, unmodelled) = deserialize_tracking::<Info>(json);
        assert_eq!(info.unwrap().symbols.len(), 2);
        assert_eq!(
            fields(&unmodelled),
            ["Info: symbols[].new", "Info: server.zone", "Info: top"]
        );
    }

    #[test]
    fn modelled_payload_reports_nothing() {
        let (info, unmodelled) = deserialize_tracking::<Info>(r#"{"symbols":[{"symbol":"A"}]}"#);
        info.unwrap();
        assert!(unmodelled.is_empty());
    }

    #[test]
    fn unmodelled_field_is_reported_once_per_type() {
        assert!(report_unmodelled("serde::tests::A", "x"));
        assert!(!report_unmodelled("serde::tests::A", "x"));
        assert!(report_unmodelled("serde::tests::B", "x"));
    }

    #[test]
    fn negative_timestamp_is_unset() {
        #[derive(Debug, Deserialize)]
        struct R {
            #[serde(deserialize_with = "timestamp_or_unset")]
            t: Option<crate::Timestamp>,
        }
        assert_eq!(deserialize_json::<R>(r#"{"t":-1}"#).unwrap().t, None);
        assert_eq!(
            deserialize_json::<R>(r#"{"t":1507725176595}"#).unwrap().t,
            Some(1507725176595)
        );
    }

    #[test]
    fn present_requires_the_key_but_accepts_null() {
        #[derive(Debug, Deserialize)]
        struct R {
            #[serde(deserialize_with = "present")]
            id: Option<u64>,
        }
        assert_eq!(deserialize_json::<R>(r#"{"id":1}"#).unwrap().id, Some(1));
        assert_eq!(deserialize_json::<R>(r#"{"id":null}"#).unwrap().id, None);
        assert!(deserialize_json::<R>(r#"{}"#).is_err());
    }

    #[test]
    fn test_deserialize_filter_variants() {
        use crate::spot::http::Filter;
        let json = r#"[
            {"filterType":"PRICE_FILTER","minPrice":"0.01","maxPrice":"1000000.00","tickSize":"0.01"},
            {"filterType":"LOT_SIZE","minQty":"0.00001","maxQty":"9000.0","stepSize":"0.00001"},
            {"filterType":"MAX_NUM_ORDERS","maxNumOrders":200},
            {"filterType":"TOTALLY_NEW_FILTER","foo":"bar"}
        ]"#;
        let filters: Vec<Filter> = deserialize_json(json).unwrap();
        assert!(matches!(filters[0], Filter::PriceFilter { .. }));
        assert!(matches!(filters[1], Filter::LotSize { .. }));
        assert!(matches!(filters[2], Filter::MaxNumOrders { .. }));
        assert!(matches!(filters[3], Filter::Unknown));
    }

    #[test]
    fn test_deserialize_exchange_filter_variants() {
        use crate::spot::ExchangeFilter;
        let json = r#"[
            {"filterType":"EXCHANGE_MAX_NUM_ORDERS","maxNumOrders":1000},
            {"filterType":"EXCHANGE_MAX_NUM_ALGO_ORDERS","maxNumAlgoOrders":200},
            {"filterType":"EXCHANGE_MAX_NUM_ICEBERG_ORDERS","maxNumIcebergOrders":10000},
            {"filterType":"EXCHANGE_SOMETHING_NEW","foo":"bar"}
        ]"#;
        let filters: Vec<ExchangeFilter> = deserialize_json(json).unwrap();
        assert_eq!(
            filters,
            vec![
                ExchangeFilter::ExchangeMaxNumOrders {
                    max_num_orders: 1000
                },
                ExchangeFilter::ExchangeMaxNumAlgoOrders {
                    max_num_algo_orders: 200
                },
                ExchangeFilter::ExchangeMaxNumIcebergOrders {
                    max_num_iceberg_orders: 10000
                },
                ExchangeFilter::Unknown,
            ]
        );
    }

    #[test]
    fn lenient_optional_values() {
        #[derive(Deserialize)]
        struct L {
            #[serde(default, deserialize_with = "decimal_opt_lenient")]
            d: Option<rust_decimal::Decimal>,
            #[serde(default, deserialize_with = "string_opt_lenient")]
            s: Option<String>,
        }
        let parse = |json: &str| deserialize_json::<L>(json).unwrap();
        for json in [
            r#"{"d":"","s":""}"#,
            r#"{"d":"null","s":"null"}"#,
            r#"{"d":null,"s":null}"#,
            r#"{}"#,
        ] {
            let l = parse(json);
            assert_eq!((l.d, l.s), (None, None), "{json}");
        }
        let l = parse(r#"{"d":"750.000","s":"LIMIT"}"#);
        assert_eq!(l.d, Some(dec!(750.000)));
        assert_eq!(l.s.as_deref(), Some("LIMIT"));
        let l = parse(r#"{"d":1.5,"s":123}"#);
        assert_eq!(l.d, Some(dec!(1.5)));
        assert_eq!(l.s.as_deref(), Some("123"));
    }

    #[test]
    fn test_decimal_from_number() {
        #[derive(Deserialize)]
        struct D {
            #[serde(deserialize_with = "decimal_from_number")]
            v: rust_decimal::Decimal,
        }
        let parse = |json: &str| deserialize_json::<D>(json).unwrap().v;
        assert_eq!(parse(r#"{"v":15}"#), dec!(15));
        assert_eq!(parse(r#"{"v":-3}"#), dec!(-3));
        assert_eq!(parse(r#"{"v":0.001}"#), dec!(0.001));
        assert_eq!(parse(r#"{"v":"7.25"}"#), dec!(7.25));
        assert!(deserialize_json::<D>(r#"{"v":true}"#).is_err());
    }

    #[test]
    fn test_unknown_enum_values_do_not_break_deserialization() {
        use crate::spot::{OrderStatus, STPMode, SymbolStatus};
        let statuses: Vec<OrderStatus> =
            deserialize_json(r#"["FILLED","SOME_FUTURE_STATUS"]"#).unwrap();
        assert_eq!(statuses, vec![OrderStatus::Filled, OrderStatus::Unknown]);

        let modes: Vec<STPMode> =
            deserialize_json(r#"["EXPIRE_MAKER","TRANSFER","SOME_FUTURE_MODE"]"#).unwrap();
        assert_eq!(
            modes,
            vec![STPMode::ExpireMaker, STPMode::Transfer, STPMode::Unknown]
        );

        let status: SymbolStatus = deserialize_json(r#""PRE_TRADING""#).unwrap();
        assert_eq!(status, SymbolStatus::Unknown);

        let order_type: crate::derivatives::usds_margined_futures::OrderType =
            deserialize_json(r#""NEW_ORDER_KIND""#).unwrap();
        assert_eq!(
            order_type,
            crate::derivatives::usds_margined_futures::OrderType::Unknown
        );
    }

    #[test]
    fn test_unknown_enum_value_is_never_serialized() {
        #[derive(Serialize)]
        struct Q {
            side: crate::spot::OrderSide,
        }
        let q = Q {
            side: crate::spot::OrderSide::Unknown,
        };
        assert!(serialize_query(&q).is_err());
        let q = Q {
            side: crate::spot::OrderSide::BUY,
        };
        assert_eq!(serialize_query(&q).unwrap(), "side=BUY");
    }

    #[test]
    fn test_serialize_option_as_json_for_query_arrays() {
        #[derive(Serialize)]
        struct Q {
            #[serde(serialize_with = "serialize_option_as_json")]
            symbols: Option<Vec<String>>,
        }
        let q = Q {
            symbols: Some(vec!["BTCUSDT".into(), "BNBBTC".into()]),
        };
        let encoded = serialize_query(&q).unwrap();
        // URL-encoded form of: symbols=["BTCUSDT","BNBBTC"]
        assert_eq!(encoded, "symbols=%5B%22BTCUSDT%22%2C%22BNBBTC%22%5D");

        let empty = Q { symbols: None };
        assert_eq!(serialize_query(&empty).unwrap(), "");
    }

    #[test]
    fn test_deserialize_incoming_message_combined_stream_event_trade() {
        let json = r#"{"stream":"btcusdt@trade","data":{"e":"trade","E":1751132780369,"s":"BTCUSDT","t":5052328858,"p":"107407.88000000","q":"0.00024000","T":1751132780368,"m":true,"M":true}}"#;
        let symbol = String::from("BTCUSDT");
        let event = TradeMsg {
            ignore: true,
            event_time: 1751132780369,
            symbol: String::from("BTCUSDT"),
            trade_id: 5052328858,
            price: dec!(107407.88000000),
            qty: dec!(0.00024000),
            trade_time: 1751132780368,
            is_buyer_maker: true,
        };
        let event = CombinedStreamMessage {
            stream: StreamName::Trade {
                symbol: symbol.to_lowercase(),
            },
            data: StreamMessage::Trade(event),
        };
        let expected = IncomingMessage::CombinedStream(event);

        let current = deserialize_json(json).unwrap();

        assert_eq!(expected, current);
    }

    #[test]
    fn test_deserialize_incoming_message_combined_stream_event_kline() {
        let json = r#"{"stream":"btcusdt@kline_1m","data":{"e":"kline","E":1751132772018,"s":"BTCUSDT","k":{"t":1751132760000,"T":1751132819999,"s":"BTCUSDT","i":"1m","f":5052328412,"L":5052328605,"o":"107413.25000000","c":"107413.18000000","h":"107413.25000000","l":"107413.18000000","v":"0.61673000","n":194,"x":false,"q":"66244.96435620","V":"0.02328000","Q":"2500.57910880","B":"0"}}}"#;
        let symbol = String::from("BTCUSDT");
        let interval = crate::spot::KlineInterval::Minute1;
        let event = KlineMsg {
            event_time: 1751132772018,
            symbol: symbol.clone(),
            kline: Kline {
                ignore: Some("0".into()),
                start_time: 1751132760000,
                close_time: 1751132819999,
                symbol: symbol.clone(),
                interval: interval.clone(),
                first_trade_id: 5052328412,
                last_trade_id: 5052328605,
                open_price: dec!(107413.25000000),
                close_price: dec!(107413.18000000),
                high_price: dec!(107413.25000000),
                low_price: dec!(107413.18000000),
                base_asset_volume: dec!(0.61673000),
                trade_number: 194,
                is_closed: false,
                quote_asset_volume: dec!(66244.96435620),
                taker_buy_base_asset_volume: dec!(0.02328000),
                taker_buy_quote_asset_volume: dec!(2500.57910880),
            },
        };
        let event = CombinedStreamMessage {
            stream: StreamName::Kline {
                symbol: symbol.to_lowercase(),
                interval,
            },
            data: StreamMessage::Kline(event),
        };
        let expected = IncomingMessage::CombinedStream(event);

        let current = deserialize_json(json).unwrap();

        assert_eq!(expected, current);
    }
}
