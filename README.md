# RouterLang

A human-friendly configuration language for router and firewall systems, inspired by JunOS.

## Features

- Hierarchical block-based syntax
- Native support for network types (IP addresses, CIDR notation)
- Comments (single-line `#` and multi-line `/* */`)
- Arrays and multiple value types
- Interface identifiers with special characters (e.g., `ge-0/0/0`)

## Syntax Example

```routerlang
interfaces {
    ge-0/0/0 {
        description "WAN Link";
        mtu 9000;

        unit 0 {
            family inet {
                address 192.168.1.1/24;
            }
        }
    }
}

firewall {
    filter wan-in {
        term allow-established {
            from {
                protocol tcp;
            }
            then accept;
        }
    }
}
```

## Building

```bash
cargo build
cargo test
```

## Usage

```rust
use routerlang::parse;

let config = r#"
    interfaces {
        eth0 {
            address 10.0.0.1/24;
        }
    }
"#;

let ast = parse(config).unwrap();
```

## Roadmap

- [ ] Complete parser implementation
- [ ] AST to configuration tree
- [ ] Schema-based validation
- [ ] CLI tool for parsing and validation
- [ ] Configuration diff/merge
- [ ] System integration (nftables, routing daemons)
