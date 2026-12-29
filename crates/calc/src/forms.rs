// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! Dialogs described by data. A form reads its fields from one function of
//! the helper, if any, and hands them to another when OK is pressed. The names
//! of the fields are the names of the arguments in `libregui_calc.py`.

use app::Texts;
use app::dialogs::{Answer, Shape, field, modal};
use eframe::egui::{self, Ui};
use serde_json::{Map, Value};

pub enum Kind {
    /// One line of text.
    Text,
    /// Several lines of text.
    Lines,
    Password,
    /// A number between two limits, with `factor` between what is shown and
    /// what the helper gets: 100 shows millimetres for 1/100 mm.
    Number {
        from: f64,
        to: f64,
        factor: f64,
    },
    Check,
    /// Value for the helper and message to show.
    Choice(&'static [(&'static str, &'static str)]),
}

pub struct Field {
    /// The name of the argument.
    pub name: &'static str,
    /// The message with its label.
    pub label: &'static str,
    pub kind: Kind,
    /// As JSON; used when the form reads nothing.
    pub default: &'static str,
}

pub struct Form {
    /// The message with the title.
    pub title: &'static str,
    /// The function that fills the fields, or "".
    pub read: &'static str,
    /// The function OK calls, or a UNO command.
    pub run: &'static str,
    /// Further arguments as a JSON object.
    pub fixed: &'static str,
    pub fields: &'static [Field],
    /// The message for the result, with the values of the answer, or "".
    pub done: &'static str,
}

const fn f(name: &'static str, label: &'static str, kind: Kind, default: &'static str) -> Field {
    Field {
        name,
        label,
        kind,
        default,
    }
}

pub static ROW_HEIGHT: Form = Form {
    title: "row-height",
    read: "measure",
    run: "size",
    fixed: "{}",
    fields: &[f(
        "Height",
        "row-height-label",
        Kind::Number {
            from: 0.0,
            to: 144.0,
            factor: 100.0,
        },
        "500",
    )],
    done: "",
};

pub static COLUMN_WIDTH: Form = Form {
    title: "column-width",
    read: "measure",
    run: "size",
    fixed: "{}",
    fields: &[f(
        "Width",
        "column-width-label",
        Kind::Number {
            from: 0.0,
            to: 1000.0,
            factor: 100.0,
        },
        "1693",
    )],
    done: "",
};

pub static GO_TO: Form = Form {
    title: "go-to",
    read: "",
    run: ".uno:GoToCell",
    fixed: "{}",
    fields: &[f("ToPoint", "go-to-label", Kind::Text, "\"\"")],
    done: "",
};

pub static NAME: Form = Form {
    title: "define-name",
    read: "name_here",
    run: "names",
    fixed: "{}",
    fields: &[
        f("Add", "name-label", Kind::Text, "\"\""),
        f("Content", "refers-to-label", Kind::Text, "\"\""),
    ],
    done: "",
};

pub static GOAL_SEEK: Form = Form {
    title: "goal-seek",
    read: "",
    run: "goal_seek",
    fixed: r#"{"Apply":true}"#,
    fields: &[
        f("Formula", "goal-formula", Kind::Text, "\"\""),
        f(
            "Goal",
            "goal-value",
            Kind::Number {
                from: -1e15,
                to: 1e15,
                factor: 1.0,
            },
            "0",
        ),
        f("Variable", "goal-variable", Kind::Text, "\"\""),
    ],
    done: "goal-done",
};

pub static DUPLICATES: Form = Form {
    title: "remove-duplicates",
    read: "",
    run: "replace_duplicates",
    fixed: "{}",
    fields: &[f("Header", "has-headers", Kind::Check, "true")],
    done: "duplicates-done",
};

pub static SPLIT: Form = Form {
    title: "text-to-columns",
    read: "",
    run: "split_text",
    fixed: "{}",
    fields: &[
        f("Separators", "separators-label", Kind::Text, "\";\""),
        f("Merge", "separators-merge", Kind::Check, "false"),
    ],
    done: "",
};

pub static VALIDATION: Form = Form {
    title: "validation",
    read: "validation",
    run: "validation",
    fixed: "{}",
    fields: &[
        f(
            "Type",
            "validation-allow",
            Kind::Choice(&[
                ("ANY", "validation-any"),
                ("WHOLE", "validation-whole"),
                ("DECIMAL", "validation-decimal"),
                ("LIST", "validation-list"),
                ("DATE", "validation-date"),
                ("TIME", "validation-time"),
                ("TEXT_LEN", "validation-length"),
                ("CUSTOM", "validation-custom"),
            ]),
            "\"ANY\"",
        ),
        f(
            "Operator",
            "validation-data",
            Kind::Choice(&[
                ("BETWEEN", "operator-between"),
                ("NOT_BETWEEN", "operator-not-between"),
                ("EQUAL", "operator-equal"),
                ("NOT_EQUAL", "operator-not-equal"),
                ("GREATER", "operator-greater"),
                ("LESS", "operator-less"),
                ("GREATER_EQUAL", "operator-greater-equal"),
                ("LESS_EQUAL", "operator-less-equal"),
            ]),
            "\"BETWEEN\"",
        ),
        f("Formula1", "validation-first", Kind::Text, "\"\""),
        f("Formula2", "validation-second", Kind::Text, "\"\""),
        f("IgnoreBlank", "validation-blank", Kind::Check, "true"),
        f("InputTitle", "validation-input-title", Kind::Text, "\"\""),
        f("InputText", "validation-input", Kind::Text, "\"\""),
        f(
            "Alert",
            "validation-alert",
            Kind::Choice(&[
                ("STOP", "alert-stop"),
                ("WARNING", "alert-warning"),
                ("INFO", "alert-info"),
            ]),
            "\"STOP\"",
        ),
        f("ErrorTitle", "validation-error-title", Kind::Text, "\"\""),
        f("ErrorText", "validation-error", Kind::Text, "\"\""),
    ],
    done: "",
};

pub static NOTE: Form = Form {
    title: "note",
    read: "note",
    run: "note",
    fixed: "{}",
    fields: &[f("Text", "note-label", Kind::Lines, "\"\"")],
    done: "",
};

pub static PROTECT: Form = Form {
    title: "protect-sheet",
    read: "",
    run: "sheet_protect",
    fixed: r#"{"On":true}"#,
    fields: &[f("Password", "password-label", Kind::Password, "\"\"")],
    done: "",
};

pub static UNPROTECT: Form = Form {
    title: "unprotect-sheet",
    read: "",
    run: "sheet_protect",
    fixed: r#"{"On":false}"#,
    fields: &[f("Password", "password-label", Kind::Password, "\"\"")],
    done: "",
};

/// Millimetres of a page.
const MM: Kind = Kind::Number {
    from: 0.0,
    to: 500.0,
    factor: 100.0,
};

pub static PAGE: Form = Form {
    title: "page-setup",
    read: "page",
    run: "page",
    fixed: "{}",
    fields: &[
        f("TopMargin", "margin-top", MM, "1900"),
        f("BottomMargin", "margin-bottom", MM, "1900"),
        f("LeftMargin", "margin-left", MM, "1800"),
        f("RightMargin", "margin-right", MM, "1800"),
        f(
            "PageScale",
            "page-scale",
            Kind::Number {
                from: 10.0,
                to: 400.0,
                factor: 1.0,
            },
            "100",
        ),
        f("CenterHorizontally", "center-across", Kind::Check, "false"),
        f("CenterVertically", "center-down", Kind::Check, "false"),
        f("PrintGrid", "print-grid", Kind::Check, "false"),
        f("PrintHeaders", "print-headers", Kind::Check, "false"),
    ],
    done: "",
};

pub static CONDITION: Form = Form {
    title: "condition-add",
    read: "",
    run: "condition_simple",
    fixed: "{}",
    fields: &[
        f(
            "Operator",
            "condition-operator",
            Kind::Choice(&[
                ("GREATER", "operator-greater"),
                ("LESS", "operator-less"),
                ("BETWEEN", "operator-between"),
                ("EQUAL", "operator-equal"),
                ("NOT_EQUAL", "operator-not-equal"),
                ("FORMULA", "condition-formula"),
            ]),
            "\"GREATER\"",
        ),
        f("Formula1", "condition-first", Kind::Text, "\"\""),
        f("Formula2", "condition-second", Kind::Text, "\"\""),
        f(
            "Look",
            "condition-look",
            Kind::Choice(&[
                ("Red", "look-red"),
                ("Yellow", "look-yellow"),
                ("Green", "look-green"),
            ]),
            "\"Red\"",
        ),
    ],
    done: "",
};

pub static HEADER: Form = Form {
    title: "header-footer",
    read: "header_all",
    run: "header_all",
    fixed: "{}",
    fields: &[
        f("HeaderLeft", "header-left", Kind::Text, "\"\""),
        f("HeaderCenter", "header-center", Kind::Text, "\"\""),
        f("HeaderRight", "header-right", Kind::Text, "\"\""),
        f("FooterLeft", "footer-left", Kind::Text, "\"\""),
        f("FooterCenter", "footer-center", Kind::Text, "\"\""),
        f("FooterRight", "footer-right", Kind::Text, "\"\""),
    ],
    done: "",
};

const DIRECTIONS: Kind = Kind::Choice(&[("up", "sort-up"), ("down", "sort-down")]);

pub static SORT: Form = Form {
    title: "sort-dialog",
    read: "",
    run: "sort_by",
    fixed: "{}",
    fields: &[
        f("Column1", "sort-first", Kind::Text, "\"A\""),
        f("Order1", "sort-order", DIRECTIONS, "\"up\""),
        f("Column2", "sort-second", Kind::Text, "\"\""),
        f("Order2", "sort-order", DIRECTIONS, "\"up\""),
        f("Column3", "sort-third", Kind::Text, "\"\""),
        f("Order3", "sort-order", DIRECTIONS, "\"up\""),
        f("Header", "has-headers", Kind::Check, "true"),
    ],
    done: "",
};

pub static SUBTOTALS: Form = Form {
    title: "subtotals",
    read: "",
    run: "subtotals",
    fixed: "{}",
    fields: &[
        f("Group", "subtotals-group", Kind::Text, "\"A\""),
        f(
            "Function",
            "subtotals-function",
            Kind::Choice(&[
                ("SUM", "function-sum"),
                ("COUNT", "function-count"),
                ("AVERAGE", "function-average"),
                ("MAX", "function-max"),
                ("MIN", "function-min"),
            ]),
            "\"SUM\"",
        ),
        f("Column", "subtotals-column", Kind::Text, "\"B\""),
    ],
    done: "",
};

pub static FIND: Form = Form {
    title: "find",
    read: "",
    run: "find",
    fixed: "{}",
    fields: &[
        f("Text", "find-text", Kind::Text, "\"\""),
        f("Case", "find-case", Kind::Check, "false"),
        f("Whole", "find-whole", Kind::Check, "false"),
    ],
    done: "find-done",
};

pub static REPLACE: Form = Form {
    title: "replace",
    read: "",
    run: "replace_all",
    fixed: "{}",
    fields: &[
        f("Text", "find-text", Kind::Text, "\"\""),
        f("New", "replace-text", Kind::Text, "\"\""),
        f("Case", "find-case", Kind::Check, "false"),
        f("Whole", "find-whole", Kind::Check, "false"),
    ],
    done: "replace-done",
};

pub static NAME_REMOVE: Form = Form {
    title: "name-remove",
    read: "",
    run: "names",
    fixed: "{}",
    fields: &[f("Remove", "name-label", Kind::Text, "\"\"")],
    done: "",
};

pub static PIVOT: Form = Form {
    title: "pivot",
    read: "",
    run: "pivot",
    fixed: "{}",
    fields: &[
        f("Rows", "pivot-rows", Kind::Text, "\"\""),
        f("Columns", "pivot-columns", Kind::Text, "\"\""),
        f("Values", "pivot-values", Kind::Text, "\"\""),
        f(
            "Function",
            "pivot-function",
            Kind::Choice(&[
                ("SUM", "pivot-sum"),
                ("COUNT", "pivot-count"),
                ("AVERAGE", "pivot-average"),
            ]),
            "\"SUM\"",
        ),
    ],
    done: "",
};

pub static LINK: Form = Form {
    title: "link",
    read: "",
    run: "link",
    fixed: "{}",
    fields: &[
        f("Text", "link-text", Kind::Text, "\"\""),
        f("Address", "link-address", Kind::Text, "\"https://\""),
    ],
    done: "",
};

// New forms go above this line.

/// A form on screen.
pub struct Open {
    pub form: &'static Form,
    values: Map<String, Value>,
    /// What is typed into the fields for numbers.
    typed: Map<String, Value>,
    fresh: bool,
}

/// "1,5" or "1.5".
fn number(text: &str) -> Option<f64> {
    text.trim().replace(',', ".").parse().ok()
}

impl Open {
    /// `read` is what the function `form.read` returned.
    pub fn new(form: &'static Form, read: &Value, texts: &Texts) -> Self {
        let mut values = Map::new();
        let mut typed = Map::new();
        for field in form.fields {
            let default = serde_json::from_str(field.default).unwrap_or_default();
            let value = match &read[field.name] {
                Value::Null => default,
                value => value.clone(),
            };
            if let Kind::Number { factor, .. } = field.kind {
                let shown = value.as_f64().unwrap_or_default() / factor;
                let mut shown = ((shown * 100.0).round() / 100.0).to_string();
                if texts.decimal_comma() {
                    shown = shown.replace('.', ",");
                }
                typed.insert(field.name.to_owned(), shown.into());
            }
            values.insert(field.name.to_owned(), value);
        }
        Self {
            form,
            values,
            typed,
            fresh: true,
        }
    }

    /// `false` once it is closed. `out` gets the arguments after OK.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        texts: &Texts,
        out: &mut Option<Map<String, Value>>,
    ) -> bool {
        let mut shape = Shape::new(crate::title(texts, self.form.title), 380.0);
        shape.ok_enabled = self.form.fields.iter().all(|field| match field.kind {
            Kind::Number { from, to, .. } => self.typed[field.name]
                .as_str()
                .and_then(number)
                .is_some_and(|n| (from..=to).contains(&n)),
            _ => true,
        });
        let fresh = std::mem::take(&mut self.fresh);
        let answer = modal(ctx, texts, shape, fresh, |ui| self.fields(ui, texts, fresh));
        match answer {
            None => true,
            Some(Answer::Ok) => {
                for field in self.form.fields {
                    if let Kind::Number { factor, .. } = field.kind
                        && let Some(n) = self.typed[field.name].as_str().and_then(number)
                    {
                        let n = n * factor;
                        let whole = n.fract() == 0.0 && n.abs() < 1e15;
                        let value = if whole { (n as i64).into() } else { n.into() };
                        self.values.insert(field.name.to_owned(), value);
                    }
                }
                let fixed: Map<String, Value> =
                    serde_json::from_str(self.form.fixed).unwrap_or_default();
                self.values.extend(fixed);
                *out = Some(std::mem::take(&mut self.values));
                false
            }
            Some(_) => false,
        }
    }

    fn fields(&mut self, ui: &mut Ui, texts: &Texts, fresh: bool) {
        for (place, one) in self.form.fields.iter().enumerate() {
            let first = fresh && place == 0;
            let value = self.values.entry(one.name).or_insert(Value::Null);
            match one.kind {
                Kind::Check => {
                    let mut on = value.as_bool().unwrap_or_default();
                    ui.checkbox(&mut on, texts.get(one.label));
                    *value = on.into();
                }
                Kind::Choice(options) => {
                    let label = ui.label(texts.get(one.label));
                    let current = value.as_str().unwrap_or_default().to_owned();
                    let shown = options.iter().find(|(option, _)| *option == current);
                    let shown = shown.map(|(_, key)| texts.get(key)).unwrap_or_default();
                    egui::ComboBox::from_id_salt(one.name)
                        .selected_text(shown)
                        .width(240.0)
                        .show_ui(ui, |ui| {
                            for (option, key) in options {
                                let on = *option == current;
                                if ui.selectable_label(on, texts.get(key)).clicked() {
                                    *value = (*option).into();
                                }
                            }
                        })
                        .response
                        .labelled_by(label.id);
                }
                Kind::Text => {
                    let label = ui.label(texts.get(one.label));
                    let mut text = value.as_str().unwrap_or_default().to_owned();
                    field(ui, &mut text, 340.0, first).labelled_by(label.id);
                    *value = text.into();
                }
                Kind::Number { .. } => {
                    let label = ui.label(texts.get(one.label));
                    let typed = self.typed.entry(one.name).or_insert(Value::Null);
                    let mut text = typed.as_str().unwrap_or_default().to_owned();
                    field(ui, &mut text, 120.0, first).labelled_by(label.id);
                    *typed = text.into();
                }
                Kind::Lines | Kind::Password => {
                    let label = ui.label(texts.get(one.label));
                    let mut text = value.as_str().unwrap_or_default().to_owned();
                    let edit = match one.kind {
                        Kind::Lines => egui::TextEdit::multiline(&mut text),
                        _ => egui::TextEdit::singleline(&mut text).password(true),
                    };
                    let response = ui.add(edit.desired_width(340.0));
                    if first {
                        response.request_focus();
                    }
                    response.labelled_by(label.id);
                    *value = text.into();
                }
            }
            ui.add_space(4.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_with_comma_and_point() {
        assert_eq!(number(" 1,5 "), Some(1.5));
        assert_eq!(number("2.25"), Some(2.25));
        assert_eq!(number("x"), None);
    }
}
