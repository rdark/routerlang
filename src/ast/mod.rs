//! Abstract Syntax Tree (AST) types for RouterLang configurations.
//!
//! This module defines the data structures that represent a parsed RouterLang configuration.
//! The AST is a tree structure consisting of blocks and leaf statements, where blocks can
//! contain other blocks or leaves.

use std::net::{Ipv4Addr, Ipv6Addr};
use ipnetwork::{Ipv4Network, Ipv6Network};

/// The root of a RouterLang configuration abstract syntax tree.
///
/// A `Config` represents the entire parsed configuration and contains a list of top-level
/// statements (blocks and leaves).
///
/// # Examples
///
/// ```
/// use routerlang::{parse, Config};
///
/// let config = parse("interfaces { eth0 { mtu 9000; } }").unwrap();
/// println!("Config has {} top-level statements", config.statements.len());
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    /// The top-level statements in this configuration.
    pub statements: Vec<Statement>,
}

/// A statement in a RouterLang configuration.
///
/// Statements are the building blocks of a configuration. They can be either:
/// - **Blocks**: Hierarchical containers that group related configuration (`interfaces { ... }`)
/// - **Leaves**: Terminal key-value pairs or boolean flags (`mtu 9000;` or `enabled;`)
///
/// # Examples
///
/// ```
/// use routerlang::{parse, Statement};
///
/// let config = parse("interfaces { eth0 { mtu 9000; } }").unwrap();
///
/// match &config.statements[0] {
///     Statement::Block(block) => {
///         println!("Found a block: {:?}", block.path);
///     }
///     Statement::Leaf(leaf) => {
///         println!("Found a leaf: {}", leaf.key);
///     }
/// }
/// ```
#[derive(Debug, Clone, PartialEq)]
pub enum Statement {
    /// A hierarchical configuration block containing nested statements.
    Block(Block),
    /// A terminal configuration statement (key-value pair or flag).
    Leaf(Leaf),
}

/// A hierarchical configuration block.
///
/// Blocks group related configuration statements under a hierarchical path. The path
/// can have multiple components (e.g., `["unit", "0"]` for `unit 0 { ... }`).
///
/// # Examples
///
/// ```
/// use routerlang::{parse, Statement, Block};
///
/// let config = parse(r#"
///     interfaces {
///         ge-0/0/0 {
///             mtu 9000;
///         }
///     }
/// "#).unwrap();
///
/// if let Statement::Block(block) = &config.statements[0] {
///     assert_eq!(block.path, vec!["interfaces"]);
///     assert_eq!(block.statements.len(), 1);
/// }
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    /// The hierarchical path of this block (e.g., `["unit", "0"]` or `["interfaces"]`).
    pub path: Vec<String>,
    /// The statements contained within this block.
    pub statements: Vec<Statement>,
}

/// A terminal configuration statement.
///
/// A leaf represents a single configuration directive, which consists of a key and an
/// optional value. Leaves without values are boolean flags (e.g., `enabled;`).
///
/// # Examples
///
/// ```
/// use routerlang::{parse, Statement, Leaf, Value};
///
/// let config = parse("test { mtu 9000; enabled; }").unwrap();
///
/// if let Statement::Block(block) = &config.statements[0] {
///     // First leaf: key-value pair
///     if let Statement::Leaf(leaf) = &block.statements[0] {
///         assert_eq!(leaf.key, "mtu");
///         assert!(matches!(leaf.value, Some(Value::Integer(9000))));
///     }
///
///     // Second leaf: boolean flag
///     if let Statement::Leaf(leaf) = &block.statements[1] {
///         assert_eq!(leaf.key, "enabled");
///         assert!(leaf.value.is_none());
///     }
/// }
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Leaf {
    /// The key (identifier) of this leaf statement.
    pub key: String,
    /// The value associated with this key, or `None` for boolean flags.
    pub value: Option<Value>,
}

/// A value in a RouterLang configuration.
///
/// Values can be primitive types (strings, numbers, booleans), network types
/// (IP addresses and CIDR blocks), arrays, or null.
///
/// Network types use proper Rust types ([`Ipv4Addr`], [`Ipv4Network`], etc.) and are
/// validated during parsing, ensuring invalid IP addresses cannot exist in the AST.
///
/// # Examples
///
/// ```
/// use routerlang::{parse, Statement, Value};
/// use std::net::Ipv4Addr;
///
/// let config = parse(r#"
///     test {
///         name "router-01";
///         mtu 9000;
///         weight 1.5;
///         enabled true;
///         address 192.168.1.1;
///         network 10.0.0.0/24;
///         ports [ 80, 443 ];
///     }
/// "#).unwrap();
///
/// if let Statement::Block(block) = &config.statements[0] {
///     let leaves: Vec<_> = block.statements.iter()
///         .filter_map(|s| if let Statement::Leaf(l) = s { Some(l) } else { None })
///         .collect();
///
///     // String value
///     assert!(matches!(leaves[0].value, Some(Value::String(_))));
///
///     // Integer value
///     assert!(matches!(leaves[1].value, Some(Value::Integer(9000))));
///
///     // IPv4 address
///     if let Some(Value::Ipv4Addr(addr)) = &leaves[4].value {
///         assert_eq!(*addr, Ipv4Addr::new(192, 168, 1, 1));
///     }
/// }
/// ```
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// A string value (quoted or unquoted).
    String(String),
    /// A 64-bit signed integer.
    Integer(i64),
    /// A 64-bit floating point number.
    Float(f64),
    /// A boolean value (`true` or `false`).
    Boolean(bool),
    /// An IPv4 address (e.g., `192.168.1.1`).
    ///
    /// Validated during parsing to ensure it's a valid IPv4 address.
    Ipv4Addr(Ipv4Addr),
    /// An IPv4 network in CIDR notation (e.g., `10.0.0.0/24`).
    ///
    /// Validated during parsing to ensure both the address and prefix are valid.
    Ipv4Cidr(Ipv4Network),
    /// An IPv6 address (e.g., `::1` or `2001:db8::1`).
    ///
    /// Validated during parsing to ensure it's a valid IPv6 address.
    Ipv6Addr(Ipv6Addr),
    /// An IPv6 network in CIDR notation (e.g., `::1/128`).
    ///
    /// Validated during parsing to ensure both the address and prefix are valid.
    Ipv6Cidr(Ipv6Network),
    /// An array of values (e.g., `[ 1, 2, 3 ]`).
    ///
    /// Arrays can contain any value type, including nested arrays.
    Array(Vec<Value>),
}

impl Config {
    /// Creates a new empty configuration.
    ///
    /// # Examples
    ///
    /// ```
    /// use routerlang::Config;
    ///
    /// let config = Config::new();
    /// assert_eq!(config.statements.len(), 0);
    /// ```
    pub fn new() -> Self {
        Config {
            statements: Vec::new(),
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Self::new()
    }
}
