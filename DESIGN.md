# RouterLang Design Document

## Overview

RouterLang is a human-friendly configuration language for Linux-based router/firewall systems, inspired by JunOS. It provides hierarchical, block-based syntax with native support for network-specific data types.

## Design Decisions

### 1. Grammar-Based Approach (pest)

We chose a custom grammar over JSON Schema as the primary language definition because:
- Full control over human-friendly syntax
- Natural hierarchical representation
- Support for comments and flexible formatting
- Can add syntactic sugar as needed

### 2. Syntax Style

**JunOS-inspired hierarchical blocks:**
```routerlang
interfaces {
    ge-0/0/0 {
        address 192.168.1.1/24;
        mtu 9000;
    }
}
```

**Key features:**
- Blocks: `path { statements }`
- Leafs: `key value;`
- Boolean flags: `enabled;`
- Comments: `#` and `/* */`
- Multi-word block paths: `unit 0 { }`
- Single-word leaf keys: `mtu 9000;`

### 3. Data Types

The parser natively understands:
- **Integers**: `9000`, `-1`
- **Floats**: `1.5`, `-0.5`
- **Booleans**: `true`, `false`
- **IPv4 addresses**: `192.168.1.1`
- **IPv4 CIDR**: `10.0.0.0/24`
- **IPv6 addresses**: `::1`, `2001:db8::1`
- **IPv6 CIDR**: `::1/128`, `2001:db8::/32`
- **Strings**: `"quoted"` or `unquoted`
- **Arrays**: `[ value1, value2 ]`

### 4. Identifiers

Identifiers support special characters for network interface names:
- Letters, digits, hyphens, underscores
- Slashes, dots, colons (for interfaces like `ge-0/0/0`, `eth0.100`)
- Can start with letters or digits

**Reserved words:** `true`, `false`, `null`

### 5. Path Handling

- **Block paths**: Can have multiple identifiers (e.g., `unit 0`, `family inet`)
- **Leaf paths**: Single identifier only (e.g., `mtu`, `address`)

This distinction prevents ambiguity between multi-word paths and key-value pairs.

## Grammar Structure

```
config
  └─ statement*
       ├─ block: block_path { statement* }
       └─ leaf: leaf_path value? ;
```

## Current Limitations

1. **Domain names starting with digits** must be quoted (e.g., `"0.pool.ntp.org"`)
2. **IPv6 parsing** is simplified - handles common forms but not all edge cases
3. **Multi-value leaf statements** not yet supported (e.g., `route 0.0.0.0/0 next-hop 192.168.1.254;`)
4. **No validation** - parser accepts any syntactically valid config

## Next Steps

### Short Term
1. Add comprehensive validation rules
2. Improve IPv6 parsing for all RFC-compliant formats
3. Better error messages with line/column info
4. Add support for multi-value leaf statements if needed

### Medium Term
1. Configuration tree representation (path-based like VyOS)
2. Diff/merge operations for commit/rollback
3. Convert AST to configuration tree
4. Schema system for defining valid configurations

### Long Term
1. Integration with system (nftables, routing daemons)
2. Transaction/commit system
3. Configuration candidate management
4. Operational vs configuration mode
5. CLI interface with auto-completion
6. Configuration templates and inheritance

## Technical Stack

- **Parser**: pest (PEG parser)
- **Language**: Rust
- **AST**: Custom types in `src/ast/`
- **Target Platform**: Linux
- **Integration**: nftables, FRR, systemd-networkd

## Example Workflow

```
.conf file → Parser → AST → Config Tree → Validator → System Integration
                                              ↓
                                        JSON Schema (optional)
```

## References

- JunOS configuration syntax
- VyOS configuration system
- YANG/NETCONF (for validation patterns)
- pest parser documentation
