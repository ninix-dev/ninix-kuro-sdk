//! 库洛游戏的本机安装规则。仅分析调用方提供的路径，不访问注册表或文件系统。
#![forbid(unsafe_code)]
#![doc = include_str!("../README.md")]

pub mod catalog;
pub mod install;
