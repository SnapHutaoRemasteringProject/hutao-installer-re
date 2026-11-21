use crate::types::ThreeButtonResult;
use rfd::{MessageButtons, MessageDialog, MessageDialogResult, MessageLevel};

fn dialog(title: &str, message: &str, level: MessageLevel, buttons: MessageButtons) -> MessageDialogResult {
    MessageDialog::new()
        .set_title(title)
        .set_description(message)
        .set_level(level)
        .set_buttons(buttons)
        .show()
}

/// 普通信息提示（只有一个“确定”）。
pub fn message(title: &str, text: &str) -> MessageDialogResult {
    dialog(title, text, MessageLevel::Info, MessageButtons::Ok)
}

/// 错误提示（红色错误图标）。
pub fn error(title: &str, text: &str) -> MessageDialogResult {
    dialog(title, text, MessageLevel::Error, MessageButtons::Ok)
}

/// 确认对话框：返回 `true` 表示用户选择“确定/是”。
pub fn confirm(title: &str, text: &str) -> bool {
    matches!(
        dialog(title, text, MessageLevel::Warning, MessageButtons::OkCancel),
        MessageDialogResult::Ok | MessageDialogResult::Yes
    )
}

/// 两个自定义按钮：返回 `true` 表示选择了 `ok`。
pub fn two_btn(title: &str, text: &str, ok: &str, cancel: &str) -> bool {
    let result = dialog(
        title,
        text,
        MessageLevel::Warning,
        MessageButtons::OkCancelCustom(ok.to_string(), cancel.to_string()),
    );
    match result {
        MessageDialogResult::Ok | MessageDialogResult::Yes => true,
        MessageDialogResult::Custom(ref label) => label == ok,
        _ => false,
    }
}

/// 三个自定义按钮：返回 `[yes, no, cancel]`。
pub fn three_btn(title: &str, text: &str, yes: &str, no: &str, cancel: &str) -> ThreeButtonResult {
    let result = dialog(
        title,
        text,
        MessageLevel::Warning,
        MessageButtons::YesNoCancelCustom(yes.to_string(), no.to_string(), cancel.to_string()),
    );
    match result {
        MessageDialogResult::Yes => [true, false, false],
        MessageDialogResult::No => [false, true, false],
        MessageDialogResult::Cancel => [false, false, true],
        MessageDialogResult::Custom(ref label) if label == yes => [true, false, false],
        MessageDialogResult::Custom(ref label) if label == no => [false, true, false],
        _ => [false, false, true],
    }
}
