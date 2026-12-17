[package]
name = "@@slug@@"
version = "@@version@@"
edition = "2021"
description = "@@description@@"
license = "MIT"
readme = "README.md"

[lib]
name = "@@snake@@"
path = "src/lib.rs"

[[bin]]
name = "@@slug@@"
path = "src/main.rs"

[lints.rust]
unsafe_code = "forbid"
