// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! The ribbon: tabs and groups that shrink and collapse when space runs out.

use std::collections::HashMap;
use std::path::PathBuf;

use eframe::egui::{
    self, Color32, FontId, Rect, Response, RichText, Sense, Stroke, StrokeKind, Ui, Vec2,
    WidgetInfo, vec2,
};
use protocol::DocKind;

use crate::commands::{self, Cmd, Command, Run, SIZES};
use crate::i18n::Texts;
use crate::icons;
use crate::keytips::{Act, Level, Tips};
use crate::state::{Formatting, SlideInfo};

/// Three rows of small buttons, as in Word.
/// Three rows of small buttons; every group is this high, as in PowerPoint.
const GROUP_HEIGHT: f32 = 66.0;
/// The lower, menu half of a split button.
const ARROW_HEIGHT: f32 = 16.0;
const ROW_HEIGHT: f32 = 22.0;
pub const ACCENT: Color32 = Color32::from_rgb(0, 95, 184);
pub const ACCENT_ON_DARK: Color32 = Color32::from_rgb(105, 180, 255);
/// Name, colour as LibreOffice counts it.
pub const COLORS: [i32; 16] = [
    0x000000, 0x595959, 0xa6a6a6, 0xffffff, 0xc00000, 0xff0000, 0xffc000, 0xffff00, 0x92d050,
    0x00b050, 0x00b0f0, 0x0070c0, 0x002060, 0x7030a0, 0x2f5496, 0x833c0b,
];
/// Largest table the grid offers.
const GRID: (u32, u32) = (10, 8);
/// Style tiles when there is room.
const TILES: usize = 7;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Home,
    Insert,
    Design,
    Layout,
    References,
    Review,
    View,
    TableDesign,
    Table,
    Picture,
    SlideHome,
    SlideInsert,
    SlideDesign,
    Transitions,
    Animations,
    SlideShow,
    SlideReview,
    SlideView,
    ShapeFormat,
    PictureFormat,
    SlideMaster,
}

impl Tab {
    fn key(self) -> &'static str {
        match self {
            Tab::Home => "tab-home",
            Tab::Insert => "tab-insert",
            Tab::Design => "tab-design",
            Tab::Layout => "tab-layout",
            Tab::References => "tab-references",
            Tab::Review => "tab-review",
            Tab::View => "tab-view",
            Tab::TableDesign => "tab-table-design",
            Tab::Table => "tab-table",
            Tab::Picture => "tab-picture",
            Tab::SlideHome => "tab-home",
            Tab::SlideInsert => "tab-insert",
            Tab::SlideDesign => "tab-slide-design",
            Tab::Transitions => "tab-transitions",
            Tab::Animations => "tab-animations",
            Tab::SlideShow => "tab-slide-show",
            Tab::SlideReview => "tab-review",
            Tab::SlideView => "tab-view",
            Tab::ShapeFormat => "tab-shape-format",
            Tab::PictureFormat => "tab-picture-format",
            Tab::SlideMaster => "tab-slide-master",
        }
    }
}

/// How a button looks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Look {
    /// A large icon over the name.
    Big,
    /// A small icon before the name.
    Small,
    /// The icon alone.
    Icon,
}

/// A colour button: what it shows and what it sends.
struct Paint {
    /// Its name and icon.
    key: &'static str,
    /// The state with the colour at the cursor, if LibreOffice reports one.
    state: &'static str,
    command: &'static str,
    argument: &'static str,
    none: &'static str,
    /// Command and argument that clear the style instead of sending colour -1.
    clear: Option<(&'static str, &'static str)>,
}

const FONT_COLOR: Paint = Paint {
    key: "font-color",
    state: "Color",
    command: ".uno:Color",
    argument: "Color.Color",
    none: "color-automatic",
    clear: None,
};
const HIGHLIGHT: Paint = Paint {
    key: "highlight",
    state: "CharBackColor",
    command: ".uno:CharBackColor",
    argument: "CharBackColor.Color",
    none: "color-none",
    clear: None,
};
const SHADING: Paint = Paint {
    key: "shading",
    state: "",
    command: "libregui:shading",
    argument: "Color",
    none: "color-none",
    clear: None,
};
const PAGE_COLOR: Paint = Paint {
    key: "page-color",
    state: "",
    command: "libregui:pagecolor",
    argument: "Color",
    none: "color-none",
    clear: None,
};
const CELL_SHADING: Paint = Paint {
    key: "cell-shading",
    state: "",
    command: "libregui:cellshading",
    argument: "Color",
    none: "color-none",
    clear: None,
};

const FILL: Paint = Paint {
    key: "object-fill",
    state: "FillColor",
    command: ".uno:FillColor",
    argument: "FillColor",
    none: "color-none",
    clear: Some((".uno:FillStyle", "FillStyle")),
};
const OUTLINE: Paint = Paint {
    key: "object-outline",
    state: "XLineColor",
    command: ".uno:XLineColor",
    argument: "XLineColor",
    none: "color-none",
    clear: Some((".uno:XLineStyle", "XLineStyle")),
};
const SLIDE_BACKGROUND: Paint = Paint {
    key: "slide-background",
    state: "",
    command: "libregui:slide-background",
    argument: "Color",
    none: "color-none",
    clear: None,
};

pub(crate) const LAYOUTS: &[&str] = &[
    "layout-title",
    "layout-content",
    "layout-two",
    "layout-title-only",
    "layout-blank",
    "layout-center",
    "layout-one-two",
    "layout-two-one",
    "layout-over",
    "layout-four",
    "layout-six",
];

/// The placeholders draw the same catalog for applying a layout and for
/// inserting a slide. Coordinates are x, y, width and height in slide fractions.
#[derive(Clone, Copy)]
struct LayoutPreview {
    id: &'static str,
    insert_id: &'static str,
    number: i32,
    boxes: &'static [[f32; 4]],
}

const LAYOUT_PREVIEWS: &[LayoutPreview] = &[
    LayoutPreview {
        id: "layout-title",
        insert_id: "slide-new-layout-title",
        number: 0,
        boxes: &[[0.07, 0.27, 0.86, 0.18], [0.17, 0.52, 0.66, 0.16]],
    },
    LayoutPreview {
        id: "layout-content",
        insert_id: "slide-new-layout-content",
        number: 1,
        boxes: &[[0.07, 0.05, 0.86, 0.19], [0.07, 0.27, 0.86, 0.63]],
    },
    LayoutPreview {
        id: "layout-two",
        insert_id: "slide-new-layout-two",
        number: 3,
        boxes: &[
            [0.07, 0.05, 0.86, 0.19],
            [0.07, 0.27, 0.41, 0.63],
            [0.52, 0.27, 0.41, 0.63],
        ],
    },
    LayoutPreview {
        id: "layout-title-only",
        insert_id: "slide-new-layout-title-only",
        number: 19,
        boxes: &[[0.07, 0.05, 0.86, 0.19]],
    },
    LayoutPreview {
        id: "layout-blank",
        insert_id: "slide-new-layout-blank",
        number: 20,
        boxes: &[],
    },
    LayoutPreview {
        id: "layout-center",
        insert_id: "slide-new-layout-center",
        number: 32,
        boxes: &[[0.15, 0.35, 0.70, 0.30]],
    },
    LayoutPreview {
        id: "layout-one-two",
        insert_id: "slide-new-layout-one-two",
        number: 12,
        boxes: &[
            [0.07, 0.05, 0.86, 0.19],
            [0.07, 0.27, 0.41, 0.63],
            [0.52, 0.27, 0.41, 0.30],
            [0.52, 0.60, 0.41, 0.30],
        ],
    },
    LayoutPreview {
        id: "layout-two-one",
        insert_id: "slide-new-layout-two-one",
        number: 15,
        boxes: &[
            [0.07, 0.05, 0.86, 0.19],
            [0.07, 0.27, 0.41, 0.30],
            [0.07, 0.60, 0.41, 0.30],
            [0.52, 0.27, 0.41, 0.63],
        ],
    },
    LayoutPreview {
        id: "layout-over",
        insert_id: "slide-new-layout-over",
        number: 14,
        boxes: &[
            [0.07, 0.05, 0.86, 0.19],
            [0.07, 0.27, 0.86, 0.30],
            [0.07, 0.60, 0.86, 0.30],
        ],
    },
    LayoutPreview {
        id: "layout-four",
        insert_id: "slide-new-layout-four",
        number: 18,
        boxes: &[
            [0.07, 0.05, 0.86, 0.19],
            [0.07, 0.27, 0.41, 0.30],
            [0.52, 0.27, 0.41, 0.30],
            [0.07, 0.60, 0.41, 0.30],
            [0.52, 0.60, 0.41, 0.30],
        ],
    },
    LayoutPreview {
        id: "layout-six",
        insert_id: "slide-new-layout-six",
        number: 34,
        boxes: &[
            [0.07, 0.05, 0.86, 0.19],
            [0.07, 0.27, 0.27, 0.30],
            [0.365, 0.27, 0.27, 0.30],
            [0.66, 0.27, 0.27, 0.30],
            [0.07, 0.60, 0.27, 0.30],
            [0.365, 0.60, 0.27, 0.30],
            [0.66, 0.60, 0.27, 0.30],
        ],
    },
];

const SHAPES: &[&str] = &[
    "shape-rectangle",
    "shape-round-rectangle",
    "shape-quadrat",
    "shape-round-quadrat",
    "shape-ellipse",
    "shape-circle",
    "shape-isosceles-triangle",
    "shape-right-triangle",
    "shape-trapezoid",
    "shape-diamond",
    "shape-parallelogram",
    "shape-pentagon",
    "shape-hexagon",
    "shape-octagon",
    "shape-cross",
    "shape-ring",
    "shape-block-arc",
    "shape-circle-pie",
    "shape-can",
    "shape-cube",
    "shape-paper",
    "shape-frame",
    "shape-right-arrow",
    "shape-left-arrow",
    "shape-up-arrow",
    "shape-down-arrow",
    "shape-left-right-arrow",
    "shape-up-down-arrow",
    "shape-quad-arrow",
    "shape-chevron",
    "shape-pentagon-right",
    "shape-striped-right-arrow",
    "shape-notched-right-arrow",
    "shape-circular-arrow",
    "shape-smiley",
    "shape-sun",
    "shape-moon",
    "shape-lightning",
    "shape-heart",
    "shape-flower",
    "shape-cloud",
    "shape-forbidden",
    "shape-puzzle",
    "shape-left-bracket",
    "shape-right-bracket",
    "shape-left-brace",
    "shape-right-brace",
    "shape-flowchart-process",
    "shape-flowchart-decision",
    "shape-flowchart-data",
    "shape-flowchart-document",
    "shape-flowchart-terminator",
    "shape-flowchart-preparation",
    "shape-flowchart-manual-input",
    "shape-flowchart-connector",
    "shape-star4",
    "shape-star5",
    "shape-star6",
    "shape-star8",
    "shape-star12",
    "shape-star24",
    "shape-bang",
    "shape-vertical-scroll",
    "shape-horizontal-scroll",
    "shape-signet",
    "shape-rectangular-callout",
    "shape-round-rectangular-callout",
    "shape-round-callout",
    "shape-cloud-callout",
];
/// Localized heading and half-open range in [`SHAPES`].
const SHAPE_GROUPS: &[(&str, usize, usize)] = &[
    ("shape-group-rectangles", 0, 4),
    ("shape-group-basic", 4, 22),
    ("shape-group-arrows", 22, 34),
    ("shape-group-symbols", 34, 47),
    ("shape-group-flowchart", 47, 55),
    ("shape-group-stars", 55, 65),
    ("shape-group-callouts", 65, 69),
];
const ARRANGE: &[&str] = &[
    "object-front",
    "object-back",
    "object-forward",
    "object-backward",
    "object-group",
    "object-ungroup",
    "object-regroup",
    "selection-pane",
    "align-object-left",
    "align-object-center",
    "align-object-right",
    "align-object-top",
    "align-object-middle",
    "align-object-bottom",
    "spread-across",
    "spread-down",
    "rotate-left",
    "rotate-right",
    "flip-horizontal",
    "flip-vertical",
];
const TRANSITIONS: &[&str] = &[
    "transition-none",
    "transition-fade",
    "transition-black",
    "transition-push",
    "transition-push-up",
    "transition-wipe",
    "transition-cut",
    "transition-split",
    "transition-uncover",
    "transition-cover",
    "transition-dissolve",
    "transition-checkerboard",
    "transition-random-bars",
    "transition-blinds",
    "transition-clock",
    "transition-shape",
    "transition-box",
    "transition-comb",
];

/// One control of a group.
#[derive(Clone, Copy)]
enum Item {
    /// A command.
    C(Look, &'static str),
    /// A menu of commands, named and pictured by the first word.
    M(Look, &'static str, &'static [&'static str]),
    /// New Slide with a separate layout-catalog arrow.
    NewSlide,
    Color(Look, &'static Paint),
    FontName,
    FontSize,
    Gallery,
    Table,
}

/// Columns of rows of controls.
type Columns = &'static [&'static [&'static [Item]]];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Group {
    Clipboard,
    Font,
    Paragraph,
    Styles,
    Editing,
    Pages,
    Tables,
    Pictures,
    Illustrations,
    SlideIllustrations,
    Links,
    Comments,
    HeaderFooter,
    Text,
    Symbols,
    SlideSymbols,
    DocumentSpacing,
    PageBackground,
    PageSetup,
    IndentSpacing,
    Arrange,
    Contents,
    Footnotes,
    Captions,
    Index,
    Proofing,
    Commenting,
    Tracking,
    Changes,
    Compare,
    Zoom,
    Show,
    Window,
    TableStyles,
    TableBorders,
    Select,
    Delete,
    RowsColumns,
    Merge,
    CellSize,
    Alignment,
    Data,
    Wrap,
    Slides,
    SlideFont,
    SlideParagraph,
    Drawing,
    ShapeInsert,
    SlideSize,
    FormStyles,
    ObjectSize,
    SlideArrange,
    SlideReview,
    SlideViews,
    SlideShow,
    SlideText,
    TransitionCatalog,
    TransitionTiming,
    Animation,
    AnimationTiming,
    Master,
    SlideTableRows,
    SlideTableCells,
    SlideClipboard,
    SlideNew,
    SlideShowSetup,
    SlideMasterViews,
    SlideShowHide,
    SlideZoom,
}

use Item::{C, Color, FontName, FontSize, Gallery, M, NewSlide, Table};
use Look::{Big, Icon, Small};

impl Group {
    fn key(self) -> &'static str {
        match self {
            Group::Clipboard => "group-clipboard",
            Group::Font => "group-font",
            Group::Paragraph => "group-paragraph",
            Group::Styles => "group-styles",
            Group::Editing => "group-editing",
            Group::Pages => "group-pages",
            Group::Tables => "group-tables",
            Group::Pictures => "group-pictures",
            Group::Illustrations | Group::SlideIllustrations => "group-illustrations",
            Group::Links => "group-links",
            Group::Comments | Group::Commenting => "group-comments",
            Group::HeaderFooter => "group-header-footer",
            Group::Text => "group-text",
            Group::Symbols | Group::SlideSymbols => "group-symbols",
            Group::DocumentSpacing => "group-document-spacing",
            Group::PageBackground => "group-page-background",
            Group::PageSetup => "group-page-setup",
            Group::IndentSpacing => "group-indent-spacing",
            Group::Arrange => "group-arrange",
            Group::Contents => "group-contents",
            Group::Footnotes => "group-footnotes",
            Group::Captions => "group-captions",
            Group::Index => "group-index",
            Group::Proofing => "group-proofing",
            Group::Tracking => "group-tracking",
            Group::Changes => "group-changes",
            Group::Compare => "group-compare",
            Group::Zoom => "group-zoom",
            Group::Show => "group-show",
            Group::Window => "group-window",
            Group::TableStyles => "group-table-styles",
            Group::TableBorders => "group-table-borders",
            Group::Select => "group-select",
            Group::Delete => "group-delete",
            Group::RowsColumns => "group-rows-columns",
            Group::Merge => "group-merge",
            Group::CellSize => "group-cell-size",
            Group::Alignment => "group-alignment",
            Group::Data => "group-data",
            Group::Wrap => "group-wrap",
            Group::Slides => "group-slides",
            Group::SlideFont => "group-font",
            Group::SlideParagraph => "group-paragraph",
            Group::Drawing => "group-drawing",
            Group::ShapeInsert => "group-shape-insert",
            Group::SlideSize => "group-customize",
            Group::FormStyles => "group-shape-styles",
            Group::ObjectSize => "group-size",
            Group::SlideArrange => "group-arrange",
            Group::SlideReview => "group-review",
            Group::SlideViews => "group-views",
            Group::SlideShow => "group-start-show",
            Group::SlideShowSetup => "group-setup",
            Group::SlideClipboard => "group-clipboard",
            Group::SlideNew => "group-slides",
            Group::SlideMasterViews => "group-master-views",
            Group::SlideShowHide => "group-show",
            Group::SlideZoom => "group-zoom",
            Group::SlideText => "group-text",
            Group::TransitionCatalog => "group-transition",
            Group::TransitionTiming => "group-timing",
            Group::Animation => "group-animation",
            Group::AnimationTiming => "group-timing",
            Group::Master => "group-master",
            Group::SlideTableRows => "group-rows-columns",
            Group::SlideTableCells => "group-select",
        }
    }

    /// The dialog behind the small arrow.
    fn launcher(self) -> Option<&'static str> {
        match self {
            Group::Font => Some("font-dialog"),
            Group::Paragraph | Group::IndentSpacing => Some("paragraph-dialog"),
            _ => None,
        }
    }

    /// What Word's group holds, in its order.
    fn columns(self) -> Columns {
        match self {
            Group::Clipboard => &[
                &[&[C(Big, "paste")]],
                &[
                    &[C(Small, "cut")],
                    &[C(Small, "copy")],
                    &[
                        C(Icon, "paste-plain"),
                        C(Icon, "paste-contents"),
                        C(Icon, "format-painter"),
                    ],
                ],
            ],
            Group::Font => &[&[
                &[
                    FontName,
                    FontSize,
                    C(Icon, "grow"),
                    C(Icon, "shrink"),
                    M(
                        Icon,
                        "change-case",
                        &[
                            "case-sentence",
                            "case-lower",
                            "case-upper",
                            "case-title",
                            "case-toggle",
                        ],
                    ),
                    C(Icon, "clear-format"),
                ],
                &[
                    C(Icon, "bold"),
                    C(Icon, "italic"),
                    C(Icon, "underline"),
                    C(Icon, "strikeout"),
                    C(Icon, "subscript"),
                    C(Icon, "superscript"),
                    M(Icon, "text-effects", &["text-shadow", "text-outline"]),
                    Color(Icon, &HIGHLIGHT),
                    Color(Icon, &FONT_COLOR),
                ],
            ]],
            Group::Paragraph => &[&[
                &[
                    C(Icon, "bullets"),
                    C(Icon, "numbering"),
                    M(
                        Icon,
                        "multilevel",
                        &[
                            "list-numbers",
                            "list-letters",
                            "list-roman",
                            "list-symbols",
                            "list-none",
                        ],
                    ),
                    C(Icon, "outdent"),
                    C(Icon, "indent"),
                    M(Icon, "sort", &["sort-ascending", "sort-descending"]),
                    C(Icon, "formatting-marks"),
                ],
                &[
                    C(Icon, "align-left"),
                    C(Icon, "align-center"),
                    C(Icon, "align-right"),
                    C(Icon, "align-justify"),
                    M(
                        Icon,
                        "line-spacing",
                        &[
                            "line-single",
                            "line-115",
                            "line-15",
                            "line-double",
                            "space-before-toggle",
                            "space-after-toggle",
                            "paragraph-dialog",
                        ],
                    ),
                    Color(Icon, &SHADING),
                    M(
                        Icon,
                        "borders",
                        &[
                            "border-bottom",
                            "border-top",
                            "border-left",
                            "border-right",
                            "border-all",
                            "border-none",
                        ],
                    ),
                ],
            ]],
            Group::Styles => &[&[&[Gallery]]],
            Group::Editing => &[&[
                &[C(Small, "find")],
                &[C(Small, "replace")],
                &[M(Small, "select-menu", &["select-all", "goto"])],
            ]],
            Group::Pages => &[&[&[C(Big, "blank-page")]], &[&[C(Big, "page-break")]]],
            Group::Tables => &[&[&[Table]]],
            Group::Pictures => &[&[&[C(Big, "picture")]]],
            Group::Illustrations => &[
                &[&[C(Big, "picture")]],
                &[&[M(
                    Big,
                    "shapes",
                    &["shape-rectangle", "shape-ellipse", "shape-line"],
                )]],
            ],
            Group::SlideIllustrations => &[&[&[M(Big, "shapes", SHAPES)]], &[&[C(Big, "chart")]]],
            Group::Links => &[&[&[C(Big, "link")]], &[&[C(Big, "bookmark")]]],
            Group::Comments => &[&[&[C(Big, "comment")]]],
            Group::HeaderFooter => &[
                &[&[C(Big, "header")]],
                &[&[C(Big, "footer")]],
                &[&[M(
                    Big,
                    "page-number",
                    &["page-number-top", "page-number-bottom"],
                )]],
            ],
            Group::Text => &[
                &[&[C(Big, "text-box")]],
                &[
                    &[M(
                        Small,
                        "date-time-menu",
                        &["date-short", "date-field", "time-field"],
                    )],
                    &[C(Small, "drop-cap")],
                ],
            ],
            Group::Symbols => &[&[&[C(Big, "symbol")]]],
            Group::SlideSymbols => &[&[&[C(Big, "formula")]], &[&[C(Big, "symbol")]]],
            Group::DocumentSpacing => &[&[&[M(
                Big,
                "paragraph-spacing",
                &[
                    "docspacing-none",
                    "docspacing-compact",
                    "docspacing-normal",
                    "docspacing-open",
                ],
            )]]],
            Group::PageBackground => &[
                &[&[M(Big, "watermark", &["watermark", "watermark-remove"])]],
                &[&[Color(Big, &PAGE_COLOR)]],
                &[&[M(
                    Big,
                    "page-border-box",
                    &["page-border-box", "page-border-none"],
                )]],
            ],
            Group::PageSetup => &[
                &[&[M(
                    Big,
                    "margins",
                    &[
                        "margins-normal",
                        "margins-narrow",
                        "margins-moderate",
                        "margins-wide",
                        "margins-custom",
                    ],
                )]],
                &[&[M(Big, "orientation", &["portrait", "landscape"])]],
                &[&[M(
                    Big,
                    "paper",
                    &[
                        "paper-a4",
                        "paper-a5",
                        "paper-letter",
                        "paper-legal",
                        "paper-more",
                    ],
                )]],
                &[&[M(Big, "columns", &["columns-1", "columns-2", "columns-3"])]],
                &[
                    &[M(
                        Small,
                        "breaks",
                        &["page-break", "column-break", "line-break"],
                    )],
                    &[M(
                        Small,
                        "line-numbers",
                        &["linenumbers-on", "linenumbers-off"],
                    )],
                    &[M(
                        Small,
                        "hyphenation",
                        &["hyphenation-on", "hyphenation-off"],
                    )],
                ],
            ],
            Group::IndentSpacing => &[
                &[&[C(Small, "indent")], &[C(Small, "outdent")]],
                &[
                    &[C(Small, "space-before-toggle")],
                    &[C(Small, "space-after-toggle")],
                ],
            ],
            Group::Arrange => &[
                &[&[M(
                    Big,
                    "group-wrap",
                    &["wrap-top-bottom", "wrap-square", "wrap-behind"],
                )]],
                &[&[M(
                    Big,
                    "align-objects",
                    &["object-left", "object-center", "object-right"],
                )]],
                &[&[C(Small, "bring-front")], &[C(Small, "send-back")]],
            ],
            Group::Contents => &[&[&[C(Big, "contents")]], &[&[C(Small, "update-index")]]],
            Group::Footnotes => &[
                &[&[C(Big, "footnote")]],
                &[&[C(Small, "endnote")], &[C(Small, "next-footnote")]],
            ],
            Group::Captions => &[&[&[C(Big, "caption")]], &[&[C(Small, "figure-index")]]],
            Group::Index => &[&[&[C(Big, "index-mark")]], &[&[C(Small, "index-insert")]]],
            Group::Proofing => &[
                &[&[C(Big, "spelling")]],
                &[&[C(Big, "word-count")]],
                &[&[C(Big, "language")]],
            ],
            Group::Commenting => &[
                &[&[C(Big, "comment")]],
                &[
                    &[C(Small, "previous-comment")],
                    &[C(Small, "next-comment")],
                    &[C(Small, "delete-comments")],
                ],
                &[&[C(Small, "show-comments")], &[C(Small, "author")]],
            ],
            Group::Tracking => &[
                &[&[C(Big, "track-changes")]],
                &[&[C(Small, "show-changes")]],
            ],
            Group::Changes => &[
                &[&[C(Small, "accept")], &[C(Small, "reject")]],
                &[&[C(Small, "previous-change")], &[C(Small, "next-change")]],
                &[&[C(Small, "accept-all")], &[C(Small, "reject-all")]],
            ],
            Group::Compare => &[&[&[C(Big, "compare")]]],
            Group::Zoom => &[
                &[&[M(
                    Big,
                    "zoom-menu",
                    &[
                        "zoom-50", "zoom-100", "zoom-150", "zoom-200", "zoom-in", "zoom-out",
                    ],
                )]],
                &[&[C(Big, "zoom-100")]],
                &[&[C(Big, "one-page")]],
                &[&[C(Big, "fit-width")]],
            ],
            Group::Show => &[
                &[
                    &[C(Small, "ruler")],
                    &[C(Small, "formatting-marks")],
                    &[C(Small, "navigation")],
                    &[C(Small, "sidebar")],
                ],
                &[&[C(Small, "dark-mode")], &[C(Small, "toggle-ribbon")]],
            ],
            Group::Window => &[&[&[C(Big, "new-window")]]],
            Group::TableStyles => &[
                &[&[C(Big, "tablestyle-grid")]],
                &[&[C(Big, "tablestyle-academic")]],
                &[&[C(Big, "tablestyle-blue")]],
                &[&[C(Big, "tablestyle-elegant")]],
                &[&[C(Big, "tablestyle-financial")]],
            ],
            Group::TableBorders => &[
                &[&[Color(Big, &CELL_SHADING)]],
                &[&[M(
                    Big,
                    "borders",
                    &[
                        "table-borders-all",
                        "table-borders-outer",
                        "table-borders-none",
                    ],
                )]],
            ],
            Group::Select => &[&[&[M(
                Big,
                "select-menu",
                &["select-cell", "select-column", "select-row", "select-table"],
            )]]],
            Group::Delete => &[&[
                &[C(Small, "delete-rows")],
                &[C(Small, "delete-columns")],
                &[C(Small, "delete-table")],
            ]],
            Group::RowsColumns => &[
                &[&[C(Small, "rows-above")], &[C(Small, "rows-below")]],
                &[&[C(Small, "columns-left")], &[C(Small, "columns-right")]],
            ],
            Group::Merge => &[&[
                &[C(Small, "merge-cells")],
                &[C(Small, "split-cells")],
                &[C(Small, "split-table")],
            ]],
            Group::CellSize => &[&[
                &[C(Small, "autofit")],
                &[C(Small, "distribute-rows")],
                &[C(Small, "distribute-columns")],
            ]],
            Group::Alignment => &[&[
                &[
                    C(Icon, "cell-top"),
                    C(Icon, "cell-middle"),
                    C(Icon, "cell-bottom"),
                ],
                &[
                    C(Icon, "align-left"),
                    C(Icon, "align-center"),
                    C(Icon, "align-right"),
                ],
            ]],
            Group::Data => &[
                &[
                    &[C(Small, "sort-ascending")],
                    &[C(Small, "sort-descending")],
                    &[C(Small, "repeat-header")],
                ],
                &[&[C(Small, "table-to-text")], &[C(Small, "table-sum")]],
            ],
            Group::Wrap => &[
                &[&[C(Big, "wrap-top-bottom")]],
                &[&[C(Big, "wrap-square")]],
                &[&[C(Big, "wrap-behind")]],
            ],
            Group::Slides => &[
                &[&[NewSlide]],
                &[
                    &[M(Small, "slide-layout", LAYOUTS)],
                    &[C(Small, "slide-duplicate")],
                    &[C(Icon, "slide-hide"), C(Icon, "slide-delete")],
                ],
            ],
            Group::SlideFont => &[&[
                &[
                    FontName,
                    FontSize,
                    C(Icon, "grow"),
                    C(Icon, "shrink"),
                    C(Icon, "slide-clear-format"),
                ],
                &[
                    C(Icon, "bold"),
                    C(Icon, "italic"),
                    C(Icon, "underline"),
                    C(Icon, "slide-shadow"),
                    C(Icon, "strikeout"),
                    M(
                        Icon,
                        "change-case",
                        &[
                            "case-sentence",
                            "case-lower",
                            "case-upper",
                            "case-title",
                            "case-toggle",
                        ],
                    ),
                    Color(Icon, &HIGHLIGHT),
                    Color(Icon, &FONT_COLOR),
                ],
            ]],
            Group::SlideParagraph => &[&[
                &[
                    C(Icon, "bullets"),
                    C(Icon, "numbering"),
                    C(Icon, "level-up"),
                    C(Icon, "level-down"),
                    M(
                        Icon,
                        "line-spacing",
                        &["lines-one", "lines-half", "lines-two"],
                    ),
                ],
                &[
                    C(Icon, "align-left"),
                    C(Icon, "align-center"),
                    C(Icon, "align-right"),
                    C(Icon, "align-justify"),
                    M(
                        Icon,
                        "text-align-vertical",
                        &["text-top", "text-middle", "text-bottom"],
                    ),
                ],
            ]],
            Group::Drawing => &[
                &[&[M(Big, "shapes", SHAPES)]],
                &[&[M(Big, "arrange", ARRANGE)]],
                &[&[Color(Small, &FILL)], &[Color(Small, &OUTLINE)]],
            ],
            Group::ShapeInsert => &[
                &[&[M(Big, "shapes", SHAPES)]],
                &[&[C(Big, "text-box")]],
                &[&[M(Big, "shapes-merge", &["shapes-merge"])]],
            ],
            Group::SlideSize => &[
                &[&[M(
                    Big,
                    "slide-size",
                    &[
                        "slide-size-standard",
                        "slide-size-wide",
                        "slide-size-custom",
                    ],
                )]],
                &[&[Color(Big, &SLIDE_BACKGROUND)]],
                &[&[C(Big, "slide-background-all")]],
            ],
            Group::FormStyles => &[
                &[&[Color(Big, &FILL)]],
                &[&[Color(Big, &OUTLINE)]],
                &[
                    &[M(
                        Small,
                        "line-width",
                        &[
                            "line-quarter",
                            "line-half",
                            "line-three-quarter",
                            "line-one",
                            "line-one-half",
                            "line-two-quarter",
                            "line-three",
                            "line-four-half",
                            "line-six",
                        ],
                    )],
                    &[M(
                        Small,
                        "transparency",
                        &[
                            "transparency-0",
                            "transparency-15",
                            "transparency-30",
                            "transparency-50",
                            "transparency-65",
                            "transparency-80",
                            "transparency-95",
                        ],
                    )],
                    &[C(Small, "object-shadow")],
                ],
            ],
            Group::ObjectSize => &[&[&[C(Big, "object-size")]]],
            Group::SlideArrange => &[
                &[&[M(Big, "arrange", ARRANGE)]],
                &[
                    &[C(Small, "object-group")],
                    &[C(Small, "object-ungroup")],
                    &[C(Small, "object-regroup")],
                ],
                &[&[C(Big, "selection-pane")]],
            ],
            Group::SlideReview => &[
                &[&[C(Big, "spelling")]],
                &[&[C(Big, "comment")]],
                &[
                    &[C(Small, "show-comments")],
                    &[C(Small, "find")],
                    &[C(Small, "replace")],
                ],
            ],
            Group::SlideViews => &[
                &[&[C(Big, "view-normal")]],
                &[&[C(Big, "view-outline")]],
                &[&[C(Big, "view-sorter")]],
                &[&[C(Big, "view-notes-page")]],
            ],
            Group::SlideShow => &[
                &[&[C(Big, "show-start")]],
                &[&[C(Big, "show-here")]],
                &[&[C(Big, "show-presenter")]],
            ],
            Group::SlideShowSetup => &[&[&[C(Big, "slide-hide")]]],
            Group::SlideClipboard => &[
                &[&[C(Big, "paste")]],
                &[
                    &[C(Icon, "cut"), C(Icon, "paste-plain")],
                    &[C(Icon, "copy"), C(Icon, "paste-contents")],
                    &[C(Icon, "format-painter")],
                ],
            ],
            Group::SlideNew => &[&[&[NewSlide]]],
            Group::SlideMasterViews => &[&[&[C(Big, "view-master")]]],
            Group::SlideShowHide => &[
                &[
                    &[C(Small, "grid-visible")],
                    &[C(Small, "guides-visible")],
                    &[C(Small, "sidebar")],
                ],
                &[&[C(Big, "view-notes")]],
            ],
            Group::SlideZoom => &[
                &[&[M(
                    Big,
                    "zoom-menu",
                    &[
                        "zoom-50", "zoom-100", "zoom-150", "zoom-200", "zoom-in", "zoom-out",
                    ],
                )]],
                &[&[C(Big, "fit-slide")]],
            ],
            Group::SlideText => &[&[&[C(Big, "text-box")]], &[&[C(Big, "slide-footer")]]],
            Group::TransitionCatalog => &[
                &[&[C(Big, "transition-none")]],
                &[&[C(Big, "transition-fade")]],
                &[&[C(Big, "transition-push")]],
                &[&[C(Big, "transition-wipe")]],
                &[&[C(Big, "transition-split")]],
                &[&[C(Big, "transition-cut")]],
                &[&[M(Big, "transition", TRANSITIONS)]],
            ],
            Group::TransitionTiming => &[
                &[&[C(Big, "transition-timing")]],
                &[&[C(Big, "transition-all")]],
            ],
            Group::Animation => &[
                &[&[C(Big, "animation-none")]],
                &[&[C(Big, "animation-appear")]],
                &[&[C(Big, "animation-fade")]],
                &[&[C(Big, "animation-wipe")]],
                &[&[C(Big, "animation-pane")]],
                &[
                    &[C(Small, "animation-earlier")],
                    &[C(Small, "animation-later")],
                ],
            ],
            Group::AnimationTiming => &[&[&[C(Big, "animation-timing")]]],
            Group::Master => &[&[&[C(Big, "master-close")]]],
            Group::SlideTableRows => &[
                &[&[C(Small, "rows-above")], &[C(Small, "rows-below")]],
                &[&[C(Small, "columns-left")], &[C(Small, "columns-right")]],
                &[
                    &[C(Small, "delete-rows")],
                    &[C(Small, "delete-columns")],
                    &[C(Small, "delete-table")],
                ],
            ],
            Group::SlideTableCells => &[
                &[
                    &[C(Small, "select-row")],
                    &[C(Small, "merge-cells")],
                    &[C(Small, "distribute-columns")],
                ],
                &[
                    &[
                        C(Icon, "cell-top"),
                        C(Icon, "cell-middle"),
                        C(Icon, "cell-bottom"),
                    ],
                    &[Color(Small, &FILL)],
                ],
            ],
        }
    }
}

fn groups(tab: Tab, kind: DocKind) -> &'static [Group] {
    use Group as G;
    if tab == Tab::Table && kind == DocKind::Slides {
        return &[G::SlideTableRows, G::SlideTableCells];
    }
    match tab {
        Tab::Home => &[G::Clipboard, G::Font, G::Paragraph, G::Styles, G::Editing],
        Tab::Insert => &[
            G::Pages,
            G::Tables,
            G::Illustrations,
            G::Links,
            G::Comments,
            G::HeaderFooter,
            G::Text,
            G::Symbols,
        ],
        Tab::Design => &[G::DocumentSpacing, G::PageBackground],
        Tab::Layout => &[G::PageSetup, G::IndentSpacing, G::Arrange],
        Tab::References => &[G::Contents, G::Footnotes, G::Captions, G::Index],
        Tab::Review => &[
            G::Proofing,
            G::Commenting,
            G::Tracking,
            G::Changes,
            G::Compare,
        ],
        Tab::View => &[G::Zoom, G::Show, G::Window],
        Tab::TableDesign => &[G::TableStyles, G::TableBorders],
        Tab::Table => &[
            G::Select,
            G::Delete,
            G::RowsColumns,
            G::Merge,
            G::CellSize,
            G::Alignment,
            G::Data,
        ],
        Tab::Picture => &[G::Wrap, G::Arrange],
        Tab::SlideHome => &[
            G::SlideClipboard,
            G::Slides,
            G::SlideFont,
            G::SlideParagraph,
            G::Drawing,
            G::Editing,
        ],
        Tab::SlideInsert => &[
            G::SlideNew,
            G::Tables,
            G::Pictures,
            G::SlideIllustrations,
            G::Links,
            G::Comments,
            G::SlideText,
            G::SlideSymbols,
        ],
        Tab::SlideDesign => &[G::SlideSize],
        Tab::Transitions => &[G::TransitionCatalog, G::TransitionTiming],
        Tab::Animations => &[G::Animation, G::AnimationTiming],
        Tab::SlideShow => &[G::SlideShow, G::SlideShowSetup],
        Tab::SlideReview => &[G::SlideReview],
        Tab::SlideView => &[
            G::SlideViews,
            G::SlideMasterViews,
            G::SlideShowHide,
            G::SlideZoom,
            G::Window,
        ],
        Tab::ShapeFormat => &[
            G::ShapeInsert,
            G::FormStyles,
            G::SlideArrange,
            G::ObjectSize,
        ],
        Tab::PictureFormat => &[G::FormStyles, G::SlideArrange, G::ObjectSize],
        Tab::SlideMaster => &[
            G::Master,
            G::SlideFont,
            G::SlideParagraph,
            G::Drawing,
            G::SlideSize,
        ],
    }
}

/// What the sidebar shows as properties of the selection.
fn property_groups(format: &Formatting, kind: DocKind) -> &'static [Group] {
    use Group as G;
    match kind {
        DocKind::Text if format.at_image() => &[G::Wrap, G::Arrange],
        DocKind::Text if format.in_table() => {
            &[G::Font, G::Paragraph, G::Alignment, G::TableBorders]
        }
        DocKind::Text => &[G::Font, G::Paragraph, G::PageSetup],
        DocKind::Slides => match format.context.as_str() {
            "Draw" | "Graphic" | "MultiObject" => &[G::ObjectSize, G::SlideArrange, G::FormStyles],
            "DrawText" => &[G::SlideFont, G::SlideParagraph, G::ObjectSize],
            "Table" => &[G::SlideFont, G::SlideParagraph, G::SlideTableCells],
            _ => &[G::Slides, G::SlideSize],
        },
    }
}

/// One step of shrinking. Steps apply in order until the ribbon fits.
#[derive(Clone, Copy)]
enum Step {
    Tiles(usize),
    Collapse(Group),
}

fn steps(tab: Tab, kind: DocKind) -> Vec<Step> {
    use Group as G;
    use Step::{Collapse, Tiles};
    if tab == Tab::Home {
        return vec![
            Tiles(4),
            Tiles(2),
            Collapse(G::Editing),
            Collapse(G::Paragraph),
            Collapse(G::Font),
            Collapse(G::Styles),
            Collapse(G::Clipboard),
        ];
    }
    // From the right; a single button is as narrow open as collapsed.
    groups(tab, kind)
        .iter()
        .rev()
        .filter(|group| group.columns().len() > 1 || group.columns()[0].len() > 1)
        .map(|&group| Collapse(group))
        .collect()
}

/// How a group is shown: the number of gallery tiles, or collapsed.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Shape {
    Open(usize),
    Collapsed,
}

fn shapes(tab: Tab, taken: usize, kind: DocKind) -> Vec<(Group, Shape)> {
    let all = steps(tab, kind);
    let taken = &all[..taken.min(all.len())];
    groups(tab, kind)
        .iter()
        .map(|&group| {
            let mut shape = Shape::Open(if group == Group::Styles { TILES } else { 0 });
            for step in taken {
                match *step {
                    Step::Tiles(tiles) if group == Group::Styles => shape = Shape::Open(tiles),
                    Step::Collapse(collapsed) if collapsed == group => shape = Shape::Collapsed,
                    _ => {}
                }
            }
            (group, shape)
        })
        .collect()
}

#[derive(Default)]
pub struct Ribbon {
    pub tab: Tab,
    /// Only the tabs are shown.
    pub hidden: bool,
    /// The current tab, where F6 puts the keyboard.
    pub focus_target: Option<egui::Id>,
    /// Measured widths; a shape that was never shown counts as zero wide.
    widths: HashMap<(Group, Shape), f32>,
}

/// What the drawing functions need.
struct Draw<'a> {
    tab: Tab,
    tips: &'a mut Tips,
    /// Which letters the drawn commands belong to.
    level: Level,
    texts: &'a Texts,
    format: &'a Formatting,
    kind: DocKind,
    /// Current helper data, supplied only by the slide-aware ribbon entry point.
    slide_info: Option<&'a SlideInfo>,
    helper_missing: bool,
    /// Rows wrap and columns stand below each other, as in the sidebar.
    narrow: bool,
    out: &'a mut Vec<Cmd>,
}

impl Ribbon {
    /// For another language, whose labels are of other widths.
    pub fn forget_widths(&mut self) {
        self.widths.clear();
    }

    /// The row of tabs, with the File menu first.
    #[allow(clippy::too_many_arguments)]
    pub fn tabs(
        &mut self,
        ui: &mut Ui,
        texts: &Texts,
        format: &Formatting,
        kind: DocKind,
        recent: &[PathBuf],
        tips: &mut Tips,
        out: &mut Vec<Cmd>,
    ) {
        let mut draw = Draw {
            tab: self.tab,
            tips,
            level: Level::File,
            texts,
            format,
            kind,
            slide_info: None,
            helper_missing: false,
            narrow: false,
            out,
        };
        let mut tabs = match kind {
            DocKind::Text => vec![
                Tab::Home,
                Tab::Insert,
                Tab::Design,
                Tab::Layout,
                Tab::References,
                Tab::Review,
                Tab::View,
            ],
            DocKind::Slides => vec![
                Tab::SlideHome,
                Tab::SlideInsert,
                Tab::SlideDesign,
                Tab::Transitions,
                Tab::Animations,
                Tab::SlideShow,
                Tab::SlideReview,
                Tab::SlideView,
            ],
        };
        match kind {
            DocKind::Text => {
                if format.in_table() {
                    tabs.push(Tab::TableDesign);
                    tabs.push(Tab::Table);
                }
                if format.at_image() {
                    tabs.push(Tab::Picture);
                }
            }
            DocKind::Slides => match format.context.as_str() {
                "Draw" | "DrawText" | "MultiObject" => tabs.push(Tab::ShapeFormat),
                "Graphic" => tabs.push(Tab::PictureFormat),
                "Table" => tabs.push(Tab::Table),
                "MasterPage" => tabs.push(Tab::SlideMaster),
                _ => {}
            },
        }
        // A contextual tab goes away with its context.
        if !tabs.contains(&self.tab) {
            self.tab = tabs[0];
        }
        ui.horizontal(|ui| {
            let file = ui.menu_button(texts.get("tab-file"), |ui| {
                let mut ids = vec!["new", "new-presentation"];
                if kind == DocKind::Slides {
                    ids.push("new-design");
                }
                ids.extend(["open", "save", "save-as"]);
                ids.push(match kind {
                    DocKind::Text => "save-docx",
                    DocKind::Slides => "save-pptx",
                });
                ids.extend([
                    "export-pdf",
                    "print",
                    "close-document",
                    "extensions",
                    "options",
                ]);
                for id in ids {
                    draw.entry(ui, id);
                }
                if recent.is_empty() {
                    return;
                }
                ui.separator();
                ui.weak(texts.get("recent"));
                for path in recent {
                    let name = path.file_name().unwrap_or_default().to_string_lossy();
                    let entry = ui.button(name).on_hover_text(path.display().to_string());
                    if entry.clicked() {
                        draw.out.push(Cmd::Open(path.clone()));
                        ui.close();
                    }
                }
            });
            focus_ring(ui, &file.response);
            let menu = egui::Popup::default_response_id(&file.response);
            draw.tips.offer(
                Level::Tabs,
                texts.attribute("tab-file", "tip"),
                file.response.rect,
                Act::File(menu),
            );
            for tab in tabs {
                let mut name = RichText::new(texts.get(tab.key()));
                if matches!(tab, Tab::TableDesign | Tab::Table | Tab::Picture) {
                    name = name.color(accent(ui));
                }
                let response = ui.selectable_label(self.tab == tab && !self.hidden, name);
                focus_ring(ui, &response);
                if self.tab == tab {
                    self.focus_target = Some(response.id);
                }
                draw.tips.offer(
                    Level::Tabs,
                    texts.attribute(tab.key(), "tip"),
                    response.rect,
                    Act::Tab(tab),
                );
                if response.double_clicked() {
                    self.hidden = !self.hidden;
                } else if response.clicked() {
                    self.tab = tab;
                }
            }
        });
    }

    /// The groups with the current slide's helper data and availability.
    #[allow(clippy::too_many_arguments)]
    pub fn show_with_slide(
        &mut self,
        ui: &mut Ui,
        texts: &Texts,
        format: &Formatting,
        kind: DocKind,
        slide_info: &SlideInfo,
        helper_missing: bool,
        tips: &mut Tips,
        out: &mut Vec<Cmd>,
    ) {
        self.show_impl(
            ui,
            texts,
            format,
            kind,
            Some(slide_info),
            helper_missing,
            tips,
            out,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn show_impl(
        &mut self,
        ui: &mut Ui,
        texts: &Texts,
        format: &Formatting,
        kind: DocKind,
        slide_info: Option<&SlideInfo>,
        helper_missing: bool,
        tips: &mut Tips,
        out: &mut Vec<Cmd>,
    ) {
        if self.hidden {
            return;
        }
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
        ui.spacing_mut().item_spacing.y = 3.0;
        let steps = self.fit(ui.available_width(), ui.spacing().item_spacing.x, kind);
        let mut draw = Draw {
            tab: self.tab,
            tips,
            level: Level::Commands,
            texts,
            format,
            kind,
            slide_info,
            helper_missing,
            narrow: false,
            out,
        };
        // Below the smallest shape the ribbon scrolls.
        egui::ScrollArea::horizontal().show(ui, |ui| {
            ui.horizontal_top(|ui| {
                for (group, shape) in shapes(self.tab, steps, kind) {
                    let width = draw.group(ui, group, shape).rect.width();
                    if self.widths.insert((group, shape), width) != Some(width) {
                        ui.ctx().request_repaint();
                    }
                    ui.separator();
                }
            });
        });
    }

    /// The properties deck of the sidebar: the groups that fit what is
    /// selected, one below the other.
    #[allow(clippy::too_many_arguments)]
    /// The Transitions deck: every effect by name, and the timing.
    #[allow(clippy::too_many_arguments)]
    pub fn transitions(
        &self,
        ui: &mut Ui,
        texts: &Texts,
        format: &Formatting,
        kind: DocKind,
        slide_info: &SlideInfo,
        helper_missing: bool,
        tips: &mut Tips,
        out: &mut Vec<Cmd>,
    ) {
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
        ui.spacing_mut().item_spacing.y = 3.0;
        let mut draw = Draw {
            tab: self.tab,
            tips,
            level: Level::Off,
            texts,
            format,
            kind,
            slide_info: Some(slide_info),
            helper_missing,
            narrow: true,
            out,
        };
        for id in TRANSITIONS {
            draw.item(ui, C(Small, id), 0);
        }
        ui.separator();
        ui.strong(texts.get(Group::TransitionTiming.key()));
        draw.contents(ui, Group::TransitionTiming, 0);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn properties(
        &self,
        ui: &mut Ui,
        texts: &Texts,
        format: &Formatting,
        kind: DocKind,
        slide_info: &SlideInfo,
        helper_missing: bool,
        tips: &mut Tips,
        out: &mut Vec<Cmd>,
    ) {
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
        ui.spacing_mut().item_spacing.y = 3.0;
        let mut draw = Draw {
            tab: self.tab,
            tips,
            level: Level::Off,
            texts,
            format,
            kind,
            slide_info: Some(slide_info),
            helper_missing,
            narrow: true,
            out,
        };
        for &group in property_groups(format, kind) {
            egui::CollapsingHeader::new(texts.get(group.key()))
                .id_salt(group.key())
                .default_open(true)
                .show(ui, |ui| {
                    draw.contents(ui, group, 0);
                    if group.launcher().is_some() {
                        draw.caption(ui, group, ui.available_width(), "");
                    }
                });
        }
    }

    /// The fewest steps with which the measured groups fit into `available`.
    fn fit(&self, available: f32, spacing: f32, kind: DocKind) -> usize {
        // A separator and the spacing around it.
        let between = 6.0 + 2.0 * spacing;
        let all = steps(self.tab, kind).len();
        (0..=all)
            .find(|&taken| {
                let needed: f32 = shapes(self.tab, taken, kind)
                    .iter()
                    .map(|key| self.widths.get(key).copied().unwrap_or(0.0) + between)
                    .sum();
                needed <= available
            })
            .unwrap_or(all)
    }
}

impl Ribbon {
    /// The few things shown right at a selection made with the mouse.
    pub fn mini(
        &mut self,
        ui: &mut Ui,
        texts: &Texts,
        format: &Formatting,
        kind: DocKind,
        tips: &mut Tips,
        out: &mut Vec<Cmd>,
    ) {
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
        let mut draw = Draw {
            tab: self.tab,
            tips,
            level: Level::Off,
            texts,
            format,
            kind,
            slide_info: None,
            helper_missing: false,
            narrow: false,
            out,
        };
        ui.horizontal(|ui| {
            draw.font_name(ui);
            draw.font_size(ui);
            draw.icon(ui, "grow");
            draw.icon(ui, "shrink");
        });
        ui.horizontal(|ui| {
            for id in ["bold", "italic", "underline"] {
                draw.icon(ui, id);
            }
            draw.colors(ui, &HIGHLIGHT, Look::Icon);
            draw.colors(ui, &FONT_COLOR, Look::Icon);
            drop_button(ui, &texts.get("group-styles"), |ui| {
                for id in [
                    "style-normal",
                    "style-heading1",
                    "style-heading2",
                    "style-heading3",
                    "style-title",
                ] {
                    draw.entry(ui, id);
                }
            });
        });
    }
}

impl Draw<'_> {
    fn group(&mut self, ui: &mut Ui, group: Group, shape: Shape) -> Response {
        let name = self.texts.get(group.key());
        ui.push_id(group.key(), |ui| {
            ui.vertical(|ui| match shape {
                Shape::Collapsed => {
                    let picture = group.columns()[0][0]
                        .iter()
                        .find_map(|item| match *item {
                            C(_, id) | M(_, id, _) => Some(id),
                            NewSlide => Some("slide-new"),
                            Gallery => Some("style-title"),
                            FontName => Some("font-dialog"),
                            _ => None,
                        })
                        .unwrap_or_default();
                    let button = menu(ui, self.texts, Big, picture, &name, |ui| {
                        self.contents(ui, group, 4);
                    });
                    self.offer_menu(&button, group.key());
                }
                Shape::Open(tiles) => {
                    let contents = ui.vertical(|ui| {
                        ui.set_min_height(GROUP_HEIGHT);
                        self.contents(ui, group, tiles);
                    });
                    self.caption(ui, group, contents.response.rect.width(), &name);
                }
            });
        })
        .response
    }

    /// The group's name under it, with the arrow to its dialog on the right.
    fn caption(&mut self, ui: &mut Ui, group: Group, width: f32, name: &str) {
        let font = egui::TextStyle::Small.resolve(ui.style());
        let color = ui.visuals().weak_text_color();
        let text = ui.painter().layout_no_wrap(name.to_owned(), font, color);
        let arrow = 14.0;
        let width = width.max(text.size().x);
        let (rect, _) = ui.allocate_exact_size(vec2(width, 14.0), Sense::hover());
        ui.painter()
            .galley(rect.center() - text.size() / 2.0, text, color);
        if let Some(dialog) = group.launcher() {
            let corner =
                Rect::from_min_size(rect.right_top() - vec2(arrow, 0.0), Vec2::splat(arrow));
            ui.scope_builder(egui::UiBuilder::new().max_rect(corner), |ui| {
                ui.push_id("launcher", |ui| {
                    self.command(ui, dialog, |ui, texts, command, _| {
                        let (rect, response) =
                            ui.allocate_exact_size(Vec2::splat(arrow), Sense::click());
                        let name = texts.get(command.id);
                        response
                            .widget_info(|| WidgetInfo::labeled(egui::Role::Button, true, &name));
                        let visuals = ui.style().interact(&response);
                        if response.hovered() {
                            ui.painter().rect_filled(rect, 2.0, visuals.weak_bg_fill);
                        }
                        icons::launcher(ui.painter(), rect, visuals.text_color());
                        response
                    });
                });
            });
        }
    }

    fn contents(&mut self, ui: &mut Ui, group: Group, tiles: usize) {
        if self.narrow {
            let big = |item: &Item| matches!(item, C(Big, _) | M(Big, ..) | NewSlide);
            let rows: Vec<&[Item]> = group
                .columns()
                .iter()
                .flat_map(|column| column.iter().copied())
                .collect();
            // Big buttons stand beside each other rather than each in a line.
            for row in rows.chunk_by(|a, b| a.iter().all(big) && b.iter().all(big)) {
                ui.horizontal_wrapped(|ui| {
                    for &item in row.iter().copied().flatten() {
                        self.item(ui, item, tiles);
                    }
                });
            }
            return;
        }
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for column in group.columns() {
                ui.vertical(|ui| {
                    for row in *column {
                        ui.horizontal(|ui| {
                            for &item in *row {
                                self.item(ui, item, tiles);
                            }
                        });
                    }
                });
            }
        });
    }

    fn item(&mut self, ui: &mut Ui, item: Item, tiles: usize) {
        let fits = match item {
            C(_, id) => commands::command(id).fits(self.kind),
            M(_, _, ids) => ids.iter().any(|id| commands::command(id).fits(self.kind)),
            NewSlide => self.kind == DocKind::Slides,
            _ => true,
        };
        if !fits {
            return;
        }
        match item {
            C(look, id) => {
                let tab = self.tab;
                self.command(ui, id, |ui, texts, command, on| {
                    let name = texts.get(command.id);
                    // The same command may be on a tab twice.
                    ui.push_id((tab.key(), command.id), |ui| {
                        button(ui, texts, look, command.id, &name, on)
                    })
                    .inner
                });
            }
            M(look, key, ids) => {
                let name = self.texts.get(key);
                let response = menu(ui, self.texts, look, key, &name, |ui| {
                    match (self.kind, key) {
                        (DocKind::Slides, "shapes") => self.shape_catalog(ui),
                        (DocKind::Slides, "slide-layout") => {
                            for preview in LAYOUT_PREVIEWS {
                                self.layout_entry(ui, preview, false);
                            }
                        }
                        _ => {
                            for id in ids {
                                self.entry(ui, id);
                            }
                        }
                    }
                });
                self.offer_menu(&response, key);
            }
            NewSlide => self.new_slide(ui),
            Color(look, paint) => self.colors(ui, paint, look),
            FontName => self.font_name(ui),
            FontSize => self.font_size(ui),
            Gallery => self.gallery(ui, tiles),
            Table => self.table(ui),
        }
    }

    fn is_on(&self, command: &Command) -> bool {
        match command.id {
            "portrait" => !self.format.is_landscape(),
            "ruler" => self.format.ruler,
            "sidebar" => self.format.sidebar,
            "dark-mode" => self.format.dark,
            "show-comments" => self.format.comments,
            "view-outline" => self.format.outline_pane,
            "selection-pane" => self.format.selection_pane,
            "landscape" => self.format.is_landscape(),
            id if LAYOUT_PREVIEWS.iter().any(|preview| preview.id == id) => {
                self.slide_info.is_some_and(|info| {
                    LAYOUT_PREVIEWS
                        .iter()
                        .any(|preview| preview.id == id && preview.number == info.layout)
                })
            }
            id if id.starts_with("transition-") => transition_selected(command, self.slide_info),
            id if id.starts_with("style-") => self.format.style() == Some(id),
            // Headings are numbered by the outline, which Word does not show.
            "numbering" => {
                let style = self.format.value("StyleApply");
                self.format.is_on("DefaultNumbering") && !style.starts_with("Heading")
            }
            _ => command
                .state_name()
                .is_some_and(|name| self.format.is_on(name)),
        }
    }

    fn is_possible(&self, command: &Command) -> bool {
        if self.kind == DocKind::Slides && matches!(command.id, "delete-rows" | "delete-columns") {
            return self.format.cursor;
        }
        if self.kind == DocKind::Slides
            && commands::SLIDE_NEEDS_TEXT.contains(&command.id)
            && self.format.object.is_some()
            && !self.format.cursor
        {
            // The editor enters the object and selects its text before running
            // this command, so UNO's state for the unwrapped command does not
            // describe the action the button will actually perform.
            return true;
        }
        if self.kind == DocKind::Slides && self.helper_missing && needs_slide_helper(command) {
            return false;
        }
        if self.kind == DocKind::Slides {
            match command.id {
                "animation-earlier" => return self.format.effect_selected > 0,
                "animation-later" => {
                    return self.format.effect_selected + 1 < self.format.effect_count;
                }
                "animation-timing" => return self.format.effect_count > 0,
                _ => {}
            }
        }
        // A table of contents belongs into the text, not into a note, where
        // there can be no further note either.
        if command.id == "contents" {
            return self.format.is_possible("InsertFootnote");
        }
        // Contextual tabs only show what applies; LibreOffice reports it late.
        matches!(
            command.place.0,
            "tab-table" | "tab-table-design" | "tab-picture"
        ) || command
            .state_name()
            .is_none_or(|name| self.format.is_possible(name))
    }

    /// Adds the widget for command `id`, runs it when clicked.
    fn command(
        &mut self,
        ui: &mut Ui,
        id: &str,
        add: impl FnOnce(&mut Ui, &Texts, &'static Command, bool) -> Response,
    ) -> Response {
        let command = commands::command(id);
        let on = self.is_on(command);
        let texts = self.texts;
        let response = ui
            .add_enabled_ui(self.is_possible(command), |ui| add(ui, texts, command, on))
            .inner
            .on_hover_text(commands::hint_for(texts, id, self.kind));
        if response.clicked() {
            self.out.push(Cmd::Run(command));
        }
        focus_ring(ui, &response);
        if response.enabled() {
            let tip = self.texts.attribute(id, "tip");
            self.tips
                .offer(self.level, tip, response.rect, Act::Run(command));
        }
        response
    }

    /// Letters that open the menu of a button.
    fn offer_menu(&mut self, button: &Response, name: &str) {
        let menu = egui::Popup::default_response_id(button);
        let tip = self.texts.attribute(name, "tip");
        self.tips
            .offer(self.level, tip, button.rect, Act::Open(menu));
    }

    /// A menu entry: icon, name and keys.
    fn entry(&mut self, ui: &mut Ui, id: &str) {
        if !commands::command(id).fits(self.kind) {
            return;
        }
        let kind = self.kind;
        let response = self.command(ui, id, |ui, texts, command, on| {
            let name = texts.get(command.id);
            let color = ui.visuals().text_color();
            let mut job = egui::text::LayoutJob::default();
            // Room for the icon even where there is none, so names line up.
            let format = egui::TextFormat {
                font_id: egui::TextStyle::Button.resolve(ui.style()),
                color,
                valign: egui::Align::Center,
                ..Default::default()
            };
            job.append(&name, 24.0, format);
            let mut button = egui::Button::selectable(on, job);
            if let Some(keys) = commands::key_text_for(texts, command.id, kind) {
                button = button.shortcut_text(keys);
            }
            let response = ui.add(button);
            let centre = response.rect.left_center() + vec2(14.0, 0.0);
            icons::paint(ui.painter(), centre, command.id, texts, 16.0, color);
            ui.ctx()
                .accesskit_node_builder(response.id, |node| node.set_label(name));
            response
        });
        if response.clicked() {
            ui.close();
        }
    }

    fn icon(&mut self, ui: &mut Ui, id: &'static str) {
        self.item(ui, C(Icon, id), 0);
    }

    fn font_name(&mut self, ui: &mut Ui) {
        let current = self.format.value("CharFontName").to_owned();
        let label: String = current.chars().take(18).collect();
        let button = drop_button_sized(ui, &label, 130.0, |ui| {
            ui.set_min_width(220.0);
            egui::ScrollArea::vertical().max_height(360.0).show_rows(
                ui,
                18.0,
                self.format.fonts.len(),
                |ui, rows| {
                    for font in &self.format.fonts[rows] {
                        if ui.selectable_label(*font == current, font).clicked() {
                            let value =
                                [("CharFontName.FamilyName", "string", font.as_str().into())];
                            self.out.push(Cmd::with(".uno:CharFontName", &value));
                            ui.close();
                        }
                    }
                },
            );
        });
        name_widget(ui, &button, &self.texts.get("font-name"));
        self.offer_menu(&button, "font-name");
    }

    fn font_size(&mut self, ui: &mut Ui) {
        let current = self.format.value("FontHeight").to_owned();
        let button = drop_button_sized(ui, &current, 46.0, |ui| {
            // Wide enough that the scroll bar does not cover the entries.
            ui.set_min_width(64.0);
            egui::ScrollArea::vertical()
                .max_height(360.0)
                .show(ui, |ui| {
                    for size in SIZES {
                        let name = size.to_string();
                        if ui.selectable_label(name == current, &name).clicked() {
                            let value = [("FontHeight.Height", "float", name.into())];
                            self.out.push(Cmd::with(".uno:FontHeight", &value));
                            ui.close();
                        }
                    }
                });
        });
        name_widget(ui, &button, &self.texts.get("font-size"));
        self.offer_menu(&button, "font-size");
    }

    /// The complete slide shape catalog, grouped and scrollable so the last
    /// callouts remain reachable on a laptop screen.
    fn shape_catalog(&mut self, ui: &mut Ui) {
        egui::ScrollArea::vertical()
            .max_height(560.0)
            .show(ui, |ui| {
                for &(key, start, end) in SHAPE_GROUPS {
                    ui.weak(self.texts.get(key));
                    egui::Grid::new(key)
                        .num_columns(2)
                        .spacing(vec2(8.0, 2.0))
                        .show(ui, |ui| {
                            for (index, id) in SHAPES[start..end].iter().enumerate() {
                                self.entry(ui, id);
                                if index % 2 == 1 {
                                    ui.end_row();
                                }
                            }
                        });
                }
            });
    }

    /// New Slide's upper half inserts directly; its lower half chooses a layout.
    fn new_slide(&mut self, ui: &mut Ui) {
        let name = self.texts.get("slide-new");
        let width = size_of(ui, Big, &name, true).x;
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            self.command(ui, "slide-new", |ui, texts, command, on| {
                let name = texts.get(command.id);
                let (rect, response) = ui
                    .allocate_exact_size(vec2(width, GROUP_HEIGHT - ARROW_HEIGHT), Sense::click());
                let enabled = ui.is_enabled();
                response
                    .widget_info(|| WidgetInfo::selected(egui::Role::Button, enabled, on, &name));
                let visuals = ui.style().interact_selectable(&response, on);
                if on || response.hovered() {
                    ui.painter().rect_filled(rect, 3.0, visuals.weak_bg_fill);
                }
                let color = if enabled {
                    visuals.text_color()
                } else {
                    ui.visuals().weak_text_color()
                };
                icons::paint(
                    ui.painter(),
                    rect.center_top() + vec2(0.0, 18.0),
                    command.id,
                    texts,
                    28.0,
                    color,
                );
                ui.painter().text(
                    rect.center_top() + vec2(0.0, 34.0),
                    egui::Align2::CENTER_TOP,
                    two_lines(&name),
                    FontId::proportional(11.0),
                    color,
                );
                response
            });

            let menu_name = self.texts.get("slide-new-layout");
            // Or egui makes the empty button as high as any other.
            ui.spacing_mut().interact_size.y = ARROW_HEIGHT;
            ui.spacing_mut().button_padding.y = 0.0;
            let empty = egui::Button::new("")
                .frame(false)
                .min_size(vec2(width, ARROW_HEIGHT));
            let response = egui::containers::menu::MenuButton::from_button(empty)
                .ui(ui, |ui| {
                    for preview in LAYOUT_PREVIEWS {
                        self.layout_entry(ui, preview, true);
                    }
                })
                .0;
            let visuals = ui.style().interact(&response);
            if response.hovered() {
                ui.painter()
                    .rect_filled(response.rect, 3.0, visuals.weak_bg_fill);
            }
            icons::triangle(
                ui.painter(),
                response.rect.center(),
                3.5,
                false,
                visuals.text_color(),
            );
            name_widget(ui, &response, &menu_name);
            self.offer_menu(&response, "slide-new-layout");
        });
    }

    /// One drawn layout preview in either the Apply Layout or New Slide menu.
    fn layout_entry(&mut self, ui: &mut Ui, preview: &LayoutPreview, insert: bool) {
        let id = if insert {
            preview.insert_id
        } else {
            preview.id
        };
        let response = self.command(ui, id, |ui, texts, command, on| {
            let name = texts.get(command.id);
            let (rect, response) = ui.allocate_exact_size(vec2(260.0, 42.0), Sense::click());
            let enabled = ui.is_enabled();
            response.widget_info(|| WidgetInfo::selected(egui::Role::Button, enabled, on, &name));
            let visuals = ui.style().interact_selectable(&response, on);
            if on || response.hovered() {
                ui.painter().rect_filled(rect, 3.0, visuals.weak_bg_fill);
            }
            let color = if enabled {
                visuals.text_color()
            } else {
                ui.visuals().weak_text_color()
            };
            let picture = Rect::from_min_size(rect.min + vec2(4.0, 4.0), vec2(64.0, 34.0));
            paint_layout_preview(ui, picture, preview, on, response.hovered());
            ui.painter().text(
                rect.left_center() + vec2(78.0, 0.0),
                egui::Align2::LEFT_CENTER,
                name,
                FontId::proportional(12.5),
                color,
            );
            response
        });
        if response.clicked() {
            ui.close();
        }
    }

    fn colors(&mut self, ui: &mut Ui, paint: &Paint, look: Look) {
        let current: i32 = self.format.value(paint.state).parse().unwrap_or(-1);
        let name = self.texts.get(paint.key);
        let available = !(self.kind == DocKind::Slides
            && self.helper_missing
            && paint.command.starts_with("libregui:"));
        let button = ui
            .add_enabled_ui(available, |ui| {
                menu(ui, self.texts, look, paint.key, &name, |ui| {
                    let mut choose = None;
                    if ui.button(self.texts.get(paint.none)).clicked() {
                        choose = Some(-1);
                    }
                    egui::Grid::new(paint.key)
                        .spacing(vec2(2.0, 2.0))
                        .show(ui, |ui| {
                            for (i, color) in COLORS.into_iter().enumerate() {
                                let name = format!("#{color:06x}");
                                let swatch = egui::Button::new("")
                                    .fill(rgb(color))
                                    .min_size(Vec2::splat(18.0))
                                    .selected(color == current);
                                let swatch = ui.add(swatch);
                                name_widget(ui, &swatch, &name);
                                if swatch.clicked() {
                                    choose = Some(color);
                                }
                                if i % 8 == 7 {
                                    ui.end_row();
                                }
                            }
                        });
                    if let Some(color) = choose {
                        if color < 0
                            && let Some((command, argument)) = paint.clear
                        {
                            self.out
                                .push(Cmd::with(command, &[(argument, "long", 0.into())]));
                        } else {
                            if paint.command == ".uno:XLineColor" && color >= 0 {
                                self.out.push(Cmd::with(
                                    ".uno:XLineStyle",
                                    &[("XLineStyle", "long", 1.into())],
                                ));
                            }
                            let value = [(paint.argument, "long", color.into())];
                            self.out.push(Cmd::with(paint.command, &value));
                        }
                        ui.close();
                    }
                })
            })
            .inner;
        // A bar in the colour at the cursor, under the icon.
        if look == Icon && !paint.state.is_empty() {
            let rect = button.rect;
            let bar = Rect::from_min_size(
                rect.left_bottom() + vec2(4.0, -4.0),
                vec2(rect.width() - 16.0, 3.0),
            );
            let fill = match current {
                -1 if paint.none == "color-none" => Color32::from_gray(200),
                -1 => Color32::BLACK,
                color => rgb(color),
            };
            ui.painter().rect_filled(bar, 0.0, fill);
        }
        if button.enabled() {
            self.offer_menu(&button, paint.key);
        }
    }

    fn gallery(&mut self, ui: &mut Ui, tiles: usize) {
        // Id, preview size and colour, as the new document's styles.
        const STYLES: [(&str, f32, i32); TILES] = [
            ("style-normal", 13.0, 0x000000),
            ("style-heading1", 18.0, 0x2f5496),
            ("style-heading2", 16.0, 0x2f5496),
            ("style-heading3", 14.0, 0x1f3763),
            ("style-title", 21.0, 0x000000),
            ("style-subtitle", 13.0, 0x5a5a5a),
            ("style-quote", 13.0, 0x404040),
        ];
        let current = self.format.style();
        ui.horizontal(|ui| {
            // Keep the current style among the visible tiles.
            let selected = STYLES.iter().position(|s| Some(s.0) == current);
            let first = selected.map_or(0, |i| i.saturating_sub(tiles.saturating_sub(1)));
            for (id, size, color) in STYLES.into_iter().skip(first).take(tiles) {
                self.command(ui, id, |ui, texts, command, on| {
                    let name = texts.get(command.id);
                    let (rect, tile) =
                        ui.allocate_exact_size(vec2(76.0, GROUP_HEIGHT), Sense::click());
                    tile.widget_info(|| WidgetInfo::selected(egui::Role::Button, true, on, &name));
                    paint_tile(ui, rect, &tile, on, &name, size, rgb(color));
                    tile
                });
            }
            let more = drop_button_sized(ui, "", 20.0, |ui| {
                for (id, ..) in STYLES {
                    self.entry(ui, id);
                }
            });
            name_widget(ui, &more, &self.texts.get("all-styles"));
        });
    }

    fn table(&mut self, ui: &mut Ui) {
        let name = self.texts.get("table");
        let button = ui
            .add_enabled_ui(!self.format.in_table(), |ui| {
                menu(ui, self.texts, Big, "table", &name, |ui| {
                    self.table_grid(ui);
                    ui.separator();
                    self.entry(ui, "table-dialog");
                })
            })
            .inner;
        self.offer_menu(&button, "table-size");
    }

    /// Cells to drag over, as in Word.
    fn table_grid(&mut self, ui: &mut Ui) {
        let cell = 18.0;
        let size = vec2(GRID.0 as f32, GRID.1 as f32) * cell;
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        let hovered = response.hover_pos().map(|p| {
            let at = (p - rect.min) / cell;
            ((at.x as u32 + 1).min(GRID.0), (at.y as u32 + 1).min(GRID.1))
        });
        for column in 0..GRID.0 {
            for row in 0..GRID.1 {
                let min = rect.min + vec2(column as f32, row as f32) * cell;
                let square = Rect::from_min_size(min, Vec2::splat(cell - 2.0));
                let inside = hovered.is_some_and(|(c, r)| column < c && row < r);
                let color = if inside {
                    ACCENT
                } else {
                    ui.visuals().widgets.noninteractive.bg_stroke.color
                };
                ui.painter().rect_stroke(
                    square,
                    0.0,
                    Stroke::new(if inside { 2.0 } else { 1.0 }, color),
                    StrokeKind::Inside,
                );
            }
        }
        let chosen = hovered.unwrap_or((3, 2));
        let label = self
            .texts
            .with("table-size", "size", &format!("{}×{}", chosen.0, chosen.1));
        ui.label(label);
        name_widget(ui, &response, &self.texts.get("table"));
        if response.clicked() {
            let values = [
                ("Columns", "long", chosen.0.into()),
                ("Rows", "long", chosen.1.into()),
            ];
            self.out.push(Cmd::with(".uno:InsertTable", &values));
            ui.close();
        }
    }
}

/// Whether a UNO-with-arguments transition is the current one. In particular,
/// Cover and Uncover share type and subtype and differ only by direction.
fn transition_selected(command: &Command, info: Option<&SlideInfo>) -> bool {
    let Some(info) = info else {
        return false;
    };
    let Run::UnoWith("libregui:set-slide", arguments) = command.run else {
        return false;
    };
    let Ok(values) = serde_json::from_str::<serde_json::Value>(arguments) else {
        return false;
    };
    let long = |key: &str| {
        values
            .get(key)
            .and_then(|value| value.get("value"))
            .and_then(serde_json::Value::as_i64)
            .and_then(|value| i32::try_from(value).ok())
    };
    let direction = values
        .get("TransitionDirection")
        .and_then(|value| value.get("value"))
        .and_then(serde_json::Value::as_bool);
    matches!(
        (long("TransitionType"), long("TransitionSubtype"), direction),
        (Some(kind), Some(subtype), Some(direction))
            if kind == info.transition_type
                && subtype == info.transition_subtype
                && direction == info.transition_direction
    )
}

/// Commands that cannot perform their advertised action without the Python
/// slide helper or the current values it supplies.
pub(crate) fn needs_slide_helper(command: &Command) -> bool {
    matches!(
        command.id,
        "show-start"
            | "show-here"
            | "show-presenter"
            | "slide-background-all"
            | "slide-footer"
            | "slide-reset"
            | "view-notes"
            | "view-outline"
            | "selection-pane"
            | "formula"
            | "transition-timing"
            | "transition-all"
            | "animation-pane"
            | "animation-earlier"
            | "animation-later"
            | "animation-none"
            | "animation-timing"
            | "copy-format"
            | "paste-format"
    ) || matches!(
        command.run,
        Run::UnoWith(name, _) if name.starts_with("libregui:")
    )
}

fn paint_layout_preview(
    ui: &Ui,
    rect: Rect,
    preview: &LayoutPreview,
    selected: bool,
    hovered: bool,
) {
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    painter.rect_filled(rect, 2.0, Color32::WHITE);
    for &[x, y, width, height] in preview.boxes {
        let placeholder = Rect::from_min_size(
            rect.min + vec2(x * rect.width(), y * rect.height()),
            vec2(width * rect.width(), height * rect.height()),
        )
        .shrink(1.0);
        painter.rect_filled(placeholder, 1.0, Color32::from_gray(215));
        painter.rect_stroke(
            placeholder,
            1.0,
            Stroke::new(1.0, Color32::from_gray(140)),
            StrokeKind::Inside,
        );
    }
    let stroke = if selected || hovered {
        Stroke::new(2.0, ACCENT)
    } else {
        ui.visuals().widgets.noninteractive.bg_stroke
    };
    painter.rect_stroke(rect, 2.0, stroke, StrokeKind::Inside);
}

/// The accent colour as text, readable on the panel.
pub fn accent(ui: &Ui) -> Color32 {
    if ui.visuals().dark_mode {
        ACCENT_ON_DARK
    } else {
        ACCENT
    }
}

pub fn rgb(color: i32) -> Color32 {
    let [_, r, g, b] = color.to_be_bytes();
    Color32::from_rgb(r, g, b)
}

/// The slide-background palette shared by the ribbon and context menus.
pub(crate) fn slide_background_menu(ui: &mut Ui, texts: &Texts, current: i32) -> Option<i32> {
    let mut choose = None;
    if ui.button(texts.get("color-none")).clicked() {
        choose = Some(-1);
    }
    egui::Grid::new("slide-background-menu")
        .spacing(vec2(2.0, 2.0))
        .show(ui, |ui| {
            for (index, color) in COLORS.into_iter().enumerate() {
                let name = format!("#{color:06x}");
                let swatch = egui::Button::new("")
                    .fill(rgb(color))
                    .min_size(Vec2::splat(18.0))
                    .selected(color == current);
                let swatch = ui.add(swatch);
                name_widget(ui, &swatch, &name);
                if swatch.clicked() {
                    choose = Some(color);
                }
                if index % 8 == 7 {
                    ui.end_row();
                }
            }
        });
    if choose.is_some() {
        ui.close();
    }
    choose
}

/// Names a control without a visible label for screen readers and as tooltip.
fn name_widget(ui: &Ui, response: &Response, name: &str) {
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_label(name));
    response.clone().on_hover_text(name);
    focus_ring(ui, response);
}

/// The name in at most two lines, broken near the middle, as under Word's
/// large buttons.
fn two_lines(name: &str) -> String {
    let name = name.trim_end_matches(" …");
    let middle = name.chars().count() / 2;
    let broken = name
        .char_indices()
        .enumerate()
        .filter(|(_, (_, c))| *c == ' ')
        .min_by_key(|(place, _)| place.abs_diff(middle));
    match broken {
        Some((_, (at, _))) if name.chars().count() > 10 => {
            format!("{}\n{}", &name[..at], &name[at + 1..])
        }
        _ => name.to_owned(),
    }
}

fn label(ui: &Ui, look: Look, name: &str, color: Color32) -> std::sync::Arc<egui::Galley> {
    let (text, size) = match look {
        Big => (two_lines(name), 11.0),
        _ => (name.to_owned(), 12.5),
    };
    let mut job =
        egui::text::LayoutJob::simple(text, FontId::proportional(size), color, f32::INFINITY);
    job.halign = match look {
        Big => egui::Align::Center,
        _ => egui::Align::LEFT,
    };
    ui.painter().layout_job(job)
}

fn size_of(ui: &Ui, look: Look, name: &str, arrow: bool) -> Vec2 {
    let arrow = if arrow { 10.0 } else { 0.0 };
    match look {
        Big => {
            let text = label(ui, look, name, Color32::BLACK);
            vec2((text.size().x + 8.0 + arrow).max(46.0), GROUP_HEIGHT)
        }
        Small => {
            let text = label(ui, look, name, Color32::BLACK);
            vec2(text.size().x + 28.0 + arrow, ROW_HEIGHT)
        }
        Icon => vec2(24.0 + arrow, ROW_HEIGHT),
    }
}

/// Icon, name and arrow onto a button already allocated.
#[allow(clippy::too_many_arguments)]
fn draw_button(
    ui: &Ui,
    texts: &Texts,
    response: &Response,
    look: Look,
    id: &str,
    name: &str,
    on: bool,
    arrow: bool,
) {
    let rect = response.rect;
    let visuals = ui.style().interact_selectable(response, on);
    if on || response.hovered() {
        ui.painter().rect_filled(rect, 3.0, visuals.weak_bg_fill);
    }
    let color = if ui.is_enabled() {
        visuals.text_color()
    } else {
        ui.visuals().weak_text_color()
    };
    let painter = ui.painter();
    let tip = match look {
        Big => {
            let top = rect.center_top();
            icons::paint(painter, top + vec2(0.0, 18.0), id, texts, 28.0, color);
            let text = label(ui, look, name, color);
            let room = if arrow { 5.0 } else { 0.0 };
            let at = top + vec2(-room, 34.0);
            let last = text.rows.last().map_or(0.0, |row| row.rect().right());
            painter.galley(at, text.clone(), color);
            at + vec2(last + 6.0, text.size().y - 7.0)
        }
        Small => {
            let left = rect.left_center();
            icons::paint(painter, left + vec2(12.0, 0.0), id, texts, 17.0, color);
            let text = label(ui, look, name, color);
            painter.galley(left + vec2(24.0, -text.size().y / 2.0), text, color);
            rect.right_center() - vec2(7.0, 0.0)
        }
        Icon => {
            let centre = rect.left_center() + vec2(12.0, 0.0);
            icons::paint(painter, centre, id, texts, 18.0, color);
            rect.right_center() - vec2(6.0, 0.0)
        }
    };
    if arrow {
        icons::triangle(painter, tip, 3.0, false, color);
    }
    focus_ring(ui, response);
}

/// A button of the ribbon; `id` picks its icon.
pub fn button(ui: &mut Ui, texts: &Texts, look: Look, id: &str, name: &str, on: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(size_of(ui, look, name, false), Sense::click());
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::selected(egui::Role::Button, enabled, on, name));
    debug_assert_eq!(rect, response.rect);
    draw_button(ui, texts, &response, look, id, name, on, false);
    response
}

/// A button of the ribbon that opens a menu.
pub fn menu(
    ui: &mut Ui,
    texts: &Texts,
    look: Look,
    id: &str,
    name: &str,
    content: impl FnOnce(&mut Ui),
) -> Response {
    let size = size_of(ui, look, name, true);
    let empty = egui::Button::new("").frame(false).min_size(size);
    let response = egui::containers::menu::MenuButton::from_button(empty)
        .ui(ui, content)
        .0;
    draw_button(ui, texts, &response, look, id, name, false, true);
    name_widget(ui, &response, name);
    response
}

pub fn icon_button(
    ui: &mut Ui,
    texts: &Texts,
    id: &str,
    name: &str,
    on: bool,
    size: Vec2,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::selected(egui::Role::Button, enabled, on, name));
    let visuals = ui.style().interact_selectable(&response, on);
    if on || response.hovered() {
        ui.painter().rect_filled(rect, 3.0, visuals.weak_bg_fill);
    }
    let color = if enabled {
        visuals.text_color()
    } else {
        ui.visuals().weak_text_color()
    };
    icons::paint(ui.painter(), rect.center(), id, texts, 18.0, color);
    response
}

/// A menu button with a drawn arrow.
fn drop_button(ui: &mut Ui, label: &str, content: impl FnOnce(&mut Ui)) -> Response {
    drop_button_sized(ui, label, 0.0, content)
}

fn drop_button_sized(
    ui: &mut Ui,
    label: &str,
    width: f32,
    content: impl FnOnce(&mut Ui),
) -> Response {
    // The spaces leave room for the arrow.
    let button = egui::Button::new(format!("{label}     ")).min_size(vec2(width, 0.0));
    let button = egui::containers::menu::MenuButton::from_button(button)
        .ui(ui, content)
        .0;
    let arrow = button.rect.right_center() - vec2(9.0, 0.0);
    icons::triangle(ui.painter(), arrow, 3.5, false, ui.visuals().text_color());
    focus_ring(ui, &button);
    button
}

fn paint_tile(
    ui: &Ui,
    rect: Rect,
    tile: &Response,
    selected: bool,
    name: &str,
    size: f32,
    color: Color32,
) {
    let visuals = ui.style().interact_selectable(tile, selected);
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    // White like the page, so that the colours of the styles show.
    painter.rect_filled(rect, 2.0, Color32::WHITE);
    let stroke = if selected {
        Stroke::new(2.0, ACCENT)
    } else if tile.hovered() {
        Stroke::new(1.0, ACCENT)
    } else {
        visuals.bg_stroke
    };
    painter.rect_stroke(rect, 2.0, stroke, StrokeKind::Inside);
    painter.text(
        rect.center_top() + vec2(0.0, 18.0),
        egui::Align2::CENTER_CENTER,
        "AaBbCc",
        FontId::proportional(size),
        color,
    );
    painter.text(
        rect.center_bottom() - vec2(0.0, 10.0),
        egui::Align2::CENTER_CENTER,
        name,
        FontId::proportional(10.0),
        Color32::from_gray(60),
    );
}

/// egui marks the focused widget like a hovered one, which is hard to see.
pub fn focus_ring(ui: &Ui, response: &Response) {
    if response.has_focus() {
        ui.painter().rect_stroke(
            response.rect.expand(1.0),
            2.0,
            Stroke::new(2.0, ACCENT),
            StrokeKind::Outside,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_ribbon_command_resolves_for_both_document_kinds() {
        let tabs = [
            Tab::Home,
            Tab::Insert,
            Tab::Design,
            Tab::Layout,
            Tab::References,
            Tab::Review,
            Tab::View,
            Tab::TableDesign,
            Tab::Table,
            Tab::Picture,
            Tab::SlideHome,
            Tab::SlideInsert,
            Tab::SlideDesign,
            Tab::Transitions,
            Tab::Animations,
            Tab::SlideShow,
            Tab::SlideReview,
            Tab::SlideView,
            Tab::ShapeFormat,
            Tab::PictureFormat,
            Tab::SlideMaster,
        ];
        for kind in [DocKind::Text, DocKind::Slides] {
            for tab in tabs {
                for group in groups(tab, kind) {
                    for column in group.columns() {
                        for row in *column {
                            for item in *row {
                                match *item {
                                    C(_, id) => {
                                        commands::command(id);
                                    }
                                    M(_, _, ids) => {
                                        for id in ids {
                                            commands::command(id);
                                        }
                                    }
                                    _ => {}
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    fn possible(kind: DocKind, format: &Formatting, helper_missing: bool, id: &str) -> bool {
        let texts = Texts::new("en");
        let info = SlideInfo::default();
        let mut tips = Tips::default();
        let mut out = Vec::new();
        let draw = Draw {
            tab: Tab::SlideHome,
            tips: &mut tips,
            level: Level::Off,
            texts: &texts,
            format,
            kind,
            slide_info: Some(&info),
            helper_missing,
            narrow: false,
            out: &mut out,
        };
        draw.is_possible(commands::command(id))
    }

    #[test]
    fn layout_and_shape_catalogs_resolve_every_command() {
        assert_eq!(LAYOUTS.len(), LAYOUT_PREVIEWS.len());
        for preview in LAYOUT_PREVIEWS {
            assert!(commands::command(preview.id).fits(DocKind::Slides));
            let insert = commands::command(preview.insert_id);
            assert!(insert.fits(DocKind::Slides));
            assert!(!insert.fits(DocKind::Text));
        }
        assert_eq!(SHAPES.len(), 69);
        let mut next = 0;
        for &(_, start, end) in SHAPE_GROUPS {
            assert_eq!(start, next, "gap or overlap in the shape catalog");
            assert!(start < end && end <= SHAPES.len());
            for id in &SHAPES[start..end] {
                assert!(commands::command(id).fits(DocKind::Slides));
            }
            next = end;
        }
        assert_eq!(next, SHAPES.len());
    }

    #[test]
    fn transition_selection_includes_direction() {
        let info = SlideInfo {
            transition_type: 36,
            transition_subtype: 99,
            transition_direction: false,
            ..SlideInfo::default()
        };
        assert!(transition_selected(
            commands::command("transition-uncover"),
            Some(&info)
        ));
        assert!(!transition_selected(
            commands::command("transition-cover"),
            Some(&info)
        ));
        assert!(!transition_selected(
            commands::command("transition-uncover"),
            None
        ));
    }

    #[test]
    fn helper_state_and_text_wrapping_drive_enablement() {
        let format = Formatting::default();
        assert!(!possible(DocKind::Slides, &format, true, "transition-fade"));
        assert!(!possible(DocKind::Slides, &format, true, "transition-all"));
        assert!(!possible(DocKind::Slides, &format, true, "slide-footer"));
        for id in ["show-start", "show-here", "show-presenter", "view-notes"] {
            assert!(!possible(DocKind::Slides, &format, true, id), "{id}");
            assert!(possible(DocKind::Slides, &format, false, id), "{id}");
        }
        assert!(possible(DocKind::Slides, &format, true, "slide-new"));
        assert!(possible(DocKind::Slides, &format, true, "bold"));

        let mut format = Formatting {
            object: Some(protocol::Object {
                area: protocol::Area {
                    x: 0,
                    y: 0,
                    width: 100,
                    height: 100,
                },
                angle: 0,
                kind: 33,
            }),
            ..Formatting::default()
        };
        format
            .states
            .insert("DefaultBullet".into(), "disabled".into());
        assert!(possible(DocKind::Slides, &format, false, "bullets"));
        assert!(!possible(DocKind::Text, &format, false, "bullets"));
    }
}
