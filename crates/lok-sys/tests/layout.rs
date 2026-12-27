// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The bindings must match the header: table order and enum values.

use lok_sys::{
    DocumentClass, OfficeClass, callback, graphic_selection, key_event, mouse_event, text_input,
    window_action,
};

const HEADER: &str = include_str!("../include/LibreOfficeKit/LibreOfficeKit.h");

fn header_fields(struct_name: &str) -> Vec<String> {
    let start = format!("struct {struct_name}\n{{");
    let body = HEADER.split_once(&start).expect("struct in header").1;
    let body = body.split_once("\n};").expect("end of struct").0;

    let code: String = body
        .lines()
        .map(str::trim)
        .filter(|l| !l.starts_with('/') && !l.starts_with('*') && !l.starts_with('#'))
        .collect::<Vec<_>>()
        .join(" ");

    // One member per statement; the first "(*name)" is the member itself,
    // later ones are function-pointer parameters.
    code.split(';')
        .filter_map(|statement| statement.split_once("(*"))
        .map(|(_, rest)| {
            rest.split_once(')')
                .expect("closing paren")
                .0
                .trim()
                .to_owned()
        })
        .collect()
}

#[test]
fn office_table_matches_header() {
    assert_eq!(
        header_fields("LibreOfficeKitClassStruct"),
        OfficeClass::FIELDS
    );
}

#[test]
fn document_table_matches_header() {
    assert_eq!(
        header_fields("LibreOfficeKitDocumentClassStruct"),
        DocumentClass::FIELDS
    );
}

const ENUMS: &str = include_str!("../include/LibreOfficeKit/LibreOfficeKitEnums.h");

/// Names and values of a C enum, following C's numbering rules.
fn header_enum(name: &str) -> Vec<(String, i32)> {
    let mut code = String::new();
    let mut rest = ENUMS;
    while let Some((before, comment)) = rest.split_once("/*") {
        code.push_str(before);
        rest = comment.split_once("*/").expect("end of comment").1;
    }
    code.push_str(rest);
    let code: String = code
        .lines()
        .map(|l| l.split_once("//").map_or(l, |(before, _)| before))
        .filter(|l| !l.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join(" ");

    let end = code.find(&format!("{name};")).expect("enum in header");
    let body = &code[..end];
    let body = body.rsplit_once('{').expect("enum body").1;
    let body = body.split_once('}').expect("end of enum body").0;

    let mut next = 0;
    body.split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(|item| {
            let (name, value) = match item.split_once('=') {
                Some((name, value)) => (name.trim(), value.trim().parse().expect("number")),
                None => (item, next),
            };
            next = value + 1;
            (name.to_owned(), value)
        })
        .collect()
}

#[test]
fn enum_values_match_header() {
    for (name, values) in [
        (callback::C_ENUM, callback::VALUES),
        (key_event::C_ENUM, key_event::VALUES),
        (mouse_event::C_ENUM, mouse_event::VALUES),
        (text_input::C_ENUM, text_input::VALUES),
        (window_action::C_ENUM, window_action::VALUES),
        (graphic_selection::C_ENUM, graphic_selection::VALUES),
    ] {
        let header = header_enum(name);
        for &(constant, value) in values {
            assert!(
                header.contains(&(constant.to_owned(), value)),
                "{constant} = {value}"
            );
        }
    }
}
