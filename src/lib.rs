//! 库洛游戏的本机规则和官方启动器数据解析。网络和文件读写均由调用方负责。
#![forbid(unsafe_code)]
#![doc = include_str!("../README.md")]

pub mod catalog;
pub mod install;
pub mod launcher;
pub mod resources;
