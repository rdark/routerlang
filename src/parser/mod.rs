use pest_derive::Parser;

#[derive(Parser)]
#[grammar = "parser/config.pest"]
pub struct ConfigParser;

pub use pest::iterators::{Pair, Pairs};

#[cfg(test)]
mod tests {
    use super::*;
    use pest::Parser;

    #[test]
    fn test_simple_leaf() {
        let input = "mtu 9000;";
        let result = ConfigParser::parse(Rule::config, input);
        assert!(result.is_ok());
    }

    #[test]
    fn test_simple_block() {
        let input = r#"
            interfaces {
                eth0 {
                    address 10.0.0.1/24;
                }
            }
        "#;
        let result = ConfigParser::parse(Rule::config, input);
        assert!(result.is_ok());
    }

    #[test]
    fn test_interface_identifier() {
        let input = "ge-0/0/0 { }";
        let result = ConfigParser::parse(Rule::config, input);
        assert!(result.is_ok());
    }

    #[test]
    fn test_comments() {
        let input = r#"
            # Single line comment
            interfaces {
                /* Multi-line
                   comment */
                eth0 {
                    mtu 1500; # inline comment
                }
            }
        "#;
        let result = ConfigParser::parse(Rule::config, input);
        assert!(result.is_ok());
    }
}
