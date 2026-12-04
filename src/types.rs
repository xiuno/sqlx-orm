// src/types.rs
use chrono::{DateTime, NaiveDate, NaiveDateTime, NaiveTime, Utc};

/// The SQL type used when binding a typed `NULL`.
///
/// `Option::<T>::None` keeps the type of `T` so PostgreSQL sees the same
/// parameter type it would see for `Some(value)`. [`Value::Null`] is the
/// untyped fallback and is bound as text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NullType {
    Bool,
    Int,
    Float,
    Text,
    Date,
    Time,
    NaiveDateTime,
    DateTimeUtc,
}

/// A value that can be bound to a SQL parameter.
///
/// You rarely construct this directly; it is produced by [`IntoValue`] when you
/// call `.set(..)` or `.filter(..)`. `Option::<T>::None` maps to SQL `NULL`,
/// keeping the type of `T` when the backend needs it.
#[derive(Debug, Clone)]
pub enum Value {
    /// Untyped SQL `NULL`, bound as text.
    Null,
    /// Typed SQL `NULL`; produced by `Option::<T>::None`.
    TypedNull(NullType),
    /// Boolean (`BOOL` / `INTEGER`).
    Bool(bool),
    /// Signed 64-bit integer.
    Int(i64),
    /// 64-bit float.
    Float(f64),
    /// Text (`TEXT` / `VARCHAR`).
    Text(String),
    /// Date without time.
    Date(NaiveDate),
    /// Time without date.
    Time(NaiveTime),
    /// Date and time without time zone.
    NaiveDateTime(NaiveDateTime),
    /// Date and time in UTC.
    DateTimeUtc(DateTime<Utc>),
}

impl Value {
    fn is_null(&self) -> bool {
        matches!(self, Value::Null | Value::TypedNull(_))
    }
}

/// Types accepted by [`Query::set`](crate::Query::set) and the filter methods.
///
/// Implemented for the common scalar types, `String`/`&str`, the `chrono`
/// date/time types, [`Value`], and `Option<T>` where `T: IntoValue`.
pub trait IntoValue {
    /// Convert `self` into a bindable [`Value`].
    fn into_value(self) -> Value;

    /// The `NULL` to use when this type appears as `Option::<Self>::None`.
    ///
    /// The default is the untyped [`Value::Null`]; the scalar implementations
    /// return a [`Value::TypedNull`] so PostgreSQL can keep the parameter type.
    fn null_value() -> Value
    where
        Self: Sized,
    {
        Value::Null
    }
}

impl IntoValue for Value {
    fn into_value(self) -> Value {
        self
    }
}

impl IntoValue for i32 {
    fn into_value(self) -> Value {
        Value::Int(self as i64)
    }
    fn null_value() -> Value {
        Value::TypedNull(NullType::Int)
    }
}

impl IntoValue for i64 {
    fn into_value(self) -> Value {
        Value::Int(self)
    }
    fn null_value() -> Value {
        Value::TypedNull(NullType::Int)
    }
}

impl IntoValue for u32 {
    fn into_value(self) -> Value {
        Value::Int(self as i64)
    }
    fn null_value() -> Value {
        Value::TypedNull(NullType::Int)
    }
}

impl IntoValue for u64 {
    fn into_value(self) -> Value {
        Value::Int(self as i64)
    }
    fn null_value() -> Value {
        Value::TypedNull(NullType::Int)
    }
}

impl IntoValue for f32 {
    fn into_value(self) -> Value {
        Value::Float(self as f64)
    }
    fn null_value() -> Value {
        Value::TypedNull(NullType::Float)
    }
}

impl IntoValue for f64 {
    fn into_value(self) -> Value {
        Value::Float(self)
    }
    fn null_value() -> Value {
        Value::TypedNull(NullType::Float)
    }
}

impl IntoValue for bool {
    fn into_value(self) -> Value {
        Value::Bool(self)
    }
    fn null_value() -> Value {
        Value::TypedNull(NullType::Bool)
    }
}

impl IntoValue for &str {
    fn into_value(self) -> Value {
        Value::Text(self.to_owned())
    }
    fn null_value() -> Value {
        Value::TypedNull(NullType::Text)
    }
}

impl IntoValue for String {
    fn into_value(self) -> Value {
        Value::Text(self)
    }
    fn null_value() -> Value {
        Value::TypedNull(NullType::Text)
    }
}

impl IntoValue for &String {
    fn into_value(self) -> Value {
        Value::Text(self.clone())
    }
    fn null_value() -> Value {
        Value::TypedNull(NullType::Text)
    }
}

impl IntoValue for NaiveDate {
    fn into_value(self) -> Value {
        Value::Date(self)
    }
    fn null_value() -> Value {
        Value::TypedNull(NullType::Date)
    }
}

impl IntoValue for NaiveTime {
    fn into_value(self) -> Value {
        Value::Time(self)
    }
    fn null_value() -> Value {
        Value::TypedNull(NullType::Time)
    }
}

impl IntoValue for NaiveDateTime {
    fn into_value(self) -> Value {
        Value::NaiveDateTime(self)
    }
    fn null_value() -> Value {
        Value::TypedNull(NullType::NaiveDateTime)
    }
}

impl IntoValue for DateTime<Utc> {
    fn into_value(self) -> Value {
        Value::DateTimeUtc(self)
    }
    fn null_value() -> Value {
        Value::TypedNull(NullType::DateTimeUtc)
    }
}

impl<T: IntoValue> IntoValue for Option<T> {
    fn into_value(self) -> Value {
        match self {
            Some(v) => v.into_value(),
            None => T::null_value(),
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) enum SetValue {
    Bind(Value),
    Expr(String),
}

#[derive(Debug, Clone)]
pub(crate) enum Where {
    Cmp {
        col: String,
        op: &'static str,
        val: Value,
    },
    IsNull(String),
    IsNotNull(String),
    In {
        col: String,
        vals: Vec<Value>,
    },
    Expr(String),
}

impl Where {
    pub(crate) fn cmp(col: String, op: &'static str, val: Value) -> Self {
        if val.is_null() && op == "=" {
            return Where::IsNull(col);
        }
        Where::Cmp { col, op, val }
    }
}
