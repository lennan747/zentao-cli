//! 禅道v9.0.3 命令行客户端库。

// clippy 1.99 起对 `#[async_trait]` 生成的返回 `Result` 的方法报 double_must_use；
// 应用层端口 trait 全部由该宏生成，属宏生成的误报，故在 crate 级统一豁免。
#![allow(clippy::double_must_use)]

pub mod adapters;
pub mod application;
pub mod cli;
pub mod domain;
pub mod infrastructure;
