//! # RouterLang
//!
//! A human-friendly configuration language for router and firewall systems, inspired by JunOS.
//!
//! RouterLang provides a hierarchical, block-based syntax with native support for network-specific
//! data types like IP addresses and CIDR notation.
//!
//! ## Example
//!
//! ```
//! use routerlang::parse;
//!
//! let config = r#"
//!     interfaces {
//!         eth0 {
//!             address 192.168.1.1/24;
//!             mtu 9000;
//!         }
//!     }
//! "#;
//!
//! let ast = parse(config).unwrap();
//! println!("Parsed {} top-level statements", ast.statements.len());
//! ```
//!
//! ## Features
//!
//! - **Hierarchical blocks**: JunOS-style nested configuration blocks
//! - **Network types**: Native IPv4/IPv6 addresses and CIDR notation with validation
//! - **Multiple value types**: Strings, integers, floats, booleans, arrays
//! - **Comments**: Single-line `#` and multi-line `/* */` comments
//! - **Flexible identifiers**: Support for interface names like `ge-0/0/0`

pub mod parser;
pub mod ast;
pub mod validator;

pub use parser::ConfigParser;
pub use ast::{Config, Statement, Block, Leaf, Value};

use pest::Parser;
use thiserror::Error;

/// Errors that can occur during parsing or validation of RouterLang configurations.
#[derive(Error, Debug)]
pub enum RouterLangError {
    /// An error occurred while parsing the configuration syntax.
    ///
    /// This includes syntax errors, invalid IP addresses, integer overflows, etc.
    #[error("Parse error: {0}")]
    ParseError(String),

    /// An error occurred while validating the configuration semantics.
    ///
    /// This includes semantic errors like invalid port ranges, conflicting routes, etc.
    #[error("Validation error: {0}")]
    ValidationError(String),
}

/// A specialized `Result` type for RouterLang operations.
///
/// This type is used throughout the library as a shorthand for `std::result::Result<T, RouterLangError>`.
pub type Result<T> = std::result::Result<T, RouterLangError>;

/// Parse a RouterLang configuration string into an abstract syntax tree (AST).
///
/// This is the main entry point for parsing RouterLang configurations. It takes a string
/// containing RouterLang syntax and returns a [`Config`] struct representing the parsed
/// configuration tree.
///
/// # Errors
///
/// Returns [`RouterLangError::ParseError`] if:
/// - The input contains syntax errors
/// - IP addresses are malformed (e.g., `999.999.999.999`)
/// - CIDR prefixes are out of range (e.g., `/33` for IPv4)
/// - Integer or float values overflow their types
/// - Quoted strings are malformed
///
/// # Examples
///
/// Basic usage:
/// ```
/// use routerlang::parse;
///
/// let config = parse("interfaces { eth0 { mtu 9000; } }").unwrap();
/// assert_eq!(config.statements.len(), 1);
/// ```
///
/// Handling errors:
/// ```
/// use routerlang::parse;
///
/// let result = parse("invalid { address 999.999.999.999; }");
/// assert!(result.is_err());
/// ```
///
/// Parsing network configurations:
/// ```
/// use routerlang::{parse, Statement, Block};
///
/// let config = parse(r#"
///     routing {
///         static {
///             route 0.0.0.0/0 {
///                 next-hop 192.168.1.1;
///             }
///         }
///     }
/// "#).unwrap();
///
/// if let Statement::Block(block) = &config.statements[0] {
///     assert_eq!(block.path, vec!["routing"]);
/// }
/// ```
pub fn parse(input: &str) -> Result<Config> {
    let pairs = ConfigParser::parse(parser::Rule::config, input)
        .map_err(|e| RouterLangError::ParseError(e.to_string()))?;

    let mut config = Config::new();

    for pair in pairs {
        if pair.as_rule() == parser::Rule::config {
            for inner in pair.into_inner() {
                if inner.as_rule() == parser::Rule::statement {
                    if let Some(stmt) = parse_statement(inner)? {
                        config.statements.push(stmt);
                    }
                }
            }
        }
    }

    Ok(config)
}

fn parse_statement(pair: pest::iterators::Pair<parser::Rule>) -> Result<Option<Statement>> {
    let inner = pair.into_inner().next()
        .ok_or_else(|| RouterLangError::ParseError("Expected statement content".to_string()))?;

    match inner.as_rule() {
        parser::Rule::block => {
            let mut inner_pairs = inner.into_inner();
            let path_pair = inner_pairs.next()
                .ok_or_else(|| RouterLangError::ParseError("Expected block path".to_string()))?;
            let path = parse_path(path_pair);

            let mut statements = Vec::new();
            for stmt_pair in inner_pairs {
                if stmt_pair.as_rule() == parser::Rule::statement {
                    if let Some(stmt) = parse_statement(stmt_pair)? {
                        statements.push(stmt);
                    }
                }
            }

            Ok(Some(Statement::Block(Block { path, statements })))
        }
        parser::Rule::leaf => {
            let mut inner_pairs = inner.into_inner();
            let path_pair = inner_pairs.next()
                .ok_or_else(|| RouterLangError::ParseError("Expected leaf path".to_string()))?;
            let path = parse_path(path_pair);

            // Leaf paths must have exactly one identifier (enforced by grammar)
            let key = match path.as_slice() {
                [single] => single.clone(),
                [] => return Err(RouterLangError::ParseError("Leaf path cannot be empty".to_string())),
                _ => return Err(RouterLangError::ParseError(
                    format!("Leaf path must be a single identifier, got: {:?}", path)
                )),
            };

            let value = match inner_pairs.next() {
                Some(v) => Some(parse_value(v)?),
                None => None,
            };

            Ok(Some(Statement::Leaf(Leaf { key, value })))
        }
        _ => Ok(None),
    }
}

fn parse_path(pair: pest::iterators::Pair<parser::Rule>) -> Vec<String> {
    match pair.as_rule() {
        parser::Rule::block_path | parser::Rule::leaf_path => {
            pair.into_inner()
                .map(|p| p.as_str().to_string())
                .collect()
        }
        _ => vec![],
    }
}

fn parse_value(pair: pest::iterators::Pair<parser::Rule>) -> Result<Value> {
    let inner = pair.into_inner().next()
        .ok_or_else(|| RouterLangError::ParseError("Expected value".to_string()))?;

    match inner.as_rule() {
        parser::Rule::integer => {
            inner.as_str().parse::<i64>()
                .map(Value::Integer)
                .map_err(|e| RouterLangError::ParseError(format!("Invalid integer '{}': {}", inner.as_str(), e)))
        }
        parser::Rule::float => {
            inner.as_str().parse::<f64>()
                .map(Value::Float)
                .map_err(|e| RouterLangError::ParseError(format!("Invalid float '{}': {}", inner.as_str(), e)))
        }
        parser::Rule::boolean => Ok(Value::Boolean(inner.as_str() == "true")),
        parser::Rule::ipv4_addr => {
            inner.as_str().parse()
                .map(Value::Ipv4Addr)
                .map_err(|e| RouterLangError::ParseError(
                    format!("Invalid IPv4 address '{}': {}", inner.as_str(), e)
                ))
        }
        parser::Rule::ipv4_cidr => {
            inner.as_str().parse()
                .map(Value::Ipv4Cidr)
                .map_err(|e| RouterLangError::ParseError(
                    format!("Invalid IPv4 CIDR '{}': {}", inner.as_str(), e)
                ))
        }
        parser::Rule::ipv6_addr => {
            inner.as_str().parse()
                .map(Value::Ipv6Addr)
                .map_err(|e| RouterLangError::ParseError(
                    format!("Invalid IPv6 address '{}': {}", inner.as_str(), e)
                ))
        }
        parser::Rule::ipv6_cidr => {
            inner.as_str().parse()
                .map(Value::Ipv6Cidr)
                .map_err(|e| RouterLangError::ParseError(
                    format!("Invalid IPv6 CIDR '{}': {}", inner.as_str(), e)
                ))
        }
        parser::Rule::quoted_string => {
            let s = inner.as_str();
            if s.len() < 2 {
                return Err(RouterLangError::ParseError(
                    format!("Invalid quoted string: '{}'", s)
                ));
            }
            Ok(Value::String(s[1..s.len()-1].to_string()))
        }
        parser::Rule::unquoted_string => Ok(Value::String(inner.as_str().to_string())),
        parser::Rule::array => {
            let values: Result<Vec<Value>> = inner.into_inner()
                .map(parse_value)
                .collect();
            values.map(Value::Array)
        }
        _ => Err(RouterLangError::ParseError(
            format!("Unexpected value type: {:?}", inner.as_rule())
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_simple_config() {
        let input = r#"
            interfaces {
                eth0 {
                    address 10.0.0.1/24;
                    mtu 9000;
                }
            }
        "#;

        let config = parse(input).unwrap();
        assert_eq!(config.statements.len(), 1);
    }

    #[test]
    fn test_integer_overflow() {
        // Test a number that's too large for i64
        let input = "mtu 99999999999999999999999999999;";
        let result = parse(input);
        assert!(result.is_err());
        if let Err(RouterLangError::ParseError(msg)) = result {
            assert!(msg.contains("Invalid integer"));
        }
    }

    #[test]
    fn test_float_parse_error() {
        // Test a number with too many digits for f64 to parse accurately
        // Note: The grammar doesn't support scientific notation, so 1e999 would
        // be a pest parse error, not a float overflow error. Instead we test
        // a float that's syntactically valid but can't be parsed.
        let input = "weight 1.7976931348623157e308999999999999;";
        let result = parse(input);
        // This will fail at pest level due to 'e' not being in grammar
        assert!(result.is_err());
    }

    #[test]
    fn test_all_value_types() {
        let input = r#"
            test {
                int_val 42;
                negative_int -100;
                float_val 3.14;
                negative_float -1.5;
                bool_true true;
                bool_false false;
                ipv4 192.168.1.1;
                ipv4_cidr 10.0.0.0/24;
                ipv6 ::1;
                ipv6_cidr 2001:db8::/32;
                quoted "hello world";
                unquoted hello-world;
                arr [ 1, 2, 3 ];
            }
        "#;

        let config = parse(input).unwrap();
        assert_eq!(config.statements.len(), 1);

        if let Statement::Block(block) = &config.statements[0] {
            assert_eq!(block.statements.len(), 13);
        } else {
            panic!("Expected block statement");
        }
    }

    #[test]
    fn test_nested_arrays() {
        let input = r#"
            test {
                nested [ [ 1, 2 ], [ 3, 4 ] ];
            }
        "#;

        let config = parse(input).unwrap();
        assert_eq!(config.statements.len(), 1);
    }

    #[test]
    fn test_boolean_flag() {
        let input = "enabled;";
        let config = parse(input).unwrap();
        assert_eq!(config.statements.len(), 1);

        if let Statement::Leaf(leaf) = &config.statements[0] {
            assert!(leaf.value.is_none());
        } else {
            panic!("Expected leaf statement");
        }
    }

    #[test]
    fn test_deeply_nested_blocks() {
        let input = r#"
            level1 {
                level2 {
                    level3 {
                        level4 {
                            value 42;
                        }
                    }
                }
            }
        "#;

        let config = parse(input).unwrap();
        assert_eq!(config.statements.len(), 1);
    }

    #[test]
    fn test_invalid_ipv4_address() {
        // Test that invalid IPv4 addresses are rejected
        let input = "address 999.999.999.999;";
        let result = parse(input);
        assert!(result.is_err());
        if let Err(RouterLangError::ParseError(msg)) = result {
            assert!(msg.contains("Invalid IPv4 address"));
        }
    }

    #[test]
    fn test_invalid_ipv4_cidr() {
        // Test that invalid IPv4 CIDR with out-of-range prefix is rejected
        let input = "network 10.0.0.0/33;";
        let result = parse(input);
        assert!(result.is_err());
        if let Err(RouterLangError::ParseError(msg)) = result {
            assert!(msg.contains("Invalid IPv4 CIDR"));
        }
    }

    #[test]
    fn test_invalid_ipv4_octet() {
        // Test that IPv4 address with octet > 255 is rejected
        let input = "address 192.168.1.256;";
        let result = parse(input);
        assert!(result.is_err());
        if let Err(RouterLangError::ParseError(msg)) = result {
            assert!(msg.contains("Invalid IPv4 address"));
        }
    }

    #[test]
    fn test_valid_ipv4_types() {
        use std::net::Ipv4Addr;

        let input = r#"
            test {
                addr 192.168.1.1;
                cidr 10.0.0.0/24;
            }
        "#;

        let config = parse(input).unwrap();
        if let Statement::Block(block) = &config.statements[0] {
            // Check that the first leaf contains a proper Ipv4Addr
            if let Statement::Leaf(leaf) = &block.statements[0] {
                if let Some(Value::Ipv4Addr(addr)) = &leaf.value {
                    assert_eq!(*addr, Ipv4Addr::new(192, 168, 1, 1));
                } else {
                    panic!("Expected Ipv4Addr value");
                }
            }

            // Check that the second leaf contains a proper Ipv4Network
            if let Statement::Leaf(leaf) = &block.statements[1] {
                if let Some(Value::Ipv4Cidr(cidr)) = &leaf.value {
                    assert_eq!(cidr.ip(), Ipv4Addr::new(10, 0, 0, 0));
                    assert_eq!(cidr.prefix(), 24);
                } else {
                    panic!("Expected Ipv4Cidr value");
                }
            }
        }
    }

    #[test]
    fn test_valid_ipv6_types() {
        use std::net::Ipv6Addr;

        let input = r#"
            test {
                addr ::1;
                cidr 2001:db8::/32;
            }
        "#;

        let config = parse(input).unwrap();
        if let Statement::Block(block) = &config.statements[0] {
            // Check that the first leaf contains a proper Ipv6Addr
            if let Statement::Leaf(leaf) = &block.statements[0] {
                if let Some(Value::Ipv6Addr(addr)) = &leaf.value {
                    assert_eq!(*addr, Ipv6Addr::new(0, 0, 0, 0, 0, 0, 0, 1));
                } else {
                    panic!("Expected Ipv6Addr value");
                }
            }

            // Check that the second leaf contains a proper Ipv6Network
            if let Statement::Leaf(leaf) = &block.statements[1] {
                if let Some(Value::Ipv6Cidr(cidr)) = &leaf.value {
                    assert_eq!(cidr.prefix(), 32);
                } else {
                    panic!("Expected Ipv6Cidr value");
                }
            }
        }
    }

    #[test]
    fn test_leaf_key_extraction() {
        let input = r#"
            test {
                mtu 9000;
                description "test";
                enabled;
            }
        "#;

        let config = parse(input).unwrap();
        if let Statement::Block(block) = &config.statements[0] {
            assert_eq!(block.statements.len(), 3);

            // Check that leaf keys are properly extracted
            if let Statement::Leaf(leaf) = &block.statements[0] {
                assert_eq!(leaf.key, "mtu");
                assert!(matches!(leaf.value, Some(Value::Integer(9000))));
            } else {
                panic!("Expected leaf statement");
            }

            if let Statement::Leaf(leaf) = &block.statements[1] {
                assert_eq!(leaf.key, "description");
                assert!(matches!(leaf.value, Some(Value::String(_))));
            } else {
                panic!("Expected leaf statement");
            }

            if let Statement::Leaf(leaf) = &block.statements[2] {
                assert_eq!(leaf.key, "enabled");
                assert!(leaf.value.is_none());
            } else {
                panic!("Expected leaf statement");
            }
        } else {
            panic!("Expected block statement");
        }
    }

    // ===== Empty/Minimal Configs =====

    #[test]
    fn test_empty_config() {
        let input = "";
        let config = parse(input).unwrap();
        assert_eq!(config.statements.len(), 0);
    }

    #[test]
    fn test_single_leaf() {
        let input = "mtu 9000;";
        let config = parse(input).unwrap();
        assert_eq!(config.statements.len(), 1);

        if let Statement::Leaf(leaf) = &config.statements[0] {
            assert_eq!(leaf.key, "mtu");
            assert!(matches!(leaf.value, Some(Value::Integer(9000))));
        } else {
            panic!("Expected leaf statement");
        }
    }

    #[test]
    fn test_empty_block() {
        let input = "test { }";
        let config = parse(input).unwrap();
        assert_eq!(config.statements.len(), 1);

        if let Statement::Block(block) = &config.statements[0] {
            assert_eq!(block.path, vec!["test"]);
            assert_eq!(block.statements.len(), 0);
        } else {
            panic!("Expected block statement");
        }
    }

    // ===== Common Syntax Errors =====

    #[test]
    fn test_unclosed_block() {
        let input = "interfaces { eth0 { mtu 9000;";
        let result = parse(input);
        assert!(result.is_err());
    }

    #[test]
    fn test_missing_semicolon() {
        let input = "mtu 9000";
        let result = parse(input);
        assert!(result.is_err());
    }

    #[test]
    fn test_unexpected_eof() {
        let input = "interfaces {";
        let result = parse(input);
        assert!(result.is_err());
    }

    // ===== Number Boundaries =====

    #[test]
    fn test_integer_boundaries() {
        // Test i64 max
        let input = "max 9223372036854775807;";
        let config = parse(input).unwrap();
        if let Statement::Leaf(leaf) = &config.statements[0] {
            assert_eq!(leaf.value, Some(Value::Integer(i64::MAX)));
        }

        // Test i64 min
        let input = "min -9223372036854775808;";
        let config = parse(input).unwrap();
        if let Statement::Leaf(leaf) = &config.statements[0] {
            assert_eq!(leaf.value, Some(Value::Integer(i64::MIN)));
        }

        // Test zero
        let input = "zero 0;";
        let config = parse(input).unwrap();
        if let Statement::Leaf(leaf) = &config.statements[0] {
            assert_eq!(leaf.value, Some(Value::Integer(0)));
        }
    }

    #[test]
    fn test_negative_numbers() {
        let input = r#"
            test {
                neg_int -42;
                neg_float -3.14;
                neg_large -1000000;
            }
        "#;

        let config = parse(input).unwrap();
        if let Statement::Block(block) = &config.statements[0] {
            assert_eq!(block.statements.len(), 3);

            if let Statement::Leaf(leaf) = &block.statements[0] {
                assert!(matches!(leaf.value, Some(Value::Integer(-42))));
            }

            if let Statement::Leaf(leaf) = &block.statements[1] {
                if let Some(Value::Float(f)) = leaf.value {
                    assert!((f - (-3.14)).abs() < 0.01);
                }
            }

            if let Statement::Leaf(leaf) = &block.statements[2] {
                assert!(matches!(leaf.value, Some(Value::Integer(-1000000))));
            }
        }
    }

    // ===== String Basics =====

    #[test]
    fn test_empty_string() {
        let input = r#"name "";"#;
        let config = parse(input).unwrap();

        if let Statement::Leaf(leaf) = &config.statements[0] {
            assert_eq!(leaf.value, Some(Value::String(String::new())));
        } else {
            panic!("Expected leaf statement");
        }
    }

    #[test]
    fn test_string_with_spaces() {
        let input = r#"description "hello world";"#;
        let config = parse(input).unwrap();

        if let Statement::Leaf(leaf) = &config.statements[0] {
            assert_eq!(leaf.value, Some(Value::String("hello world".to_string())));
        } else {
            panic!("Expected leaf statement");
        }
    }

    #[test]
    fn test_long_string() {
        let long_text = "a".repeat(1000);
        let input = format!(r#"data "{}";"#, long_text);
        let config = parse(&input).unwrap();

        if let Statement::Leaf(leaf) = &config.statements[0] {
            assert_eq!(leaf.value, Some(Value::String(long_text)));
        } else {
            panic!("Expected leaf statement");
        }
    }

    // ===== Comment Variations =====

    #[test]
    fn test_comment_positions() {
        let input = r#"
            # Comment at start
            interfaces {
                # Comment in block
                eth0 {
                    mtu 9000; # Inline comment
                }
            }
            # Comment at end
        "#;

        let config = parse(input).unwrap();
        assert_eq!(config.statements.len(), 1);
    }

    #[test]
    fn test_comment_between_tokens() {
        let input = r#"
            interfaces /* comment */ {
                eth0 /* another comment */ {
                    mtu /* inline */ 9000;
                }
            }
        "#;

        let config = parse(input).unwrap();
        assert_eq!(config.statements.len(), 1);
    }

    // ===== IPv6 Formats =====

    #[test]
    fn test_ipv6_formats() {
        use std::net::Ipv6Addr;

        let input = r#"
            test {
                localhost ::1;
                full 2001:0db8:0000:0000:0000:0000:0000:0001;
                compressed 2001:db8::1;
                trailing 2001:db8::;
            }
        "#;

        let config = parse(input).unwrap();
        if let Statement::Block(block) = &config.statements[0] {
            assert_eq!(block.statements.len(), 4);

            // Verify localhost
            if let Statement::Leaf(leaf) = &block.statements[0] {
                if let Some(Value::Ipv6Addr(addr)) = &leaf.value {
                    assert_eq!(*addr, Ipv6Addr::new(0, 0, 0, 0, 0, 0, 0, 1));
                }
            }
        }
    }

    #[test]
    fn test_ipv6_cidr_formats() {
        let input = r#"
            test {
                net1 ::1/128;
                net2 2001:db8::/32;
                net3 fe80::/10;
            }
        "#;

        let config = parse(input).unwrap();
        if let Statement::Block(block) = &config.statements[0] {
            assert_eq!(block.statements.len(), 3);

            // Verify all are IPv6 CIDR
            for stmt in &block.statements {
                if let Statement::Leaf(leaf) = stmt {
                    assert!(matches!(leaf.value, Some(Value::Ipv6Cidr(_))));
                }
            }
        }
    }

    // ===== Block Path Tests =====

    #[test]
    fn test_multi_word_block_path() {
        let input = r#"
            interfaces {
                ge-0/0/0 {
                    unit 0 {
                        family inet {
                            address 192.168.1.1/24;
                        }
                    }
                }
            }
        "#;

        let config = parse(input).unwrap();
        if let Statement::Block(top) = &config.statements[0] {
            assert_eq!(top.path, vec!["interfaces"]);

            if let Statement::Block(iface) = &top.statements[0] {
                assert_eq!(iface.path, vec!["ge-0/0/0"]);

                if let Statement::Block(unit) = &iface.statements[0] {
                    assert_eq!(unit.path, vec!["unit", "0"]);

                    if let Statement::Block(family) = &unit.statements[0] {
                        assert_eq!(family.path, vec!["family", "inet"]);
                    }
                }
            }
        }
    }

    #[test]
    fn test_multiple_blocks_same_level() {
        let input = r#"
            interfaces { }
            firewall { }
            routing { }
        "#;

        let config = parse(input).unwrap();
        assert_eq!(config.statements.len(), 3);

        let paths: Vec<_> = config.statements.iter()
            .filter_map(|s| if let Statement::Block(b) = s { Some(&b.path) } else { None })
            .collect();

        assert_eq!(paths, vec![
            &vec!["interfaces"],
            &vec!["firewall"],
            &vec!["routing"]
        ]);
    }

    // ===== Array Edge Cases =====

    #[test]
    fn test_single_element_array() {
        let input = "ports [ 80 ];";
        let config = parse(input).unwrap();

        if let Statement::Leaf(leaf) = &config.statements[0] {
            if let Some(Value::Array(arr)) = &leaf.value {
                assert_eq!(arr.len(), 1);
                assert!(matches!(arr[0], Value::Integer(80)));
            } else {
                panic!("Expected array value");
            }
        }
    }

    #[test]
    fn test_mixed_type_array() {
        let input = r#"mixed [ 42, "hello", true, 3.14 ];"#;
        let config = parse(input).unwrap();

        if let Statement::Leaf(leaf) = &config.statements[0] {
            if let Some(Value::Array(arr)) = &leaf.value {
                assert_eq!(arr.len(), 4);
                assert!(matches!(arr[0], Value::Integer(42)));
                assert!(matches!(arr[1], Value::String(_)));
                assert!(matches!(arr[2], Value::Boolean(true)));
                assert!(matches!(arr[3], Value::Float(_)));
            } else {
                panic!("Expected array value");
            }
        }
    }

    // ===== Complex Scenarios =====

    #[test]
    fn test_realistic_router_config() {
        let input = r#"
            system {
                hostname core-router-01;
                domain-name example.com;

                ntp {
                    server "0.pool.ntp.org";
                    server "1.pool.ntp.org";
                }
            }

            interfaces {
                ge-0/0/0 {
                    description "WAN Link";
                    mtu 9000;
                    enabled;

                    unit 0 {
                        family inet {
                            address 203.0.113.1/30;
                        }
                    }
                }

                ge-0/0/1 {
                    description "LAN Link";

                    unit 0 {
                        family inet {
                            address 192.168.1.1/24;
                        }
                    }
                }
            }

            routing-options {
                static {
                    route 0.0.0.0/0 {
                        next-hop 203.0.113.2;
                    }
                }
                router-id 192.168.1.1;
            }

            firewall {
                filter wan-in {
                    term allow-established {
                        from {
                            protocol tcp;
                            tcp-flags [ syn, ack ];
                        }
                        then accept;
                    }

                    term default-deny {
                        then {
                            log;
                            reject;
                        }
                    }
                }
            }
        "#;

        let config = parse(input).unwrap();
        assert_eq!(config.statements.len(), 4);

        // Verify it parsed without errors and has correct structure
        let block_names: Vec<_> = config.statements.iter()
            .filter_map(|s| {
                if let Statement::Block(b) = s {
                    Some(b.path[0].as_str())
                } else {
                    None
                }
            })
            .collect();

        assert_eq!(block_names, vec!["system", "interfaces", "routing-options", "firewall"]);
    }

    #[test]
    fn test_large_config() {
        // Generate a config with 100+ statements
        let mut config_str = String::new();
        for i in 0..50 {
            config_str.push_str(&format!("server{} {{\n", i));
            config_str.push_str(&format!("    address 10.0.{}.1/24;\n", i));
            config_str.push_str(&format!("    port {};\n", 8000 + i));
            config_str.push_str("}\n");
        }

        let config = parse(&config_str).unwrap();
        assert_eq!(config.statements.len(), 50);

        // Verify each block has 2 leaves
        for stmt in &config.statements {
            if let Statement::Block(block) = stmt {
                assert_eq!(block.statements.len(), 2);
            }
        }
    }

    // ===== AST Operations =====

    #[test]
    fn test_ast_construction() {
        // Test programmatically building an AST
        let mut config = Config::new();
        assert_eq!(config.statements.len(), 0);

        // Add a leaf
        config.statements.push(Statement::Leaf(Leaf {
            key: "mtu".to_string(),
            value: Some(Value::Integer(9000)),
        }));

        // Add a block
        config.statements.push(Statement::Block(Block {
            path: vec!["interfaces".to_string()],
            statements: vec![
                Statement::Leaf(Leaf {
                    key: "eth0".to_string(),
                    value: None,
                }),
            ],
        }));

        assert_eq!(config.statements.len(), 2);
    }

    #[test]
    fn test_config_equality() {
        let input = r#"
            test {
                value 42;
            }
        "#;

        let config1 = parse(input).unwrap();
        let config2 = parse(input).unwrap();

        // Test PartialEq implementation
        assert_eq!(config1, config2);

        // Test Clone
        let config3 = config1.clone();
        assert_eq!(config1, config3);
    }
}
