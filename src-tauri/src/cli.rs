//! 命令行入口。
//!
//! 原始程序的类型路径为 `hutao_installer::cli::arg::Command`，
//! 说明它使用了 `clap` 的派生宏定义子命令。

pub mod arg {
    use clap::{Parser, Subcommand};

    /// 安装模式：在线 / 离线。
    #[allow(dead_code)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum CommandMode {
        Online,
        Offline,
    }

    impl Default for CommandMode {
        fn default() -> Self {
            Self::Online
        }
    }

    #[derive(Debug, Clone, Copy, Subcommand)]
    pub enum Command {
        /// 安装 Snap Hutao
        Install,
        /// 更新 Snap Hutao
        Update,
    }

    #[derive(Debug, Parser, Default)]
    #[command(
        name = "hutao-installer",
        version,
        about = "Snap Hutao Deployment installer",
        disable_help_subcommand = true
    )]
    pub struct Args {
        #[command(subcommand)]
        pub command: Option<Command>,

        /// 使用离线模式（配合内嵌安装包）
        #[arg(long, default_value_t = false)]
        pub offline: bool,

        /// 内部参数：单实例窗口切换
        #[arg(short = 'i', long, default_value_t = false)]
        pub internal: bool,
    }

    #[allow(dead_code)]
    impl Args {
        pub fn mode(&self) -> CommandMode {
            if self.offline {
                CommandMode::Offline
            } else {
                CommandMode::Online
            }
        }
    }
}

#[allow(unused_imports)]
pub use arg::{Args, Command, CommandMode};


