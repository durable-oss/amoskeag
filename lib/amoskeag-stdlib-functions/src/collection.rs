//! Collection manipulation functions for Amoskeag

use crate::{FunctionError, Value};

/// Get the size/length of a collection
/// size(val: String | Array | Dictionary) -> Number
pub fn size(value: &Value) -> Result<Value, FunctionError> {
    match value {
        Value::String(s) => Ok(Value::Integer(s.len() as i64)),
        Value::Array(arr) => Ok(Value::Integer(arr.len() as i64)),
        Value::Dictionary(dict) => Ok(Value::Integer(dict.len() as i64)),
        _ => Err(FunctionError::TypeError {
            expected: "String, Array, or Dictionary".to_string(),
            got: value.type_name().to_string(),
        }),
    }
}

/// Get the first element of an array
/// first(arr: Array) -> Any
pub fn first(value: &Value) -> Result<Value, FunctionError> {
    match value {
        Value::Array(arr) => Ok(arr.first().cloned().unwrap_or(Value::Nil)),
        _ => Err(FunctionError::TypeError {
            expected: "Array".to_string(),
            got: value.type_name().to_string(),
        }),
    }
}

/// Get the last element of an array
/// last(arr: Array) -> Any
pub fn last(value: &Value) -> Result<Value, FunctionError> {
    match value {
        Value::Array(arr) => Ok(arr.last().cloned().unwrap_or(Value::Nil)),
        _ => Err(FunctionError::TypeError {
            expected: "Array".to_string(),
            got: value.type_name().to_string(),
        }),
    }
}

/// Check if an array contains a value
/// contains(arr: Array, val: Any) -> Boolean
pub fn contains(array: &Value, value: &Value) -> Result<Value, FunctionError> {
    match array {
        Value::Array(arr) => Ok(Value::Boolean(arr.contains(value))),
        Value::String(s) => {
            // Also support checking if a string contains a substring
            match value {
                Value::String(substr) => Ok(Value::Boolean(s.contains(substr.as_str()))),
                _ => Err(FunctionError::TypeError {
                    expected: "String".to_string(),
                    got: value.type_name().to_string(),
                }),
            }
        }
        _ => Err(FunctionError::TypeError {
            expected: "Array or String".to_string(),
            got: array.type_name().to_string(),
        }),
    }
}

/// Sum an array of numbers
/// sum(arr: Array) -> Number
pub fn sum(value: &Value) -> Result<Value, FunctionError> {
    let Value::Array(arr) = value else {
        return Err(FunctionError::TypeError {
            expected: "Array".to_string(),
            got: value.type_name().to_string(),
        });
    };

    if arr.is_empty() {
        return Ok(Value::Integer(0));
    }

    // Summing a column of money is the canonical reason Decimal exists, so
    // when every element is exact the total is accumulated with exact
    // arithmetic rather than through f64. Mixing Number with Decimal is
    // refused here for the same reason the `+` operator refuses it.
    let mut acc = arr[0].clone();
    if !acc.is_numeric() {
        return Err(FunctionError::TypeError {
            expected: "Array of Numbers".to_string(),
            got: format!("Array containing {}", acc.type_name()),
        });
    }

    for item in &arr[1..] {
        if !item.is_numeric() {
            return Err(FunctionError::TypeError {
                expected: "Array of Numbers".to_string(),
                got: format!("Array containing {}", item.type_name()),
            });
        }
        acc = amoskeag_stdlib_operators::add(&acc, item)?;
    }

    Ok(acc)
}

/// Calculate the average of an array of numbers
/// avg(arr: Array) -> Number
pub fn avg(value: &Value) -> Result<Value, FunctionError> {
    match value {
        Value::Array(arr) => {
            if arr.is_empty() {
                return Ok(Value::Nil);
            }

            // Divide through the operator so an exact total stays exact where
            // the division is representable, and so the count promotes
            // correctly rather than forcing f64.
            let total = sum(value)?;
            let count = i64::try_from(arr.len()).map_err(|_| FunctionError::ValueError {
                message: "array too large to average".to_string(),
            })?;
            amoskeag_stdlib_operators::divide(&total, &Value::Integer(count))
                .map_err(FunctionError::from)
        }
        _ => Err(FunctionError::TypeError {
            expected: "Array".to_string(),
            got: value.type_name().to_string(),
        }),
    }
}

/// Sort an array (ascending order)
/// sort(arr: Array) -> Array
pub fn sort(value: &Value) -> Result<Value, FunctionError> {
    match value {
        Value::Array(arr) => {
            let mut sorted = arr.clone();

            // Check if all elements are numbers or all are strings
            let all_numbers = arr.iter().all(|v| v.is_numeric());
            let all_strings = arr.iter().all(|v| matches!(v, Value::String(_)));

            if all_numbers {
                sorted.sort_by(|a, b| {
                    if let (Ok(x), Ok(y)) = (crate::numeric_value(a), crate::numeric_value(b)) {
                        x.partial_cmp(&y).unwrap_or(std::cmp::Ordering::Equal)
                    } else {
                        std::cmp::Ordering::Equal
                    }
                });
                Ok(Value::Array(sorted))
            } else if all_strings {
                sorted.sort_by(|a, b| {
                    if let (Value::String(x), Value::String(y)) = (a, b) {
                        x.cmp(y)
                    } else {
                        std::cmp::Ordering::Equal
                    }
                });
                Ok(Value::Array(sorted))
            } else {
                Err(FunctionError::InvalidOperation {
                    message: "Array must contain all Numbers or all Strings to sort".to_string(),
                })
            }
        }
        _ => Err(FunctionError::TypeError {
            expected: "Array".to_string(),
            got: value.type_name().to_string(),
        }),
    }
}

/// Get the keys of a dictionary
/// keys(dict: Dictionary) -> Array
pub fn keys(value: &Value) -> Result<Value, FunctionError> {
    match value {
        Value::Dictionary(dict) => {
            let mut key_list: Vec<String> = dict.keys().cloned().collect();
            key_list.sort();
            let keys: Vec<Value> = key_list.into_iter().map(Value::String).collect();
            Ok(Value::Array(keys))
        }
        _ => Err(FunctionError::TypeError {
            expected: "Dictionary".to_string(),
            got: value.type_name().to_string(),
        }),
    }
}

/// Get the values of a dictionary
/// values(dict: Dictionary) -> Array
pub fn values(value: &Value) -> Result<Value, FunctionError> {
    match value {
        Value::Dictionary(dict) => {
            let values: Vec<Value> = dict.values().cloned().collect();
            Ok(Value::Array(values))
        }
        _ => Err(FunctionError::TypeError {
            expected: "Dictionary".to_string(),
            got: value.type_name().to_string(),
        }),
    }
}

/// Reverse an array
/// reverse(arr: Array) -> Array
pub fn reverse(value: &Value) -> Result<Value, FunctionError> {
    match value {
        Value::Array(arr) => {
            let mut reversed = arr.clone();
            reversed.reverse();
            Ok(Value::Array(reversed))
        }
        _ => Err(FunctionError::TypeError {
            expected: "Array".to_string(),
            got: value.type_name().to_string(),
        }),
    }
}

/// Get element at index (0-based)
/// at(arr: Array, index: Number) -> Any
pub fn at(array: &Value, index: &Value) -> Result<Value, FunctionError> {
    match (array, index) {
        // Index literals lex as Integer, so match any numeric variant here.
        (Value::Array(arr), idx) if idx.is_numeric() => {
            let i = crate::numeric_value(idx)? as i64;
            let actual_index = if i < 0 {
                // Support negative indexing
                (arr.len() as i64 + i) as usize
            } else {
                i as usize
            };

            Ok(arr.get(actual_index).cloned().unwrap_or(Value::Nil))
        }
        (Value::Array(_), _) => Err(FunctionError::TypeError {
            expected: "Number".to_string(),
            got: index.type_name().to_string(),
        }),
        _ => Err(FunctionError::TypeError {
            expected: "Array".to_string(),
            got: array.type_name().to_string(),
        }),
    }
}

/// Remove duplicate elements from an array
/// uniq(arr: Array) -> Array
pub fn uniq(value: &Value) -> Result<Value, FunctionError> {
    match value {
        Value::Array(arr) => {
            let mut seen = Vec::new();
            let mut unique = Vec::new();

            for item in arr {
                if !seen.contains(item) {
                    seen.push(item.clone());
                    unique.push(item.clone());
                }
            }

            Ok(Value::Array(unique))
        }
        _ => Err(FunctionError::TypeError {
            expected: "Array".to_string(),
            got: value.type_name().to_string(),
        }),
    }
}

/// Group array elements by a key
/// group_by(arr: Array, key: String) -> Dictionary
pub fn group_by(array: &Value, key: &Value) -> Result<Value, FunctionError> {
    match (array, key) {
        (Value::Array(arr), Value::String(key_str)) => {
            let mut groups = std::collections::HashMap::new();

            for item in arr {
                match item {
                    Value::Dictionary(dict) => {
                        if let Some(key_value) = dict.get(key_str) {
                            // Convert the key value to a string for grouping
                            let group_key = match key_value {
                                Value::String(s) => s.clone(),
                                v if v.is_numeric() => v.to_string(),
                                Value::Boolean(b) => b.to_string(),
                                Value::Nil => "nil".to_string(),
                                _ => continue, // Skip complex types
                            };

                            groups
                                .entry(group_key)
                                .or_insert_with(Vec::new)
                                .push(item.clone());
                        }
                    }
                    _ => {
                        return Err(FunctionError::TypeError {
                            expected: "Array of Dictionaries".to_string(),
                            got: format!("Array containing {}", item.type_name()),
                        })
                    }
                }
            }

            // Convert HashMap<String, Vec<Value>> to HashMap<String, Value>
            let result: std::collections::HashMap<String, Value> = groups
                .into_iter()
                .map(|(k, v)| (k, Value::Array(v)))
                .collect();

            Ok(Value::Dictionary(result))
        }
        (Value::Array(_), _) => Err(FunctionError::TypeError {
            expected: "String".to_string(),
            got: key.type_name().to_string(),
        }),
        _ => Err(FunctionError::TypeError {
            expected: "Array".to_string(),
            got: array.type_name().to_string(),
        }),
    }
}

/// Map a key from an array of dictionaries to an array of values
/// map(arr: Array, key: String) -> Array
pub fn map(array: &Value, key: &Value) -> Result<Value, FunctionError> {
    match (array, key) {
        (Value::Array(arr), Value::String(key_str)) => {
            let mut result = Vec::new();

            for item in arr {
                match item {
                    Value::Dictionary(dict) => {
                        if let Some(value) = dict.get(key_str) {
                            result.push(value.clone());
                        } else {
                            result.push(Value::Nil);
                        }
                    }
                    _ => {
                        return Err(FunctionError::TypeError {
                            expected: "Array of Dictionaries".to_string(),
                            got: format!("Array containing {}", item.type_name()),
                        })
                    }
                }
            }

            Ok(Value::Array(result))
        }
        (Value::Array(_), _) => Err(FunctionError::TypeError {
            expected: "String".to_string(),
            got: key.type_name().to_string(),
        }),
        _ => Err(FunctionError::TypeError {
            expected: "Array".to_string(),
            got: array.type_name().to_string(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn test_size() {
        assert_eq!(
            size(&Value::String("hello".to_string())).unwrap(),
            Value::Integer(5)
        );
        assert_eq!(
            size(&Value::Array(vec![
                Value::Number(1.0),
                Value::Number(2.0),
                Value::Number(3.0)
            ]))
            .unwrap(),
            Value::Integer(3)
        );
    }

    #[test]
    fn test_first() {
        let arr = Value::Array(vec![Value::Number(1.0), Value::Number(2.0)]);
        assert_eq!(first(&arr).unwrap(), Value::Number(1.0));

        let empty = Value::Array(vec![]);
        assert_eq!(first(&empty).unwrap(), Value::Nil);
    }

    #[test]
    fn test_last() {
        let arr = Value::Array(vec![Value::Number(1.0), Value::Number(2.0)]);
        assert_eq!(last(&arr).unwrap(), Value::Number(2.0));

        let empty = Value::Array(vec![]);
        assert_eq!(last(&empty).unwrap(), Value::Nil);
    }

    #[test]
    fn test_contains() {
        let arr = Value::Array(vec![Value::Number(1.0), Value::Number(2.0)]);
        assert_eq!(
            contains(&arr, &Value::Number(2.0)).unwrap(),
            Value::Boolean(true)
        );
        assert_eq!(
            contains(&arr, &Value::Number(3.0)).unwrap(),
            Value::Boolean(false)
        );
    }

    #[test]
    fn test_contains_string() {
        let s = Value::String("hello world".to_string());
        assert_eq!(
            contains(&s, &Value::String("world".to_string())).unwrap(),
            Value::Boolean(true)
        );
        assert_eq!(
            contains(&s, &Value::String("foo".to_string())).unwrap(),
            Value::Boolean(false)
        );
    }

    #[test]
    fn test_sum() {
        let arr = Value::Array(vec![
            Value::Number(1.0),
            Value::Number(2.0),
            Value::Number(3.0),
        ]);
        assert_eq!(sum(&arr).unwrap(), Value::Number(6.0));
    }

    #[test]
    fn test_avg() {
        let arr = Value::Array(vec![
            Value::Number(1.0),
            Value::Number(2.0),
            Value::Number(3.0),
        ]);
        assert_eq!(avg(&arr).unwrap(), Value::Number(2.0));

        let empty = Value::Array(vec![]);
        assert_eq!(avg(&empty).unwrap(), Value::Nil);
    }

    #[test]
    fn test_sort_numbers() {
        let arr = Value::Array(vec![
            Value::Number(3.0),
            Value::Number(1.0),
            Value::Number(2.0),
        ]);
        let sorted = sort(&arr).unwrap();
        assert_eq!(
            sorted,
            Value::Array(vec![
                Value::Number(1.0),
                Value::Number(2.0),
                Value::Number(3.0)
            ])
        );
    }

    #[test]
    fn test_sort_strings() {
        let arr = Value::Array(vec![
            Value::String("c".to_string()),
            Value::String("a".to_string()),
            Value::String("b".to_string()),
        ]);
        let sorted = sort(&arr).unwrap();
        assert_eq!(
            sorted,
            Value::Array(vec![
                Value::String("a".to_string()),
                Value::String("b".to_string()),
                Value::String("c".to_string()),
            ])
        );
    }

    #[test]
    fn test_keys() {
        let mut dict = HashMap::new();
        dict.insert("a".to_string(), Value::Number(1.0));
        dict.insert("b".to_string(), Value::Number(2.0));
        let d = Value::Dictionary(dict);

        let result = keys(&d).unwrap();
        // Keys should be sorted
        assert_eq!(
            result,
            Value::Array(vec![
                Value::String("a".to_string()),
                Value::String("b".to_string()),
            ])
        );
    }

    #[test]
    fn test_values() {
        let mut dict = HashMap::new();
        dict.insert("a".to_string(), Value::Number(1.0));
        let d = Value::Dictionary(dict);

        let result = values(&d).unwrap();
        assert!(matches!(result, Value::Array(_)));
    }

    #[test]
    fn test_reverse() {
        let arr = Value::Array(vec![
            Value::Number(1.0),
            Value::Number(2.0),
            Value::Number(3.0),
        ]);
        let reversed = reverse(&arr).unwrap();
        assert_eq!(
            reversed,
            Value::Array(vec![
                Value::Number(3.0),
                Value::Number(2.0),
                Value::Number(1.0)
            ])
        );
    }

    #[test]
    fn test_at() {
        let arr = Value::Array(vec![
            Value::Number(1.0),
            Value::Number(2.0),
            Value::Number(3.0),
        ]);

        assert_eq!(at(&arr, &Value::Number(0.0)).unwrap(), Value::Number(1.0));
        assert_eq!(at(&arr, &Value::Number(2.0)).unwrap(), Value::Number(3.0));
        assert_eq!(at(&arr, &Value::Number(10.0)).unwrap(), Value::Nil);

        // Test negative indexing
        assert_eq!(at(&arr, &Value::Number(-1.0)).unwrap(), Value::Number(3.0));
    }

    #[test]
    fn test_uniq() {
        let arr = Value::Array(vec![
            Value::Number(1.0),
            Value::Number(2.0),
            Value::Number(1.0),
            Value::Number(3.0),
            Value::Number(2.0),
        ]);
        let result = uniq(&arr).unwrap();
        assert_eq!(
            result,
            Value::Array(vec![
                Value::Number(1.0),
                Value::Number(2.0),
                Value::Number(3.0),
            ])
        );

        // Test with strings
        let arr_str = Value::Array(vec![
            Value::String("a".to_string()),
            Value::String("b".to_string()),
            Value::String("a".to_string()),
            Value::String("c".to_string()),
        ]);
        let result_str = uniq(&arr_str).unwrap();
        assert_eq!(
            result_str,
            Value::Array(vec![
                Value::String("a".to_string()),
                Value::String("b".to_string()),
                Value::String("c".to_string()),
            ])
        );

        // Test empty array
        let empty = Value::Array(vec![]);
        assert_eq!(uniq(&empty).unwrap(), Value::Array(vec![]));
    }

    #[test]
    fn test_group_by() {
        // Create test data: array of dictionaries with a "type" field
        let mut dict1 = HashMap::new();
        dict1.insert("type".to_string(), Value::String("fruit".to_string()));
        dict1.insert("name".to_string(), Value::String("apple".to_string()));

        let mut dict2 = HashMap::new();
        dict2.insert("type".to_string(), Value::String("vegetable".to_string()));
        dict2.insert("name".to_string(), Value::String("carrot".to_string()));

        let mut dict3 = HashMap::new();
        dict3.insert("type".to_string(), Value::String("fruit".to_string()));
        dict3.insert("name".to_string(), Value::String("banana".to_string()));

        let arr = Value::Array(vec![
            Value::Dictionary(dict1.clone()),
            Value::Dictionary(dict2.clone()),
            Value::Dictionary(dict3.clone()),
        ]);

        let result = group_by(&arr, &Value::String("type".to_string())).unwrap();

        match result {
            Value::Dictionary(groups) => {
                assert_eq!(groups.len(), 2);

                // Check fruit group
                if let Some(Value::Array(fruits)) = groups.get("fruit") {
                    assert_eq!(fruits.len(), 2);
                }

                // Check vegetable group
                if let Some(Value::Array(vegetables)) = groups.get("vegetable") {
                    assert_eq!(vegetables.len(), 1);
                }
            }
            _ => panic!("Expected Dictionary result"),
        }
    }

    #[test]
    fn test_group_by_with_numbers() {
        let mut dict1 = HashMap::new();
        dict1.insert("score".to_string(), Value::Number(100.0));
        dict1.insert("name".to_string(), Value::String("alice".to_string()));

        let mut dict2 = HashMap::new();
        dict2.insert("score".to_string(), Value::Number(95.0));
        dict2.insert("name".to_string(), Value::String("bob".to_string()));

        let mut dict3 = HashMap::new();
        dict3.insert("score".to_string(), Value::Number(100.0));
        dict3.insert("name".to_string(), Value::String("charlie".to_string()));

        let arr = Value::Array(vec![
            Value::Dictionary(dict1),
            Value::Dictionary(dict2),
            Value::Dictionary(dict3),
        ]);

        let result = group_by(&arr, &Value::String("score".to_string())).unwrap();

        match result {
            Value::Dictionary(groups) => {
                assert_eq!(groups.len(), 2);

                // Check 100 group
                if let Some(Value::Array(perfect_scores)) = groups.get("100") {
                    assert_eq!(perfect_scores.len(), 2);
                }

                // Check 95 group
                if let Some(Value::Array(high_scores)) = groups.get("95") {
                    assert_eq!(high_scores.len(), 1);
                }
            }
            _ => panic!("Expected Dictionary result"),
        }
    }

    #[test]
    fn test_map() {
        let mut dict1 = HashMap::new();
        dict1.insert("name".to_string(), Value::String("alice".to_string()));
        dict1.insert("age".to_string(), Value::Number(30.0));

        let mut dict2 = HashMap::new();
        dict2.insert("name".to_string(), Value::String("bob".to_string()));
        dict2.insert("age".to_string(), Value::Number(25.0));

        let mut dict3 = HashMap::new();
        dict3.insert("name".to_string(), Value::String("charlie".to_string()));
        dict3.insert("age".to_string(), Value::Number(35.0));

        let arr = Value::Array(vec![
            Value::Dictionary(dict1),
            Value::Dictionary(dict2),
            Value::Dictionary(dict3),
        ]);

        // Test mapping "name" key
        let result = map(&arr, &Value::String("name".to_string())).unwrap();
        assert_eq!(
            result,
            Value::Array(vec![
                Value::String("alice".to_string()),
                Value::String("bob".to_string()),
                Value::String("charlie".to_string()),
            ])
        );

        // Test mapping "age" key
        let result = map(&arr, &Value::String("age".to_string())).unwrap();
        assert_eq!(
            result,
            Value::Array(vec![
                Value::Number(30.0),
                Value::Number(25.0),
                Value::Number(35.0),
            ])
        );
    }

    #[test]
    fn test_map_missing_key() {
        let mut dict1 = HashMap::new();
        dict1.insert("name".to_string(), Value::String("alice".to_string()));

        let mut dict2 = HashMap::new();
        dict2.insert("name".to_string(), Value::String("bob".to_string()));
        dict2.insert("age".to_string(), Value::Number(25.0));

        let arr = Value::Array(vec![Value::Dictionary(dict1), Value::Dictionary(dict2)]);

        // Test mapping "age" key where first dict doesn't have it
        let result = map(&arr, &Value::String("age".to_string())).unwrap();
        assert_eq!(result, Value::Array(vec![Value::Nil, Value::Number(25.0),]));
    }

    fn s(v: &str) -> Value {
        Value::String(v.to_string())
    }

    fn dec(v: &str) -> Value {
        use std::str::FromStr;
        Value::Decimal(amoskeag_stdlib_operators::Decimal::from_str(v).unwrap())
    }

    fn dict(pairs: &[(&str, Value)]) -> Value {
        Value::Dictionary(
            pairs
                .iter()
                .map(|(k, v)| (k.to_string(), v.clone()))
                .collect(),
        )
    }

    fn type_error(expected: &str, got: &str) -> Result<Value, FunctionError> {
        Err(FunctionError::TypeError {
            expected: expected.to_string(),
            got: got.to_string(),
        })
    }

    #[test]
    fn test_size_edge_cases() {
        assert_eq!(size(&s("")).unwrap(), Value::Integer(0));
        assert_eq!(size(&Value::Array(vec![])).unwrap(), Value::Integer(0));
        assert_eq!(
            size(&dict(&[("a", Value::Nil), ("b", Value::Nil)])).unwrap(),
            Value::Integer(2)
        );
        assert_eq!(
            size(&Value::Number(1.0)),
            type_error("String, Array, or Dictionary", "Number")
        );
        assert_eq!(
            size(&Value::Nil),
            type_error("String, Array, or Dictionary", "Nil")
        );
    }

    #[test]
    fn test_first_last_type_errors() {
        assert_eq!(first(&s("abc")), type_error("Array", "String"));
        assert_eq!(first(&Value::Nil), type_error("Array", "Nil"));
        assert_eq!(last(&s("abc")), type_error("Array", "String"));
        assert_eq!(last(&Value::Integer(1)), type_error("Array", "Integer"));
    }

    #[test]
    fn test_contains_edge_cases() {
        assert_eq!(
            contains(&Value::Array(vec![]), &Value::Number(1.0)).unwrap(),
            Value::Boolean(false)
        );
        assert_eq!(
            contains(&Value::Array(vec![s("a"), Value::Nil]), &Value::Nil).unwrap(),
            Value::Boolean(true)
        );
        // Empty substring is always contained
        assert_eq!(contains(&s("abc"), &s("")).unwrap(), Value::Boolean(true));
        assert_eq!(contains(&s(""), &s("a")).unwrap(), Value::Boolean(false));
    }

    #[test]
    fn test_contains_type_errors() {
        assert_eq!(
            contains(&s("abc"), &Value::Number(1.0)),
            type_error("String", "Number")
        );
        assert_eq!(
            contains(&Value::Number(1.0), &Value::Number(1.0)),
            type_error("Array or String", "Number")
        );
        assert_eq!(
            contains(&dict(&[]), &s("a")),
            type_error("Array or String", "Dictionary")
        );
    }

    #[test]
    fn test_sum_edge_cases() {
        // Empty sums to Integer zero
        assert_eq!(sum(&Value::Array(vec![])).unwrap(), Value::Integer(0));
        // Single element is returned as-is
        assert_eq!(
            sum(&Value::Array(vec![Value::Number(2.5)])).unwrap(),
            Value::Number(2.5)
        );
        // Integers stay exact
        assert_eq!(
            sum(&Value::Array(vec![Value::Integer(1), Value::Integer(2)])).unwrap(),
            Value::Integer(3)
        );
        // Integer + Number promotes to Number
        assert_eq!(
            sum(&Value::Array(vec![Value::Integer(1), Value::Number(0.5)])).unwrap(),
            Value::Number(1.5)
        );
        // Decimals sum exactly
        let total = sum(&Value::Array(vec![
            dec("0.10"),
            dec("0.20"),
            Value::Integer(1),
        ]))
        .unwrap();
        assert!(matches!(total, Value::Decimal(_)));
        assert_eq!(total, dec("1.30"));
        // Negatives
        assert_eq!(
            sum(&Value::Array(vec![Value::Number(-1.0), Value::Number(1.0)])).unwrap(),
            Value::Number(0.0)
        );
    }

    #[test]
    fn test_sum_errors() {
        assert_eq!(sum(&s("abc")), type_error("Array", "String"));
        assert_eq!(
            sum(&Value::Array(vec![s("a"), Value::Number(1.0)])),
            type_error("Array of Numbers", "Array containing String")
        );
        assert_eq!(
            sum(&Value::Array(vec![Value::Number(1.0), Value::Nil])),
            type_error("Array of Numbers", "Array containing Nil")
        );
        // Mixing Number and Decimal is refused
        assert!(matches!(
            sum(&Value::Array(vec![Value::Number(1.0), dec("1")])),
            Err(FunctionError::InvalidOperation { .. })
        ));
    }

    #[test]
    fn test_avg_edge_cases() {
        // Integer average promotes to Number rather than truncating
        assert_eq!(
            avg(&Value::Array(vec![Value::Integer(1), Value::Integer(2)])).unwrap(),
            Value::Number(1.5)
        );
        // Decimal average stays exact
        let result = avg(&Value::Array(vec![dec("1.00"), dec("2.00")])).unwrap();
        assert!(matches!(result, Value::Decimal(_)));
        assert_eq!(result, dec("1.5"));
        // Single element
        assert_eq!(
            avg(&Value::Array(vec![Value::Number(-4.0)])).unwrap(),
            Value::Number(-4.0)
        );
    }

    #[test]
    fn test_avg_errors() {
        assert_eq!(avg(&Value::Nil), type_error("Array", "Nil"));
        assert_eq!(
            avg(&Value::Array(vec![Value::Number(1.0), s("x")])),
            type_error("Array of Numbers", "Array containing String")
        );
        assert!(matches!(
            avg(&Value::Array(vec![dec("1"), Value::Number(1.0)])),
            Err(FunctionError::InvalidOperation { .. })
        ));
    }

    #[test]
    fn test_sort_edge_cases() {
        assert_eq!(sort(&Value::Array(vec![])).unwrap(), Value::Array(vec![]));
        // Mixed numeric representations sort by value
        assert_eq!(
            sort(&Value::Array(vec![
                Value::Integer(3),
                dec("1.5"),
                Value::Number(-2.0)
            ]))
            .unwrap(),
            Value::Array(vec![Value::Number(-2.0), dec("1.5"), Value::Integer(3)])
        );
        // Strings sort lexicographically (uppercase before lowercase)
        assert_eq!(
            sort(&Value::Array(vec![s("b"), s("a"), s("B")])).unwrap(),
            Value::Array(vec![s("B"), s("a"), s("b")])
        );
    }

    #[test]
    fn test_sort_errors() {
        assert!(matches!(
            sort(&Value::Array(vec![Value::Number(1.0), s("a")])),
            Err(FunctionError::InvalidOperation { .. })
        ));
        assert!(matches!(
            sort(&Value::Array(vec![Value::Nil])),
            Err(FunctionError::InvalidOperation { .. })
        ));
        assert_eq!(sort(&s("cba")), type_error("Array", "String"));
    }

    #[test]
    fn test_dictionary_accessors_edge_cases() {
        assert_eq!(keys(&dict(&[])).unwrap(), Value::Array(vec![]));
        assert_eq!(values(&dict(&[])).unwrap(), Value::Array(vec![]));
        assert_eq!(
            values(&dict(&[("only", Value::Integer(1))])).unwrap(),
            Value::Array(vec![Value::Integer(1)])
        );
        assert_eq!(
            keys(&Value::Array(vec![])),
            type_error("Dictionary", "Array")
        );
        assert_eq!(values(&s("x")), type_error("Dictionary", "String"));
    }

    #[test]
    fn test_reverse_edge_cases() {
        assert_eq!(
            reverse(&Value::Array(vec![])).unwrap(),
            Value::Array(vec![])
        );
        assert_eq!(reverse(&s("abc")), type_error("Array", "String"));
    }

    #[test]
    fn test_at_edge_cases() {
        let arr = Value::Array(vec![s("a"), s("b"), s("c")]);
        // Integer and Decimal indices
        assert_eq!(at(&arr, &Value::Integer(1)).unwrap(), s("b"));
        assert_eq!(at(&arr, &dec("2")).unwrap(), s("c"));
        // Negative indices
        assert_eq!(at(&arr, &Value::Integer(-3)).unwrap(), s("a"));
        assert_eq!(at(&arr, &Value::Integer(-4)).unwrap(), Value::Nil);
        // Empty array
        assert_eq!(
            at(&Value::Array(vec![]), &Value::Integer(0)).unwrap(),
            Value::Nil
        );
        assert_eq!(
            at(&Value::Array(vec![]), &Value::Integer(-1)).unwrap(),
            Value::Nil
        );
    }

    #[test]
    fn test_at_type_errors() {
        let arr = Value::Array(vec![s("a")]);
        assert_eq!(at(&arr, &s("0")), type_error("Number", "String"));
        assert_eq!(at(&arr, &Value::Nil), type_error("Number", "Nil"));
        assert_eq!(
            at(&s("abc"), &Value::Integer(0)),
            type_error("Array", "String")
        );
    }

    #[test]
    fn test_uniq_edge_cases() {
        assert_eq!(
            uniq(&Value::Array(vec![s("a"), s("a"), s("a")])).unwrap(),
            Value::Array(vec![s("a")])
        );
        // First occurrence order is kept
        assert_eq!(
            uniq(&Value::Array(vec![
                Value::Integer(2),
                Value::Integer(1),
                Value::Integer(2),
                Value::Nil,
                Value::Nil
            ]))
            .unwrap(),
            Value::Array(vec![Value::Integer(2), Value::Integer(1), Value::Nil])
        );
        assert_eq!(uniq(&Value::Nil), type_error("Array", "Nil"));
    }

    #[test]
    fn test_group_by_key_kinds() {
        let arr = Value::Array(vec![
            dict(&[("k", Value::Boolean(true)), ("id", Value::Integer(1))]),
            dict(&[("k", Value::Boolean(false)), ("id", Value::Integer(2))]),
            dict(&[("k", Value::Nil), ("id", Value::Integer(3))]),
            dict(&[("k", Value::Integer(7)), ("id", Value::Integer(4))]),
            dict(&[("k", Value::Boolean(true)), ("id", Value::Integer(5))]),
            // Complex key values are skipped
            dict(&[("k", Value::Array(vec![])), ("id", Value::Integer(6))]),
            dict(&[("k", dict(&[])), ("id", Value::Integer(7))]),
            // Missing key is skipped
            dict(&[("id", Value::Integer(8))]),
        ]);
        let Value::Dictionary(groups) = group_by(&arr, &s("k")).unwrap() else {
            panic!("Expected Dictionary");
        };
        let mut group_keys: Vec<&String> = groups.keys().collect();
        group_keys.sort();
        assert_eq!(group_keys, vec!["7", "false", "nil", "true"]);
        let Value::Array(trues) = &groups["true"] else {
            panic!("Expected Array");
        };
        assert_eq!(trues.len(), 2);
        let Value::Array(nils) = &groups["nil"] else {
            panic!("Expected Array");
        };
        assert_eq!(nils.len(), 1);
    }

    #[test]
    fn test_group_by_empty() {
        assert_eq!(
            group_by(&Value::Array(vec![]), &s("k")).unwrap(),
            Value::Dictionary(HashMap::new())
        );
    }

    #[test]
    fn test_group_by_errors() {
        assert_eq!(
            group_by(&Value::Array(vec![Value::Integer(1)]), &s("k")),
            type_error("Array of Dictionaries", "Array containing Integer")
        );
        assert_eq!(
            group_by(&Value::Array(vec![]), &Value::Integer(1)),
            type_error("String", "Integer")
        );
        assert_eq!(
            group_by(&dict(&[]), &s("k")),
            type_error("Array", "Dictionary")
        );
    }

    #[test]
    fn test_map_edge_cases() {
        assert_eq!(
            map(&Value::Array(vec![]), &s("k")).unwrap(),
            Value::Array(vec![])
        );
        assert_eq!(
            map(&Value::Array(vec![dict(&[])]), &s("k")).unwrap(),
            Value::Array(vec![Value::Nil])
        );
    }

    #[test]
    fn test_map_errors() {
        assert_eq!(
            map(&Value::Array(vec![dict(&[]), s("x")]), &s("k")),
            type_error("Array of Dictionaries", "Array containing String")
        );
        assert_eq!(
            map(&Value::Array(vec![]), &Value::Nil),
            type_error("String", "Nil")
        );
        assert_eq!(map(&s("x"), &s("k")), type_error("Array", "String"));
    }
}
