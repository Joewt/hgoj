//! 原生文本编辑器（GPUI 原型用）。
//!
//! GPUI 只提供元素与文本绘制，没有现成的输入框控件（Zed 自带的 ui crate 未随
//! gpui 发布），所以这里自己实现一个够用的多行编辑器：ASCII 输入、退格、
//! 方向键、Home/End、回车与 Tab。
//!
//! 明确的能力缺口：没有接 EntityInputHandler，因此中文输入法（IME）候选窗不可用，
//! 也就没法在原生窗口里输入中文——这是原型阶段必须记录的成本。

use gpui::{App, FocusHandle, KeyDownEvent, SharedString};

pub struct TextEditor {
    pub text: String,
    pub caret: usize,
    pub multiline: bool,
    pub placeholder: SharedString,
    pub focus: FocusHandle,
}

impl TextEditor {
    pub fn new(cx: &mut App, multiline: bool, placeholder: &str) -> Self {
        Self {
            text: String::new(),
            caret: 0,
            multiline,
            placeholder: SharedString::from(placeholder.to_string()),
            focus: cx.focus_handle(),
        }
    }

    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
        self.caret = self.text.len();
    }

    pub fn insert(&mut self, s: &str) {
        self.text.insert_str(self.caret, s);
        self.caret += s.len();
    }

    fn prev_boundary(&self) -> usize {
        if self.caret == 0 {
            return 0;
        }
        let mut i = self.caret - 1;
        while i > 0 && !self.text.is_char_boundary(i) {
            i -= 1;
        }
        i
    }

    fn next_boundary(&self) -> usize {
        if self.caret >= self.text.len() {
            return self.text.len();
        }
        let mut i = self.caret + 1;
        while i < self.text.len() && !self.text.is_char_boundary(i) {
            i += 1;
        }
        i
    }

    fn line_start(&self) -> usize {
        self.text[..self.caret].rfind('\n').map(|i| i + 1).unwrap_or(0)
    }

    fn line_end(&self) -> usize {
        self.text[self.caret..]
            .find('\n')
            .map(|i| self.caret + i)
            .unwrap_or(self.text.len())
    }

    fn backspace(&mut self) {
        if self.caret == 0 {
            return;
        }
        let prev = self.prev_boundary();
        self.text.replace_range(prev..self.caret, "");
        self.caret = prev;
    }

    fn delete(&mut self) {
        if self.caret >= self.text.len() {
            return;
        }
        let next = self.next_boundary();
        self.text.replace_range(self.caret..next, "");
    }

    fn move_vertical(&mut self, down: bool) {
        let start = self.line_start();
        let column = self.caret - start;
        let target_start = if down {
            let end = self.line_end();
            if end >= self.text.len() {
                return;
            }
            end + 1
        } else {
            if start == 0 {
                return;
            }
            self.text[..start - 1].rfind('\n').map(|i| i + 1).unwrap_or(0)
        };
        let target_end = self.text[target_start..]
            .find('\n')
            .map(|i| target_start + i)
            .unwrap_or(self.text.len());
        let target = (target_start + column).min(target_end);
        let mut t = target;
        while t > target_start && !self.text.is_char_boundary(t) {
            t -= 1;
        }
        self.caret = t;
    }

    /// 返回 true 表示事件已被消费，调用方需要重绘。
    pub fn handle_key(&mut self, event: &KeyDownEvent) -> bool {
        let ks = &event.keystroke;
        if ks.modifiers.control || ks.modifiers.platform || ks.modifiers.alt {
            return false;
        }
        match ks.key.as_str() {
            "backspace" => {
                self.backspace();
                true
            }
            "delete" => {
                self.delete();
                true
            }
            "left" => {
                self.caret = self.prev_boundary();
                true
            }
            "right" => {
                self.caret = self.next_boundary();
                true
            }
            "home" => {
                self.caret = self.line_start();
                true
            }
            "end" => {
                self.caret = self.line_end();
                true
            }
            "up" => {
                self.move_vertical(false);
                true
            }
            "down" => {
                self.move_vertical(true);
                true
            }
            "enter" => {
                if self.multiline {
                    self.insert("\n");
                    true
                } else {
                    false
                }
            }
            "tab" => {
                if self.multiline {
                    self.insert("    ");
                    true
                } else {
                    false
                }
            }
            _ => match ks.key_char.as_ref() {
                Some(ch) => {
                    self.insert(ch);
                    true
                }
                None => false,
            },
        }
    }

    pub fn line_of_caret(&self) -> usize {
        self.text[..self.caret].matches('\n').count()
    }
}
