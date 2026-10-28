//! Constraint solver module
//!
//! Solves constraints to find input values that satisfy certain conditions.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// A constraint on a variable
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Constraint {
    /// Variable equals a specific value
    Equal { variable: String, value: f64 },
    /// Variable is not equal to a value
    NotEqual { variable: String, value: f64 },
    /// Variable is less than a value
    LessThan { variable: String, value: f64 },
    /// Variable is greater than a value
    GreaterThan { variable: String, value: f64 },
    /// Variable is less than or equal to a value
    LessEqual { variable: String, value: f64 },
    /// Variable is greater than or equal to a value
    GreaterEqual { variable: String, value: f64 },
    /// Variable is within a range
    InRange {
        variable: String,
        min: f64,
        max: f64,
    },
    /// Variable is a string
    IsString { variable: String },
    /// Variable is a number
    IsNumber { variable: String },
    /// Variable is a boolean
    IsBoolean { variable: String },
    /// Variable is nil
    IsNil { variable: String },
    /// Conjunction (AND) of constraints
    And(Vec<Constraint>),
    /// Disjunction (OR) of constraints
    Or(Vec<Constraint>),
}

impl Constraint {
    /// Check if a solution satisfies this constraint
    pub fn is_satisfied(&self, solution: &Solution) -> bool {
        match self {
            Constraint::Equal { variable, value } => solution
                .values
                .get(variable)
                .map(|v| (v - value).abs() < f64::EPSILON)
                .unwrap_or(false),
            Constraint::NotEqual { variable, value } => solution
                .values
                .get(variable)
                .map(|v| (v - value).abs() >= f64::EPSILON)
                .unwrap_or(true),
            Constraint::LessThan { variable, value } => solution
                .values
                .get(variable)
                .map(|v| v < value)
                .unwrap_or(false),
            Constraint::GreaterThan { variable, value } => solution
                .values
                .get(variable)
                .map(|v| v > value)
                .unwrap_or(false),
            Constraint::LessEqual { variable, value } => solution
                .values
                .get(variable)
                .map(|v| v <= value)
                .unwrap_or(false),
            Constraint::GreaterEqual { variable, value } => solution
                .values
                .get(variable)
                .map(|v| v >= value)
                .unwrap_or(false),
            Constraint::InRange { variable, min, max } => solution
                .values
                .get(variable)
                .map(|v| v >= min && v <= max)
                .unwrap_or(false),
            Constraint::And(constraints) => constraints.iter().all(|c| c.is_satisfied(solution)),
            Constraint::Or(constraints) => constraints.iter().any(|c| c.is_satisfied(solution)),
            _ => true, // Type constraints are handled differently
        }
    }

    /// Negate a constraint
    pub fn negate(&self) -> Constraint {
        match self {
            Constraint::Equal { variable, value } => Constraint::NotEqual {
                variable: variable.clone(),
                value: *value,
            },
            Constraint::NotEqual { variable, value } => Constraint::Equal {
                variable: variable.clone(),
                value: *value,
            },
            Constraint::LessThan { variable, value } => Constraint::GreaterEqual {
                variable: variable.clone(),
                value: *value,
            },
            Constraint::GreaterThan { variable, value } => Constraint::LessEqual {
                variable: variable.clone(),
                value: *value,
            },
            Constraint::LessEqual { variable, value } => Constraint::GreaterThan {
                variable: variable.clone(),
                value: *value,
            },
            Constraint::GreaterEqual { variable, value } => Constraint::LessThan {
                variable: variable.clone(),
                value: *value,
            },
            Constraint::And(constraints) => {
                Constraint::Or(constraints.iter().map(|c| c.negate()).collect())
            }
            Constraint::Or(constraints) => {
                Constraint::And(constraints.iter().map(|c| c.negate()).collect())
            }
            other => other.clone(), // Some constraints can't be easily negated
        }
    }
}

/// A solution to a set of constraints
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Solution {
    /// Variable assignments
    pub values: HashMap<String, f64>,
    /// Whether this is a satisfying solution
    pub satisfies: bool,
}

impl Solution {
    /// Create a new empty solution
    pub fn new() -> Self {
        Self {
            values: HashMap::new(),
            satisfies: true,
        }
    }

    /// Add a variable assignment to the solution
    pub fn assign(&mut self, variable: String, value: f64) {
        self.values.insert(variable, value);
    }
}

impl Default for Solution {
    fn default() -> Self {
        Self::new()
    }
}

/// Constraint solver using simple heuristics
pub struct ConstraintSolver {
    constraints: Vec<Constraint>,
}

impl ConstraintSolver {
    /// Create a new constraint solver
    pub fn new() -> Self {
        Self {
            constraints: Vec::new(),
        }
    }

    /// Add a constraint to solve
    pub fn add_constraint(&mut self, constraint: Constraint) {
        self.constraints.push(constraint);
    }

    /// Solve the constraints and find a satisfying solution
    pub fn solve(&self) -> Option<Solution> {
        if self.constraints.is_empty() {
            return Some(Solution::new());
        }

        // Extract all variables
        let variables = self.extract_variables();

        // Try to find a solution using simple heuristics
        let mut solution = Solution::new();

        for variable in &variables {
            // Try to find a value that satisfies all constraints for this variable
            if let Some(value) = self.find_value_for_variable(variable, &solution) {
                solution.assign(variable.clone(), value);
            } else {
                // If we can't find a value, try 0
                solution.assign(variable.clone(), 0.0);
            }
        }

        // Check if the solution satisfies all constraints
        let satisfies = self.constraints.iter().all(|c| c.is_satisfied(&solution));
        solution.satisfies = satisfies;

        if satisfies {
            Some(solution)
        } else {
            // Try backtracking with different values
            self.solve_with_backtracking(&variables)
        }
    }

    fn extract_variables(&self) -> Vec<String> {
        let mut variables = std::collections::HashSet::new();
        for constraint in &self.constraints {
            self.extract_variables_from_constraint(constraint, &mut variables);
        }
        variables.into_iter().collect()
    }

    #[allow(clippy::only_used_in_recursion)]
    fn extract_variables_from_constraint(
        &self,
        constraint: &Constraint,
        variables: &mut std::collections::HashSet<String>,
    ) {
        match constraint {
            Constraint::Equal { variable, .. }
            | Constraint::NotEqual { variable, .. }
            | Constraint::LessThan { variable, .. }
            | Constraint::GreaterThan { variable, .. }
            | Constraint::LessEqual { variable, .. }
            | Constraint::GreaterEqual { variable, .. }
            | Constraint::InRange { variable, .. }
            | Constraint::IsString { variable }
            | Constraint::IsNumber { variable }
            | Constraint::IsBoolean { variable }
            | Constraint::IsNil { variable } => {
                variables.insert(variable.clone());
            }
            Constraint::And(constraints) | Constraint::Or(constraints) => {
                for c in constraints {
                    self.extract_variables_from_constraint(c, variables);
                }
            }
        }
    }

    fn find_value_for_variable(&self, variable: &str, _solution: &Solution) -> Option<f64> {
        // Look for direct constraints on this variable
        for constraint in &self.constraints {
            match constraint {
                Constraint::Equal { variable: v, value } if v == variable => {
                    return Some(*value);
                }
                Constraint::LessThan { variable: v, value } if v == variable => {
                    return Some(value - 1.0);
                }
                Constraint::GreaterThan { variable: v, value } if v == variable => {
                    return Some(value + 1.0);
                }
                Constraint::LessEqual { variable: v, value } if v == variable => {
                    return Some(*value);
                }
                Constraint::GreaterEqual { variable: v, value } if v == variable => {
                    return Some(*value);
                }
                Constraint::InRange {
                    variable: v,
                    min,
                    max,
                } if v == variable => {
                    return Some((min + max) / 2.0);
                }
                _ => {}
            }
        }
        None
    }

    fn solve_with_backtracking(&self, variables: &[String]) -> Option<Solution> {
        // Try a few common values for each variable
        let test_values = [-1000.0, -100.0, -10.0, -1.0, 0.0, 1.0, 10.0, 100.0, 1000.0];

        // Try different combinations (limited search space)
        for &test_value in test_values.iter().take(3) {
            let mut solution = Solution::new();
            for variable in variables {
                solution.assign(variable.clone(), test_value);
            }

            if self.constraints.iter().all(|c| c.is_satisfied(&solution)) {
                solution.satisfies = true;
                return Some(solution);
            }
        }

        None
    }

    /// Clear all constraints
    pub fn clear(&mut self) {
        self.constraints.clear();
    }
}

impl Default for ConstraintSolver {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_solve_simple_equality() {
        let mut solver = ConstraintSolver::new();
        solver.add_constraint(Constraint::Equal {
            variable: "x".to_string(),
            value: 42.0,
        });

        let solution = solver.solve().unwrap();
        assert!(solution.satisfies);
        assert_eq!(solution.values.get("x"), Some(&42.0));
    }

    #[test]
    fn test_solve_inequality() {
        let mut solver = ConstraintSolver::new();
        solver.add_constraint(Constraint::GreaterThan {
            variable: "x".to_string(),
            value: 0.0,
        });

        let solution = solver.solve().unwrap();
        assert!(solution.satisfies);
        assert!(solution.values.get("x").unwrap() > &0.0);
    }

    #[test]
    fn test_solve_range() {
        let mut solver = ConstraintSolver::new();
        solver.add_constraint(Constraint::InRange {
            variable: "x".to_string(),
            min: 10.0,
            max: 20.0,
        });

        let solution = solver.solve().unwrap();
        assert!(solution.satisfies);
        let x = solution.values.get("x").unwrap();
        assert!((&10.0..=&20.0).contains(&x));
    }

    #[test]
    fn test_constraint_negation() {
        let constraint = Constraint::Equal {
            variable: "x".to_string(),
            value: 5.0,
        };
        let negated = constraint.negate();

        assert!(matches!(negated, Constraint::NotEqual { .. }));
    }

    fn x() -> String {
        "x".to_string()
    }

    fn solution_with(value: f64) -> Solution {
        let mut solution = Solution::new();
        solution.assign(x(), value);
        solution
    }

    #[test]
    fn test_is_satisfied_comparisons() {
        let s = solution_with(5.0);
        let cases = [
            (
                Constraint::Equal {
                    variable: x(),
                    value: 5.0,
                },
                true,
            ),
            (
                Constraint::Equal {
                    variable: x(),
                    value: 4.0,
                },
                false,
            ),
            (
                Constraint::NotEqual {
                    variable: x(),
                    value: 4.0,
                },
                true,
            ),
            (
                Constraint::NotEqual {
                    variable: x(),
                    value: 5.0,
                },
                false,
            ),
            (
                Constraint::LessThan {
                    variable: x(),
                    value: 6.0,
                },
                true,
            ),
            (
                Constraint::LessThan {
                    variable: x(),
                    value: 5.0,
                },
                false,
            ),
            (
                Constraint::GreaterThan {
                    variable: x(),
                    value: 4.0,
                },
                true,
            ),
            (
                Constraint::GreaterThan {
                    variable: x(),
                    value: 5.0,
                },
                false,
            ),
            (
                Constraint::LessEqual {
                    variable: x(),
                    value: 5.0,
                },
                true,
            ),
            (
                Constraint::LessEqual {
                    variable: x(),
                    value: 4.0,
                },
                false,
            ),
            (
                Constraint::GreaterEqual {
                    variable: x(),
                    value: 5.0,
                },
                true,
            ),
            (
                Constraint::GreaterEqual {
                    variable: x(),
                    value: 6.0,
                },
                false,
            ),
            (
                Constraint::InRange {
                    variable: x(),
                    min: 5.0,
                    max: 5.0,
                },
                true,
            ),
            (
                Constraint::InRange {
                    variable: x(),
                    min: 6.0,
                    max: 9.0,
                },
                false,
            ),
        ];
        for (constraint, expected) in cases {
            assert_eq!(constraint.is_satisfied(&s), expected, "{:?}", constraint);
        }
    }

    #[test]
    fn test_is_satisfied_unassigned_variable() {
        let s = Solution::new();
        assert!(!Constraint::Equal {
            variable: x(),
            value: 0.0
        }
        .is_satisfied(&s));
        assert!(Constraint::NotEqual {
            variable: x(),
            value: 0.0
        }
        .is_satisfied(&s));
        assert!(!Constraint::LessThan {
            variable: x(),
            value: 0.0
        }
        .is_satisfied(&s));
        assert!(!Constraint::GreaterThan {
            variable: x(),
            value: 0.0
        }
        .is_satisfied(&s));
        assert!(!Constraint::LessEqual {
            variable: x(),
            value: 0.0
        }
        .is_satisfied(&s));
        assert!(!Constraint::GreaterEqual {
            variable: x(),
            value: 0.0
        }
        .is_satisfied(&s));
        assert!(!Constraint::InRange {
            variable: x(),
            min: 0.0,
            max: 1.0
        }
        .is_satisfied(&s));
    }

    #[test]
    fn test_is_satisfied_type_constraints_always_true() {
        let s = Solution::new();
        assert!(Constraint::IsString { variable: x() }.is_satisfied(&s));
        assert!(Constraint::IsNumber { variable: x() }.is_satisfied(&s));
        assert!(Constraint::IsBoolean { variable: x() }.is_satisfied(&s));
        assert!(Constraint::IsNil { variable: x() }.is_satisfied(&s));
    }

    #[test]
    fn test_is_satisfied_and_or() {
        let s = solution_with(5.0);
        let gt = Constraint::GreaterThan {
            variable: x(),
            value: 1.0,
        };
        let lt = Constraint::LessThan {
            variable: x(),
            value: 3.0,
        };
        assert!(!Constraint::And(vec![gt.clone(), lt.clone()]).is_satisfied(&s));
        assert!(Constraint::Or(vec![gt.clone(), lt.clone()]).is_satisfied(&s));
        assert!(Constraint::And(vec![gt.clone()]).is_satisfied(&s));
        assert!(!Constraint::Or(vec![lt]).is_satisfied(&s));
        // Empty conjunction is vacuously true, empty disjunction false
        assert!(Constraint::And(vec![]).is_satisfied(&s));
        assert!(!Constraint::Or(vec![]).is_satisfied(&s));
    }

    #[test]
    fn test_negate_comparisons() {
        let pairs = [
            (
                Constraint::NotEqual {
                    variable: x(),
                    value: 1.0,
                },
                Constraint::Equal {
                    variable: x(),
                    value: 1.0,
                },
            ),
            (
                Constraint::LessThan {
                    variable: x(),
                    value: 1.0,
                },
                Constraint::GreaterEqual {
                    variable: x(),
                    value: 1.0,
                },
            ),
            (
                Constraint::GreaterThan {
                    variable: x(),
                    value: 1.0,
                },
                Constraint::LessEqual {
                    variable: x(),
                    value: 1.0,
                },
            ),
            (
                Constraint::LessEqual {
                    variable: x(),
                    value: 1.0,
                },
                Constraint::GreaterThan {
                    variable: x(),
                    value: 1.0,
                },
            ),
            (
                Constraint::GreaterEqual {
                    variable: x(),
                    value: 1.0,
                },
                Constraint::LessThan {
                    variable: x(),
                    value: 1.0,
                },
            ),
        ];
        for (constraint, expected) in pairs {
            assert_eq!(constraint.negate(), expected);
        }
    }

    #[test]
    fn test_negate_is_complement_for_comparisons() {
        let constraints = [
            Constraint::Equal {
                variable: x(),
                value: 2.0,
            },
            Constraint::NotEqual {
                variable: x(),
                value: 2.0,
            },
            Constraint::LessThan {
                variable: x(),
                value: 2.0,
            },
            Constraint::GreaterThan {
                variable: x(),
                value: 2.0,
            },
            Constraint::LessEqual {
                variable: x(),
                value: 2.0,
            },
            Constraint::GreaterEqual {
                variable: x(),
                value: 2.0,
            },
        ];
        for value in [1.0, 2.0, 3.0] {
            let s = solution_with(value);
            for c in &constraints {
                assert_ne!(
                    c.is_satisfied(&s),
                    c.negate().is_satisfied(&s),
                    "{:?} at {}",
                    c,
                    value
                );
            }
        }
    }

    #[test]
    fn test_negate_and_or_de_morgan() {
        let a = Constraint::Equal {
            variable: x(),
            value: 1.0,
        };
        let b = Constraint::LessThan {
            variable: "y".to_string(),
            value: 0.0,
        };
        assert_eq!(
            Constraint::And(vec![a.clone(), b.clone()]).negate(),
            Constraint::Or(vec![a.negate(), b.negate()])
        );
        assert_eq!(
            Constraint::Or(vec![a.clone(), b.clone()]).negate(),
            Constraint::And(vec![a.negate(), b.negate()])
        );
    }

    #[test]
    fn test_solution_default_and_assign() {
        let mut s = Solution::default();
        assert!(s.satisfies);
        assert!(s.values.is_empty());
        s.assign(x(), 1.0);
        s.assign(x(), 2.0);
        assert_eq!(s.values.get("x"), Some(&2.0));
    }

    #[test]
    fn test_solve_no_constraints() {
        let solver = ConstraintSolver::default();
        let solution = solver.solve().unwrap();
        assert!(solution.satisfies);
        assert!(solution.values.is_empty());
    }

    #[test]
    fn test_solve_each_comparison_heuristic() {
        let constraints = [
            Constraint::LessThan {
                variable: x(),
                value: 3.0,
            },
            Constraint::LessEqual {
                variable: x(),
                value: 3.0,
            },
            Constraint::GreaterEqual {
                variable: x(),
                value: 3.0,
            },
            Constraint::GreaterThan {
                variable: x(),
                value: -3.0,
            },
        ];
        for constraint in constraints {
            let mut solver = ConstraintSolver::new();
            solver.add_constraint(constraint.clone());
            let solution = solver.solve().unwrap();
            assert!(solution.satisfies);
            assert!(constraint.is_satisfied(&solution), "{:?}", constraint);
        }
    }

    #[test]
    fn test_solve_multiple_variables() {
        let mut solver = ConstraintSolver::new();
        solver.add_constraint(Constraint::Equal {
            variable: x(),
            value: 1.0,
        });
        solver.add_constraint(Constraint::GreaterThan {
            variable: "y".to_string(),
            value: 10.0,
        });
        let solution = solver.solve().unwrap();
        assert_eq!(solution.values.get("x"), Some(&1.0));
        assert!(*solution.values.get("y").unwrap() > 10.0);
    }

    #[test]
    fn test_solve_compatible_bounds() {
        let mut solver = ConstraintSolver::new();
        solver.add_constraint(Constraint::GreaterThan {
            variable: x(),
            value: 0.0,
        });
        solver.add_constraint(Constraint::LessThan {
            variable: x(),
            value: 100.0,
        });
        let solution = solver.solve().unwrap();
        let v = *solution.values.get("x").unwrap();
        assert!(v > 0.0 && v < 100.0);
    }

    #[test]
    fn test_solve_contradiction_returns_none() {
        let mut solver = ConstraintSolver::new();
        solver.add_constraint(Constraint::Equal {
            variable: x(),
            value: 0.0,
        });
        solver.add_constraint(Constraint::NotEqual {
            variable: x(),
            value: 0.0,
        });
        assert!(solver.solve().is_none());

        let mut solver = ConstraintSolver::new();
        solver.add_constraint(Constraint::GreaterThan {
            variable: x(),
            value: 0.0,
        });
        solver.add_constraint(Constraint::Equal {
            variable: x(),
            value: 0.0,
        });
        assert!(solver.solve().is_none());
    }

    #[test]
    fn test_solve_falls_back_to_backtracking() {
        // No direct heuristic for NotEqual: the default 0 fails, backtracking succeeds.
        let mut solver = ConstraintSolver::new();
        solver.add_constraint(Constraint::NotEqual {
            variable: x(),
            value: 0.0,
        });
        let solution = solver.solve().unwrap();
        assert!(solution.satisfies);
        assert_ne!(*solution.values.get("x").unwrap(), 0.0);
    }

    #[test]
    fn test_solve_disjunction() {
        let mut solver = ConstraintSolver::new();
        solver.add_constraint(Constraint::Or(vec![
            Constraint::LessThan {
                variable: x(),
                value: -5.0,
            },
            Constraint::GreaterThan {
                variable: x(),
                value: 5.0,
            },
        ]));
        let solution = solver.solve().unwrap();
        let v = *solution.values.get("x").unwrap();
        assert!(!(-5.0..=5.0).contains(&v));
    }

    #[test]
    fn test_solve_type_constraint_assigns_variable() {
        let mut solver = ConstraintSolver::new();
        solver.add_constraint(Constraint::IsNumber { variable: x() });
        let solution = solver.solve().unwrap();
        assert!(solution.satisfies);
        assert!(solution.values.contains_key("x"));
    }

    #[test]
    fn test_extract_variables_from_nested_constraints() {
        let mut solver = ConstraintSolver::new();
        solver.add_constraint(Constraint::And(vec![
            Constraint::IsString {
                variable: "a".to_string(),
            },
            Constraint::Or(vec![
                Constraint::IsBoolean {
                    variable: "b".to_string(),
                },
                Constraint::IsNil {
                    variable: "c".to_string(),
                },
            ]),
        ]));
        solver.add_constraint(Constraint::InRange {
            variable: "a".to_string(),
            min: 0.0,
            max: 1.0,
        });
        let mut variables = solver.extract_variables();
        variables.sort();
        assert_eq!(variables, vec!["a", "b", "c"]);
    }

    #[test]
    fn test_clear() {
        let mut solver = ConstraintSolver::new();
        solver.add_constraint(Constraint::Equal {
            variable: x(),
            value: 0.0,
        });
        solver.add_constraint(Constraint::NotEqual {
            variable: x(),
            value: 0.0,
        });
        assert!(solver.solve().is_none());
        solver.clear();
        let solution = solver.solve().unwrap();
        assert!(solution.values.is_empty());
    }
}
