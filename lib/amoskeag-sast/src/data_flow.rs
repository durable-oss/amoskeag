//! Data flow analysis module
//!
//! Analyzes how data flows through an expression.

use amoskeag_parser::Expr;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// A node in the data flow graph
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataFlowNode {
    /// Node identifier
    pub id: usize,
    /// Type of node
    pub node_type: DataFlowNodeType,
    /// Variables defined at this node
    pub defines: HashSet<String>,
    /// Variables used at this node
    pub uses: HashSet<String>,
    /// Variables that are live after this node
    pub live_out: HashSet<String>,
}

/// Type of data flow node
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DataFlowNodeType {
    /// Entry point
    Entry,
    /// Exit point
    Exit,
    /// Assignment/definition
    Definition,
    /// Use of a variable
    Use,
    /// Conditional branch
    Branch,
    /// Function call
    FunctionCall,
    /// Expression evaluation
    Expression,
}

/// Data flow graph
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataFlowGraph {
    /// All nodes in the graph
    pub nodes: Vec<DataFlowNode>,
    /// Edges between nodes (from -> to)
    pub edges: Vec<(usize, usize)>,
    /// Variable definitions (variable name -> defining nodes)
    pub definitions: HashMap<String, Vec<usize>>,
    /// Variable uses (variable name -> using nodes)
    pub uses: HashMap<String, Vec<usize>>,
}

impl DataFlowGraph {
    /// Create a new empty data flow graph
    pub fn new() -> Self {
        Self {
            nodes: Vec::new(),
            edges: Vec::new(),
            definitions: HashMap::new(),
            uses: HashMap::new(),
        }
    }

    /// Add a node to the graph
    pub fn add_node(&mut self, node_type: DataFlowNodeType) -> usize {
        let id = self.nodes.len();
        self.nodes.push(DataFlowNode {
            id,
            node_type,
            defines: HashSet::new(),
            uses: HashSet::new(),
            live_out: HashSet::new(),
        });
        id
    }

    /// Add an edge to the graph
    pub fn add_edge(&mut self, from: usize, to: usize) {
        self.edges.push((from, to));
    }

    /// Record a variable definition at a node
    pub fn add_definition(&mut self, node_id: usize, variable: String) {
        if let Some(node) = self.nodes.get_mut(node_id) {
            node.defines.insert(variable.clone());
        }
        self.definitions.entry(variable).or_default().push(node_id);
    }

    /// Record a variable use at a node
    pub fn add_use(&mut self, node_id: usize, variable: String) {
        if let Some(node) = self.nodes.get_mut(node_id) {
            node.uses.insert(variable.clone());
        }
        self.uses.entry(variable).or_default().push(node_id);
    }

    /// Compute liveness analysis
    pub fn compute_liveness(&mut self) {
        // Backward dataflow analysis
        let mut changed = true;
        while changed {
            changed = false;

            for i in (0..self.nodes.len()).rev() {
                let mut new_live_out = HashSet::new();

                // live_out[n] = union of live_in[s] for all successors s
                for &(from, to) in &self.edges {
                    if from == i {
                        // live_in[s] = use[s] union (live_out[s] - def[s])
                        let successor = &self.nodes[to];
                        let mut live_in = successor.uses.clone();
                        for var in &successor.live_out {
                            if !successor.defines.contains(var) {
                                live_in.insert(var.clone());
                            }
                        }
                        new_live_out.extend(live_in);
                    }
                }

                if new_live_out != self.nodes[i].live_out {
                    self.nodes[i].live_out = new_live_out;
                    changed = true;
                }
            }
        }
    }

    /// Find reaching definitions for a variable at a node
    pub fn reaching_definitions(&self, node_id: usize, variable: &str) -> Vec<usize> {
        // Simple forward analysis to find definitions that reach this node
        let mut reaching = Vec::new();

        if let Some(def_nodes) = self.definitions.get(variable) {
            for &def_node in def_nodes {
                if self.can_reach(def_node, node_id) {
                    reaching.push(def_node);
                }
            }
        }

        reaching
    }

    /// Check if there's a path from one node to another
    pub fn can_reach(&self, from: usize, to: usize) -> bool {
        if from == to {
            return true;
        }

        let mut visited = HashSet::new();
        let mut stack = vec![from];

        while let Some(current) = stack.pop() {
            if current == to {
                return true;
            }

            if visited.contains(&current) {
                continue;
            }
            visited.insert(current);

            for &(edge_from, edge_to) in &self.edges {
                if edge_from == current {
                    stack.push(edge_to);
                }
            }
        }

        false
    }
}

impl Default for DataFlowGraph {
    fn default() -> Self {
        Self::new()
    }
}

/// Data flow analyzer
pub struct DataFlowAnalyzer {
    graph: DataFlowGraph,
    node_counter: usize,
}

impl DataFlowAnalyzer {
    /// Create a new data flow analyzer
    pub fn new() -> Self {
        Self {
            graph: DataFlowGraph::new(),
            node_counter: 0,
        }
    }

    /// Analyze an expression and build a data flow graph
    pub fn analyze(&mut self, expr: &Expr) -> DataFlowGraph {
        self.graph = DataFlowGraph::new();
        self.node_counter = 0;

        let entry = self.graph.add_node(DataFlowNodeType::Entry);
        let exit = self.graph.add_node(DataFlowNodeType::Exit);

        let expr_nodes = self.analyze_expr(expr);

        // Connect entry to expression
        if let Some(&first) = expr_nodes.first() {
            self.graph.add_edge(entry, first);
        }

        // Connect expression to exit
        if let Some(&last) = expr_nodes.last() {
            self.graph.add_edge(last, exit);
        }

        // Compute liveness
        self.graph.compute_liveness();

        self.graph.clone()
    }

    fn analyze_expr(&mut self, expr: &Expr) -> Vec<usize> {
        match expr {
            Expr::Number(_)
            | Expr::Decimal(_)
            | Expr::Integer(_)
            | Expr::String(_)
            | Expr::Boolean(_)
            | Expr::Nil
            | Expr::Symbol(_) => {
                // Literals create no data flow
                vec![]
            }

            Expr::Variable(parts) => {
                let node_id = self.graph.add_node(DataFlowNodeType::Use);
                let var_name = parts.join(".");
                self.graph.add_use(node_id, var_name);
                vec![node_id]
            }

            Expr::Let { name, value, body } => {
                let value_nodes = self.analyze_expr(value);
                let def_node = self.graph.add_node(DataFlowNodeType::Definition);
                self.graph.add_definition(def_node, name.clone());

                // Connect value to definition
                if let Some(&last_value) = value_nodes.last() {
                    self.graph.add_edge(last_value, def_node);
                }

                let body_nodes = self.analyze_expr(body);

                // Connect definition to body
                if let Some(&first_body) = body_nodes.first() {
                    self.graph.add_edge(def_node, first_body);
                }

                // Return nodes from value to end of body
                let mut all_nodes = value_nodes;
                all_nodes.push(def_node);
                all_nodes.extend(body_nodes);
                all_nodes
            }

            Expr::If {
                condition,
                then_branch,
                else_branch,
            } => {
                let cond_nodes = self.analyze_expr(condition);
                let branch_node = self.graph.add_node(DataFlowNodeType::Branch);

                // Connect condition to branch
                if let Some(&last_cond) = cond_nodes.last() {
                    self.graph.add_edge(last_cond, branch_node);
                }

                let then_nodes = self.analyze_expr(then_branch);
                let else_nodes = self.analyze_expr(else_branch);

                // Connect branch to both branches
                if let Some(&first_then) = then_nodes.first() {
                    self.graph.add_edge(branch_node, first_then);
                }
                if let Some(&first_else) = else_nodes.first() {
                    self.graph.add_edge(branch_node, first_else);
                }

                // Create a join node
                let join_node = self.graph.add_node(DataFlowNodeType::Expression);

                // Connect both branches to join
                if let Some(&last_then) = then_nodes.last() {
                    self.graph.add_edge(last_then, join_node);
                }
                if let Some(&last_else) = else_nodes.last() {
                    self.graph.add_edge(last_else, join_node);
                }

                vec![branch_node, join_node]
            }

            Expr::Binary { left, right, .. } => {
                let left_nodes = self.analyze_expr(left);
                let right_nodes = self.analyze_expr(right);
                let expr_node = self.graph.add_node(DataFlowNodeType::Expression);

                // Connect left to right
                if let (Some(&last_left), Some(&first_right)) =
                    (left_nodes.last(), right_nodes.first())
                {
                    self.graph.add_edge(last_left, first_right);
                }

                // Connect right to expression
                if let Some(&last_right) = right_nodes.last() {
                    self.graph.add_edge(last_right, expr_node);
                }

                vec![expr_node]
            }

            Expr::Unary { operand, .. } => {
                let operand_nodes = self.analyze_expr(operand);
                let expr_node = self.graph.add_node(DataFlowNodeType::Expression);

                // Connect operand to expression
                if let Some(&last_operand) = operand_nodes.last() {
                    self.graph.add_edge(last_operand, expr_node);
                }

                vec![expr_node]
            }

            Expr::FunctionCall { name: _, args } => {
                let call_node = self.graph.add_node(DataFlowNodeType::FunctionCall);

                // Analyze all arguments
                for arg in args {
                    let arg_nodes = self.analyze_expr(arg);
                    if let Some(&last_arg) = arg_nodes.last() {
                        self.graph.add_edge(last_arg, call_node);
                    }
                }

                vec![call_node]
            }

            Expr::Array(elements) => {
                let expr_node = self.graph.add_node(DataFlowNodeType::Expression);

                for elem in elements {
                    let elem_nodes = self.analyze_expr(elem);
                    if let Some(&last_elem) = elem_nodes.last() {
                        self.graph.add_edge(last_elem, expr_node);
                    }
                }

                vec![expr_node]
            }

            Expr::Dictionary(pairs) => {
                let expr_node = self.graph.add_node(DataFlowNodeType::Expression);

                for (_, value) in pairs {
                    let value_nodes = self.analyze_expr(value);
                    if let Some(&last_value) = value_nodes.last() {
                        self.graph.add_edge(last_value, expr_node);
                    }
                }

                vec![expr_node]
            }

            Expr::Pipe { left, right } => {
                let left_nodes = self.analyze_expr(left);
                let right_nodes = self.analyze_expr(right);

                // Connect left to right
                if let (Some(&last_left), Some(&first_right)) =
                    (left_nodes.last(), right_nodes.first())
                {
                    self.graph.add_edge(last_left, first_right);
                }

                right_nodes
            }
        }
    }
}

impl Default for DataFlowAnalyzer {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use amoskeag_parser::parse;

    #[test]
    fn test_simple_data_flow() {
        let mut analyzer = DataFlowAnalyzer::new();
        let expr = parse("x + 1").unwrap();
        let graph = analyzer.analyze(&expr);

        assert!(!graph.nodes.is_empty());
    }

    #[test]
    fn test_let_binding_flow() {
        let mut analyzer = DataFlowAnalyzer::new();
        let expr = parse("let x = 5 in x + 1").unwrap();
        let graph = analyzer.analyze(&expr);

        // Should have definition and use nodes
        assert!(graph.definitions.contains_key("x"));
        assert!(graph.uses.contains_key("x"));
    }

    #[test]
    fn test_if_expression_flow() {
        let mut analyzer = DataFlowAnalyzer::new();
        let expr = parse("if x > 0 10 else 20 end").unwrap();
        let graph = analyzer.analyze(&expr);

        // Should have a branch node
        assert!(graph
            .nodes
            .iter()
            .any(|n| matches!(n.node_type, DataFlowNodeType::Branch)));
    }

    fn analyze_source(source: &str) -> DataFlowGraph {
        let mut analyzer = DataFlowAnalyzer::new();
        analyzer.analyze(&parse(source).unwrap())
    }

    fn count_type(graph: &DataFlowGraph, node_type: DataFlowNodeType) -> usize {
        graph
            .nodes
            .iter()
            .filter(|n| n.node_type == node_type)
            .count()
    }

    fn set(vars: &[&str]) -> HashSet<String> {
        vars.iter().map(|v| v.to_string()).collect()
    }

    #[test]
    fn test_graph_add_nodes_and_edges() {
        let mut graph = DataFlowGraph::default();
        let a = graph.add_node(DataFlowNodeType::Entry);
        let b = graph.add_node(DataFlowNodeType::Exit);
        assert_eq!((a, b), (0, 1));
        assert_eq!(graph.nodes[b].id, 1);
        graph.add_edge(a, b);
        assert_eq!(graph.edges, vec![(0, 1)]);
    }

    #[test]
    fn test_graph_definitions_and_uses() {
        let mut graph = DataFlowGraph::new();
        let n = graph.add_node(DataFlowNodeType::Definition);
        graph.add_definition(n, "x".to_string());
        graph.add_use(n, "y".to_string());
        assert_eq!(graph.nodes[n].defines, set(&["x"]));
        assert_eq!(graph.nodes[n].uses, set(&["y"]));
        assert_eq!(graph.definitions.get("x"), Some(&vec![n]));
        assert_eq!(graph.uses.get("y"), Some(&vec![n]));
    }

    #[test]
    fn test_graph_records_for_missing_node() {
        let mut graph = DataFlowGraph::new();
        graph.add_definition(42, "x".to_string());
        graph.add_use(43, "y".to_string());
        assert!(graph.nodes.is_empty());
        assert_eq!(graph.definitions.get("x"), Some(&vec![42]));
        assert_eq!(graph.uses.get("y"), Some(&vec![43]));
    }

    #[test]
    fn test_can_reach() {
        let mut graph = DataFlowGraph::new();
        for _ in 0..4 {
            graph.add_node(DataFlowNodeType::Expression);
        }
        graph.add_edge(0, 1);
        graph.add_edge(1, 2);
        assert!(graph.can_reach(0, 0));
        assert!(graph.can_reach(0, 2));
        assert!(!graph.can_reach(2, 0));
        assert!(!graph.can_reach(0, 3));
    }

    #[test]
    fn test_can_reach_with_cycle_terminates() {
        let mut graph = DataFlowGraph::new();
        for _ in 0..3 {
            graph.add_node(DataFlowNodeType::Expression);
        }
        graph.add_edge(0, 1);
        graph.add_edge(1, 0);
        assert!(graph.can_reach(1, 0));
        assert!(!graph.can_reach(0, 2));
    }

    #[test]
    fn test_reaching_definitions() {
        let mut graph = DataFlowGraph::new();
        let d1 = graph.add_node(DataFlowNodeType::Definition);
        let d2 = graph.add_node(DataFlowNodeType::Definition);
        let u = graph.add_node(DataFlowNodeType::Use);
        graph.add_definition(d1, "x".to_string());
        graph.add_definition(d2, "x".to_string());
        graph.add_use(u, "x".to_string());
        graph.add_edge(d1, u);
        assert_eq!(graph.reaching_definitions(u, "x"), vec![d1]);
        assert!(graph.reaching_definitions(u, "y").is_empty());
    }

    #[test]
    fn test_compute_liveness_hand_built() {
        // 0: def x -> 1: use x, def y -> 2: use y
        let mut graph = DataFlowGraph::new();
        let n0 = graph.add_node(DataFlowNodeType::Definition);
        let n1 = graph.add_node(DataFlowNodeType::Use);
        let n2 = graph.add_node(DataFlowNodeType::Use);
        graph.add_definition(n0, "x".to_string());
        graph.add_use(n1, "x".to_string());
        graph.add_definition(n1, "y".to_string());
        graph.add_use(n2, "y".to_string());
        graph.add_edge(n0, n1);
        graph.add_edge(n1, n2);
        graph.compute_liveness();
        assert_eq!(graph.nodes[n0].live_out, set(&["x"]));
        assert_eq!(graph.nodes[n1].live_out, set(&["y"]));
        assert!(graph.nodes[n2].live_out.is_empty());
    }

    #[test]
    fn test_compute_liveness_propagates_through_passthrough() {
        // 0 -> 1 -> 2(use z): z is live after both 0 and 1
        let mut graph = DataFlowGraph::new();
        for _ in 0..3 {
            graph.add_node(DataFlowNodeType::Expression);
        }
        graph.add_use(2, "z".to_string());
        graph.add_edge(0, 1);
        graph.add_edge(1, 2);
        graph.compute_liveness();
        assert_eq!(graph.nodes[0].live_out, set(&["z"]));
        assert_eq!(graph.nodes[1].live_out, set(&["z"]));
    }

    #[test]
    fn test_compute_liveness_killed_by_redefinition() {
        // 0 -> 1(def z) -> 2(use z): z is not live after 0
        let mut graph = DataFlowGraph::new();
        for _ in 0..3 {
            graph.add_node(DataFlowNodeType::Expression);
        }
        graph.add_definition(1, "z".to_string());
        graph.add_use(2, "z".to_string());
        graph.add_edge(0, 1);
        graph.add_edge(1, 2);
        graph.compute_liveness();
        assert!(graph.nodes[0].live_out.is_empty());
        assert_eq!(graph.nodes[1].live_out, set(&["z"]));
    }

    #[test]
    fn test_literal_has_only_entry_and_exit() {
        for source in ["1", "1.5", "1.5d", "\"s\"", "true", "nil", ":sym"] {
            let graph = analyze_source(source);
            assert_eq!(graph.nodes.len(), 2, "{}", source);
            assert!(graph.edges.is_empty(), "{}", source);
            assert_eq!(graph.nodes[0].node_type, DataFlowNodeType::Entry);
            assert_eq!(graph.nodes[1].node_type, DataFlowNodeType::Exit);
        }
    }

    #[test]
    fn test_variable_use_connects_entry_and_exit() {
        let graph = analyze_source("driver.age");
        assert_eq!(count_type(&graph, DataFlowNodeType::Use), 1);
        assert!(graph.uses.contains_key("driver.age"));
        assert!(graph.can_reach(0, 1));
    }

    #[test]
    fn test_let_definition_reaches_direct_use() {
        let graph = analyze_source("let x = 5 in x");
        let def = graph.definitions["x"][0];
        let use_node = graph.uses["x"][0];
        assert_eq!(graph.reaching_definitions(use_node, "x"), vec![def]);
        assert_eq!(graph.nodes[def].live_out, set(&["x"]));
    }

    #[test]
    fn test_let_value_flows_into_definition() {
        let graph = analyze_source("let x = y in x");
        let y_use = graph.uses["y"][0];
        let def = graph.definitions["x"][0];
        assert!(graph.edges.contains(&(y_use, def)));
        assert!(graph.can_reach(0, 1));
    }

    #[test]
    fn test_unused_let_definition_is_not_live() {
        let graph = analyze_source("let x = 5 in 10");
        let def = graph.definitions["x"][0];
        assert!(!graph.uses.contains_key("x"));
        assert!(graph.nodes[def].live_out.is_empty());
    }

    #[test]
    fn test_nested_let_definitions() {
        let graph = analyze_source("let a = 1 in let b = a in b");
        assert_eq!(count_type(&graph, DataFlowNodeType::Definition), 2);
        let def_a = graph.definitions["a"][0];
        let use_a = graph.uses["a"][0];
        let def_b = graph.definitions["b"][0];
        let use_b = graph.uses["b"][0];
        assert_eq!(graph.reaching_definitions(use_a, "a"), vec![def_a]);
        assert_eq!(graph.reaching_definitions(use_b, "b"), vec![def_b]);
    }

    #[test]
    fn test_shadowed_let_has_two_definitions() {
        let graph = analyze_source("let x = 1 in let x = 2 in x");
        assert_eq!(graph.definitions["x"].len(), 2);
    }

    #[test]
    fn test_if_branches_and_join() {
        let graph = analyze_source("if c then_val else else_val end");
        let branch = graph
            .nodes
            .iter()
            .find(|n| n.node_type == DataFlowNodeType::Branch)
            .unwrap()
            .id;
        let cond = graph.uses["c"][0];
        let then_use = graph.uses["then_val"][0];
        let else_use = graph.uses["else_val"][0];
        assert!(graph.edges.contains(&(cond, branch)));
        assert!(graph.edges.contains(&(branch, then_use)));
        assert!(graph.edges.contains(&(branch, else_use)));
        // Both branches flow to the exit through the join node
        assert!(graph.can_reach(then_use, 1));
        assert!(graph.can_reach(else_use, 1));
        assert!(!graph.can_reach(then_use, else_use));
    }

    #[test]
    fn test_if_with_literal_branches() {
        let graph = analyze_source("if c 1 else 2 end");
        assert_eq!(count_type(&graph, DataFlowNodeType::Branch), 1);
        let branch = graph
            .nodes
            .iter()
            .find(|n| n.node_type == DataFlowNodeType::Branch)
            .unwrap()
            .id;
        assert!(graph.edges.contains(&(graph.uses["c"][0], branch)));
    }

    #[test]
    fn test_binary_connects_operands_in_order() {
        let graph = analyze_source("a + b");
        let a = graph.uses["a"][0];
        let b = graph.uses["b"][0];
        assert!(graph.edges.contains(&(a, b)));
        assert!(graph.can_reach(b, 1));
        assert_eq!(count_type(&graph, DataFlowNodeType::Expression), 1);
    }

    #[test]
    fn test_unary_wraps_operand() {
        let graph = analyze_source("-x");
        let x = graph.uses["x"][0];
        assert!(graph.can_reach(x, 1));
        assert_eq!(count_type(&graph, DataFlowNodeType::Expression), 1);

        let graph = analyze_source("-5");
        assert_eq!(count_type(&graph, DataFlowNodeType::Expression), 1);
    }

    #[test]
    fn test_function_call_arguments_flow_to_call() {
        let graph = analyze_source("max(a, 1, b)");
        assert_eq!(count_type(&graph, DataFlowNodeType::FunctionCall), 1);
        let call = graph
            .nodes
            .iter()
            .find(|n| n.node_type == DataFlowNodeType::FunctionCall)
            .unwrap()
            .id;
        assert!(graph.edges.contains(&(graph.uses["a"][0], call)));
        assert!(graph.edges.contains(&(graph.uses["b"][0], call)));
        assert!(graph.edges.contains(&(call, 1)));
    }

    #[test]
    fn test_pipe_lowered_to_function_call() {
        let graph = analyze_source("name | upcase");
        assert_eq!(count_type(&graph, DataFlowNodeType::FunctionCall), 1);
        assert!(graph.uses.contains_key("name"));
    }

    #[test]
    fn test_array_and_dictionary_elements_flow_to_collection() {
        for source in ["[a, 1, b]", "{k: a, j: 1, l: b}"] {
            let graph = analyze_source(source);
            assert_eq!(
                count_type(&graph, DataFlowNodeType::Expression),
                1,
                "{}",
                source
            );
            let collection = graph
                .nodes
                .iter()
                .find(|n| n.node_type == DataFlowNodeType::Expression)
                .unwrap()
                .id;
            assert!(graph.edges.contains(&(graph.uses["a"][0], collection)));
            assert!(graph.edges.contains(&(graph.uses["b"][0], collection)));
        }
    }

    #[test]
    fn test_empty_collections() {
        for source in ["[]", "{}"] {
            let graph = analyze_source(source);
            assert_eq!(graph.nodes.len(), 3, "{}", source);
            assert!(graph.can_reach(0, 1), "{}", source);
        }
    }

    #[test]
    fn test_pipe_node_connects_left_to_right() {
        // The parser lowers `|` into function calls, so build a Pipe node directly.
        let expr = Expr::Pipe {
            left: Box::new(Expr::Variable(vec!["a".to_string()])),
            right: Box::new(Expr::Variable(vec!["b".to_string()])),
        };
        let mut analyzer = DataFlowAnalyzer::default();
        let graph = analyzer.analyze(&expr);
        let a = graph.uses["a"][0];
        let b = graph.uses["b"][0];
        assert!(graph.edges.contains(&(a, b)));
        assert!(graph.edges.contains(&(b, 1)));
    }

    #[test]
    fn test_pipe_node_with_literal_left() {
        let expr = Expr::Pipe {
            left: Box::new(Expr::Integer(1)),
            right: Box::new(Expr::Variable(vec!["b".to_string()])),
        };
        let graph = DataFlowAnalyzer::new().analyze(&expr);
        assert!(graph.edges.contains(&(0, graph.uses["b"][0])));
    }

    #[test]
    fn test_analyzer_resets_between_runs() {
        let mut analyzer = DataFlowAnalyzer::new();
        let first = analyzer.analyze(&parse("let x = a in x").unwrap());
        assert!(first.nodes.len() > 2);
        let second = analyzer.analyze(&parse("1").unwrap());
        assert_eq!(second.nodes.len(), 2);
        assert!(second.definitions.is_empty());
        assert!(second.uses.is_empty());
    }
}
