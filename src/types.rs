// src/types.rs
use chrono::{DateTime, NaiveDate, NaiveDateTime, NaiveTime, Utc};

/// A value that can be bound to a SQL parameter.
///
/// You rarely construct this directly; it is produced by [`IntoValue`] when you
/// call `.set(..)` or `.filter(..)`. `Option::<T>::None` maps to SQL `NULL`.
#[derive(Debug, Clone)]
pub enum Value {
    /// SQL `NULL`.
    Null,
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

/// Types accepted by [`Query::set`](crate::Query::set) and the filter methods.
///
/// Implemented for the common scalar types, `String`/`&str`, the `chrono`
/// date/time types, [`Value`], and `Option<T>` where `T: IntoValue`.
pub trait IntoValue {
    /// Convert `self` into a bindable [`Value`].
    fn into_value(self) -> Value;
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
}

impl IntoValue for i64 {
    fn into_value(self) -> Value {
        Value::Int(self)
    }
}

impl IntoValue for u32 {
    fn into_value(self) -> Value {
        Value::Int(self as i64)
    }
}

impl IntoValue for u64 {
    fn into_value(self) -> Value {
        Value::Int(self as i64)
    }
}

impl IntoValue for f32 {
    fn into_value(self) -> Value {
        Value::Float(self as f64)
    }
}

impl IntoValue for f64 {
    fn into_value(self) -> Value {
        Value::Float(self)
    }
}

impl IntoValue for bool {
    fn into_value(self) -> Value {
        Value::Bool(self)
    }
}

impl IntoValue for &str {
    fn into_value(self) -> Value {
        Value::Text(self.to_owned())
    }
}

impl IntoValue for String {
    fn into_value(self) -> Value {
        Value::Text(self)
    }
}

impl IntoValue for &String {
    fn into_value(self) -> Value {
        Value::Text(self.clone())
    }
}

impl IntoValue for NaiveDate {
    fn into_value(self) -> Value {
        Value::Date(self)
    }
}

impl IntoValue for NaiveTime {
    fn into_value(self) -> Value {
        Value::Time(self)
    }
}

impl IntoValue for NaiveDateTime {
    fn into_value(self) -> Value {
        Value::NaiveDateTime(self)
    }
}

impl IntoValue for DateTime<Utc> {
    fn into_value(self) -> Value {
        Value::DateTimeUtc(self)
    }
}

impl<T: IntoValue> IntoValue for Option<T> {
    fn into_value(self) -> Value {
        match self {
            Some(v) => v.into_value(),
            None => Value::Null,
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
