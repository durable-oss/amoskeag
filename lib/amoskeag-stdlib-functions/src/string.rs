//! String manipulation functions for Amoskeag

use crate::{FunctionError, Value};

/// Convert a string to uppercase
/// upcase(str: String) -> String
pub fn upcase(value: &Value) -> Result<Value, FunctionError> {
    match value {
        Value::String(s) => Ok(Value::String(s.to_uppercase())),
        _ => Err(FunctionError::TypeError {
            expected: "String".to_string(),
            got: value.type_name().to_string(),
        }),
    }
}

/// Convert a string to lowercase
/// downcase(str: String) -> String
pub fn downcase(value: &Value) -> Result<Value, FunctionError> {
    match value {
        Value::String(s) => Ok(Value::String(s.to_lowercase())),
        _ => Err(FunctionError::TypeError {
            expected: "String".to_string(),
            got: value.type_name().to_string(),
        }),
    }
}

/// Capitalize the first character of a string
/// capitalize(str: String) -> String
pub fn capitalize(value: &Value) -> Result<Value, FunctionError> {
    match value {
        Value::String(s) => {
            let mut chars = s.chars();
            match chars.next() {
                None => Ok(Value::String(String::new())),
                Some(first) => {
                    let capitalized = first.to_uppercase().collect::<String>()
                        + chars.as_str().to_lowercase().as_str();
                    Ok(Value::String(capitalized))
                }
            }
        }
        _ => Err(FunctionError::TypeError {
            expected: "String".to_string(),
            got: value.type_name().to_string(),
        }),
    }
}

/// Remove leading and trailing whitespace
/// strip(str: String) -> String
pub fn strip(value: &Value) -> Result<Value, FunctionError> {
    match value {
        Value::String(s) => Ok(Value::String(s.trim().to_string())),
        _ => Err(FunctionError::TypeError {
            expected: "String".to_string(),
            got: value.type_name().to_string(),
        }),
    }
}

/// Remove leading whitespace
/// lstrip(str: String) -> String
pub fn lstrip(value: &Value) -> Result<Value, FunctionError> {
    match value {
        Value::String(s) => Ok(Value::String(s.trim_start().to_string())),
        _ => Err(FunctionError::TypeError {
            expected: "String".to_string(),
            got: value.type_name().to_string(),
        }),
    }
}

/// Remove trailing whitespace
/// rstrip(str: String) -> String
pub fn rstrip(value: &Value) -> Result<Value, FunctionError> {
    match value {
        Value::String(s) => Ok(Value::String(s.trim_end().to_string())),
        _ => Err(FunctionError::TypeError {
            expected: "String".to_string(),
            got: value.type_name().to_string(),
        }),
    }
}

/// Split a string into an array by a separator
/// split(str: String, sep: String) -> Array
pub fn split(value: &Value, separator: &Value) -> Result<Value, FunctionError> {
    match (value, separator) {
        (Value::String(s), Value::String(sep)) => {
            let parts: Vec<Value> = s
                .split(sep.as_str())
                .map(|part| Value::String(part.to_string()))
                .collect();
            Ok(Value::Array(parts))
        }
        (Value::String(_), _) => Err(FunctionError::TypeError {
            expected: "String".to_string(),
            got: separator.type_name().to_string(),
        }),
        _ => Err(FunctionError::TypeError {
            expected: "String".to_string(),
            got: value.type_name().to_string(),
        }),
    }
}

/// Join an array of strings with a separator
/// join(arr: Array, sep: String) -> String
pub fn join(array: &Value, separator: &Value) -> Result<Value, FunctionError> {
    match (array, separator) {
        (Value::Array(arr), Value::String(sep)) => {
            let strings: Result<Vec<String>, FunctionError> = arr
                .iter()
                .map(|v| match v {
                    Value::String(s) => Ok(s.clone()),
                    _ => Err(FunctionError::TypeError {
                        expected: "Array of Strings".to_string(),
                        got: format!("Array containing {}", v.type_name()),
                    }),
                })
                .collect();

            match strings {
                Ok(strs) => Ok(Value::String(strs.join(sep))),
                Err(e) => Err(e),
            }
        }
        (Value::Array(_), _) => Err(FunctionError::TypeError {
            expected: "String".to_string(),
            got: separator.type_name().to_string(),
        }),
        _ => Err(FunctionError::TypeError {
            expected: "Array".to_string(),
            got: array.type_name().to_string(),
        }),
    }
}

/// Truncate a string to a maximum length
/// truncate(str: String, len: Number) -> String
pub fn truncate(value: &Value, length: &Value) -> Result<Value, FunctionError> {
    match (value, length) {
        (Value::String(s), len_v) if len_v.is_numeric() => {
            let len = crate::numeric_value(len_v)?;
            let max_len = len.max(0.0) as usize;
            if s.len() <= max_len {
                Ok(Value::String(s.clone()))
            } else {
                let truncated: String = s.chars().take(max_len).collect();
                Ok(Value::String(truncated))
            }
        }
        (Value::String(_), _) => Err(FunctionError::TypeError {
            expected: "Number".to_string(),
            got: length.type_name().to_string(),
        }),
        _ => Err(FunctionError::TypeError {
            expected: "String".to_string(),
            got: value.type_name().to_string(),
        }),
    }
}

/// Replace all occurrences of a substring
/// replace(str: String, find: String, replacement: String) -> String
pub fn replace(value: &Value, find: &Value, replacement: &Value) -> Result<Value, FunctionError> {
    match (value, find, replacement) {
        (Value::String(s), Value::String(f), Value::String(r)) => {
            Ok(Value::String(s.replace(f, r)))
        }
        (Value::String(_), Value::String(_), _) => Err(FunctionError::TypeError {
            expected: "String".to_string(),
            got: replacement.type_name().to_string(),
        }),
        (Value::String(_), _, _) => Err(FunctionError::TypeError {
            expected: "String".to_string(),
            got: find.type_name().to_string(),
        }),
        _ => Err(FunctionError::TypeError {
            expected: "String".to_string(),
            got: value.type_name().to_string(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_upcase() {
        let result = upcase(&Value::String("hello".to_string())).unwrap();
        assert_eq!(result, Value::String("HELLO".to_string()));
    }

    #[test]
    fn test_downcase() {
        let result = downcase(&Value::String("HELLO".to_string())).unwrap();
        assert_eq!(result, Value::String("hello".to_string()));
    }

    #[test]
    fn test_capitalize() {
        let result = capitalize(&Value::String("hello world".to_string())).unwrap();
        assert_eq!(result, Value::String("Hello world".to_string()));
    }

    #[test]
    fn test_strip() {
        let result = strip(&Value::String("  hello  ".to_string())).unwrap();
        assert_eq!(result, Value::String("hello".to_string()));
    }

    #[test]
    fn test_lstrip() {
        let result = lstrip(&Value::String("  hello  ".to_string())).unwrap();
        assert_eq!(result, Value::String("hello  ".to_string()));
    }

    #[test]
    fn test_rstrip() {
        let result = rstrip(&Value::String("  hello  ".to_string())).unwrap();
        assert_eq!(result, Value::String("  hello".to_string()));
    }

    #[test]
    fn test_split() {
        let result = split(
            &Value::String("a,b,c".to_string()),
            &Value::String(",".to_string()),
        )
        .unwrap();
        assert_eq!(
            result,
            Value::Array(vec![
                Value::String("a".to_string()),
                Value::String("b".to_string()),
                Value::String("c".to_string()),
            ])
        );
    }

    #[test]
    fn test_join() {
        let arr = Value::Array(vec![
            Value::String("a".to_string()),
            Value::String("b".to_string()),
            Value::String("c".to_string()),
        ]);
        let result = join(&arr, &Value::String(",".to_string())).unwrap();
        assert_eq!(result, Value::String("a,b,c".to_string()));
    }

    #[test]
    fn test_truncate() {
        let result = truncate(
            &Value::String("hello world".to_string()),
            &Value::Number(5.0),
        )
        .unwrap();
        assert_eq!(result, Value::String("hello".to_string()));
    }

    #[test]
    fn test_replace() {
        let result = replace(
            &Value::String("hello world".to_string()),
            &Value::String("world".to_string()),
            &Value::String("rust".to_string()),
        )
        .unwrap();
        assert_eq!(result, Value::String("hello rust".to_string()));
    }

    fn s(v: &str) -> Value {
        Value::String(v.to_string())
    }

    fn non_strings() -> Vec<Value> {
        vec![
            Value::Number(1.0),
            Value::Integer(1),
            Value::Boolean(true),
            Value::Nil,
            Value::Array(vec![]),
            Value::Dictionary(std::collections::HashMap::new()),
            Value::Symbol("sym".to_string()),
        ]
    }

    type UnaryFn = fn(&Value) -> Result<Value, FunctionError>;

    #[test]
    fn test_unary_type_errors() {
        let fns: [UnaryFn; 6] = [upcase, downcase, capitalize, strip, lstrip, rstrip];
        for f in fns {
            for v in non_strings() {
                assert_eq!(
                    f(&v),
                    Err(FunctionError::TypeError {
                        expected: "String".to_string(),
                        got: v.type_name().to_string(),
                    })
                );
            }
        }
    }

    #[test]
    fn test_case_edge_cases() {
        assert_eq!(upcase(&s("")).unwrap(), s(""));
        assert_eq!(upcase(&s("MiXeD 123")).unwrap(), s("MIXED 123"));
        assert_eq!(upcase(&s("straße")).unwrap(), s("STRASSE"));
        assert_eq!(downcase(&s("")).unwrap(), s(""));
        assert_eq!(downcase(&s("ÉCOLE")).unwrap(), s("école"));
    }

    #[test]
    fn test_capitalize_edge_cases() {
        assert_eq!(capitalize(&s("")).unwrap(), s(""));
        assert_eq!(capitalize(&s("a")).unwrap(), s("A"));
        assert_eq!(capitalize(&s("hELLO WORLD")).unwrap(), s("Hello world"));
        assert_eq!(capitalize(&s("123abc")).unwrap(), s("123abc"));
        assert_eq!(capitalize(&s("élan")).unwrap(), s("Élan"));
    }

    #[test]
    fn test_strip_edge_cases() {
        assert_eq!(strip(&s("")).unwrap(), s(""));
        assert_eq!(strip(&s(" \t\n ")).unwrap(), s(""));
        assert_eq!(strip(&s("\ta b\n")).unwrap(), s("a b"));
        assert_eq!(lstrip(&s("\n\tx ")).unwrap(), s("x "));
        assert_eq!(rstrip(&s(" x\t\n")).unwrap(), s(" x"));
    }

    #[test]
    fn test_split_edge_cases() {
        // Separator not present
        assert_eq!(
            split(&s("abc"), &s(",")).unwrap(),
            Value::Array(vec![s("abc")])
        );
        // Empty input yields a single empty string
        assert_eq!(split(&s(""), &s(",")).unwrap(), Value::Array(vec![s("")]));
        // Adjacent and trailing separators produce empty parts
        assert_eq!(
            split(&s("a,,b,"), &s(",")).unwrap(),
            Value::Array(vec![s("a"), s(""), s("b"), s("")])
        );
        // Multi-character separator
        assert_eq!(
            split(&s("a::b::c"), &s("::")).unwrap(),
            Value::Array(vec![s("a"), s("b"), s("c")])
        );
    }

    #[test]
    fn test_split_type_errors() {
        for v in non_strings() {
            assert_eq!(
                split(&s("a,b"), &v),
                Err(FunctionError::TypeError {
                    expected: "String".to_string(),
                    got: v.type_name().to_string(),
                })
            );
            assert_eq!(
                split(&v, &s(",")),
                Err(FunctionError::TypeError {
                    expected: "String".to_string(),
                    got: v.type_name().to_string(),
                })
            );
        }
    }

    #[test]
    fn test_join_edge_cases() {
        assert_eq!(join(&Value::Array(vec![]), &s(",")).unwrap(), s(""));
        assert_eq!(join(&Value::Array(vec![s("a")]), &s(",")).unwrap(), s("a"));
        assert_eq!(
            join(&Value::Array(vec![s("a"), s("b")]), &s("")).unwrap(),
            s("ab")
        );
        assert_eq!(
            join(&Value::Array(vec![s("a"), s("b")]), &s(" - ")).unwrap(),
            s("a - b")
        );
    }

    #[test]
    fn test_join_type_errors() {
        // Non-string element
        assert_eq!(
            join(&Value::Array(vec![s("a"), Value::Number(1.0)]), &s(",")),
            Err(FunctionError::TypeError {
                expected: "Array of Strings".to_string(),
                got: "Array containing Number".to_string(),
            })
        );
        // Non-string separator
        assert_eq!(
            join(&Value::Array(vec![s("a")]), &Value::Nil),
            Err(FunctionError::TypeError {
                expected: "String".to_string(),
                got: "Nil".to_string(),
            })
        );
        // Non-array first argument
        assert_eq!(
            join(&s("abc"), &s(",")),
            Err(FunctionError::TypeError {
                expected: "Array".to_string(),
                got: "String".to_string(),
            })
        );
    }

    #[test]
    fn test_truncate_edge_cases() {
        // Longer limit leaves the string unchanged
        assert_eq!(truncate(&s("hi"), &Value::Number(10.0)).unwrap(), s("hi"));
        // Exact length
        assert_eq!(
            truncate(&s("hello"), &Value::Integer(5)).unwrap(),
            s("hello")
        );
        // Zero and negative lengths yield empty strings
        assert_eq!(truncate(&s("hello"), &Value::Integer(0)).unwrap(), s(""));
        assert_eq!(truncate(&s("hello"), &Value::Number(-3.0)).unwrap(), s(""));
        // Fractional length is truncated
        assert_eq!(truncate(&s("hello"), &Value::Number(2.9)).unwrap(), s("he"));
        // Decimal length
        use std::str::FromStr;
        let three = Value::Decimal(amoskeag_stdlib_operators::Decimal::from_str("3").unwrap());
        assert_eq!(truncate(&s("hello"), &three).unwrap(), s("hel"));
        // Counts characters, not bytes
        assert_eq!(
            truncate(&s("héllo wörld"), &Value::Integer(5)).unwrap(),
            s("héllo")
        );
        assert_eq!(truncate(&s(""), &Value::Integer(3)).unwrap(), s(""));
    }

    #[test]
    fn test_truncate_type_errors() {
        assert_eq!(
            truncate(&s("hello"), &s("3")),
            Err(FunctionError::TypeError {
                expected: "Number".to_string(),
                got: "String".to_string(),
            })
        );
        assert_eq!(
            truncate(&s("hello"), &Value::Nil),
            Err(FunctionError::TypeError {
                expected: "Number".to_string(),
                got: "Nil".to_string(),
            })
        );
        for v in non_strings() {
            assert_eq!(
                truncate(&v, &Value::Integer(3)),
                Err(FunctionError::TypeError {
                    expected: "String".to_string(),
                    got: v.type_name().to_string(),
                })
            );
        }
    }

    #[test]
    fn test_replace_edge_cases() {
        // Every occurrence is replaced
        assert_eq!(replace(&s("a-b-c"), &s("-"), &s("+")).unwrap(), s("a+b+c"));
        // Not found leaves the input unchanged
        assert_eq!(replace(&s("abc"), &s("z"), &s("y")).unwrap(), s("abc"));
        // Empty replacement deletes
        assert_eq!(replace(&s("banana"), &s("an"), &s("")).unwrap(), s("ba"));
        // Empty input
        assert_eq!(replace(&s(""), &s("a"), &s("b")).unwrap(), s(""));
    }

    #[test]
    fn test_replace_type_errors() {
        assert_eq!(
            replace(&s("abc"), &s("a"), &Value::Integer(1)),
            Err(FunctionError::TypeError {
                expected: "String".to_string(),
                got: "Integer".to_string(),
            })
        );
        assert_eq!(
            replace(&s("abc"), &Value::Nil, &s("b")),
            Err(FunctionError::TypeError {
                expected: "String".to_string(),
                got: "Nil".to_string(),
            })
        );
        assert_eq!(
            replace(&s("abc"), &Value::Boolean(true), &Value::Nil),
            Err(FunctionError::TypeError {
                expected: "String".to_string(),
                got: "Boolean".to_string(),
            })
        );
        assert_eq!(
            replace(&Value::Array(vec![]), &s("a"), &s("b")),
            Err(FunctionError::TypeError {
                expected: "String".to_string(),
                got: "Array".to_string(),
            })
        );
    }
}
