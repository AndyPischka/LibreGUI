# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Writes crates/app/src/glyphs.rs: which of Microsoft's Fluent icons stands for
which command or menu. Run with the path of FluentSystemIcons-Regular.json."""
import json
import sys

# Command or menu: icon names without "ic_fluent_" and size, the first that exists.
ICONS = """
new document
new-presentation slide_add document_add
new-design slide_add document_add
slide-new slide_add document_add
slide-duplicate copy document_copy
slide-delete dismiss document_dismiss
slide-hide slide_hide document_hide
slide-up arrow_up chevron_up
slide-down arrow_down chevron_down
slide-first arrow_up chevron_up
slide-last arrow_down chevron_down
object-duplicate copy document_copy
object-edit-text text_t text
object-group group shapes
object-ungroup shapes group
object-regroup group shapes
object-front arrow_up chevron_up
object-back arrow_down chevron_down
object-forward arrow_up chevron_up
object-backward arrow_down chevron_down
rotate-left arrow_undo arrow_rotate_counterclockwise
rotate-right arrow_redo arrow_rotate_clockwise
flip-horizontal arrow_swap flip_horizontal
flip-vertical arrow_swap flip_vertical
align-object-left text_align_left align_left
align-object-center text_align_center align_center
align-object-right text_align_right align_right
align-object-top align_top text_align_top
align-object-middle align_center_vertical text_align_center
align-object-bottom align_bottom text_align_bottom
spread-across arrow_autofit_width arrow_autofit
spread-down arrow_autofit_height arrow_autofit
open folder_open
save save
save-as save_edit save_copy
save-docx document_text
save-pptx slide_add document_add
export-pdf document_pdf
print print
close-document dismiss
options settings
paste clipboard_paste
cut cut
copy copy
paste-plain clipboard_text_ltr clipboard_text
paste-contents clipboard_paste
format-painter paint_brush
copy-format paint_brush_arrow_down paint_brush
paste-format paint_brush_arrow_up paint_brush
undo arrow_undo
redo arrow_redo
grow font_increase
shrink font_decrease
clear-format text_clear_formatting
strikeout text_strikethrough
subscript text_subscript
superscript text_superscript
font-dialog text_font_info text_font
change-case text_change_case
case-sentence text_case_title
case-lower text_case_lowercase
case-upper text_case_uppercase
case-title text_case_title
case-toggle text_change_case
text-effects text_effects
text-shadow text_effects
text-outline text_effects
font-color text_color
highlight highlight
bullets text_bullet_list text_bullet_list_ltr
numbering text_number_list_ltr
multilevel text_bullet_list_tree
list-numbers text_number_list_ltr
list-letters text_number_list_ltr
list-roman text_number_list_ltr
list-symbols text_bullet_list_tree
list-none dismiss
outdent text_indent_decrease_ltr text_indent_decrease
indent text_indent_increase_ltr text_indent_increase
sort arrow_sort
sort-ascending text_sort_ascending arrow_sort_down
sort-descending text_sort_descending arrow_sort_up
formatting-marks text_paragraph
align-left text_align_left
align-center text_align_center
align-right text_align_right
align-justify text_align_justify
line-spacing text_line_spacing
line-single text_line_spacing
line-115 text_line_spacing
line-15 text_line_spacing
line-double text_line_spacing
space-before-toggle arrow_fit
space-after-toggle arrow_fit
shading paint_bucket
borders border_all
border-bottom border_bottom
border-top border_top
border-left border_left
border-right border_right
border-all border_all
border-none border_none
paragraph-dialog text_paragraph_direction text_paragraph
style-normal text_t
style-heading1 text_header_1
style-heading2 text_header_2
style-heading3 text_header_3
style-title text_title text_header_1
style-subtitle text_t
style-quote text_quote
find search
replace arrow_swap
goto arrow_right
select-all select_all_on
page-break document_page_break
blank-page document_add
table-size table
table table
table-dialog table_add
picture image
shapes shapes
shape-rectangle rectangle_landscape square
shape-ellipse oval circle
shape-line line
link link
bookmark bookmark
comment comment_add
header document_header
footer document_footer
page-number document_page_number number_symbol
page-number-bottom document_footer
page-number-top document_header
text-box textbox
date-time-menu calendar
date-short calendar_today
date-field calendar_sync
time-field clock
drop-cap text_field text_t
symbol math_symbols
formula autosum math_formula
watermark drop
watermark-remove dismiss
page-color color_background color
page-border-box document_border border_outside
page-border-none border_none
paragraph-spacing text_line_spacing
docspacing-none text_line_spacing
docspacing-compact text_line_spacing
docspacing-normal text_line_spacing
docspacing-open text_line_spacing
margins document_margins
margins-normal document_margins
margins-narrow document_margins
margins-moderate document_margins
margins-wide document_margins
margins-custom document_margins
orientation orientation
portrait document_portrait document
landscape document_landscape
paper resize
paper-a4 document
paper-a5 document
paper-letter document
paper-legal document
paper-more resize
columns text_column_three text_column_two
columns-1 text_column_one text_align_justify
columns-2 text_column_two
columns-3 text_column_three
breaks document_page_break
column-break document_page_break
line-break arrow_enter_left arrow_enter
line-numbers number_symbol
linenumbers-on number_symbol
linenumbers-off dismiss
hyphenation text_hanging subtract
hyphenation-on text_hanging subtract
hyphenation-off dismiss
bring-front position_to_front
send-back position_to_back
align-objects align_left
object-left align_left
object-center align_center_horizontal
object-right align_right
wrap-top-bottom text_wrap
wrap-square text_wrap
wrap-behind layer text_wrap
contents text_bullet_list_square document_bullet_list
contents-title text_t
update-index arrow_sync
footnote text_footnote
endnote text_footnote
next-footnote arrow_next text_footnote
caption image_alt_text
figure-index document_bullet_list
index-mark tag
index-insert book_letter book
spelling text_grammar_checkmark text_proofing_tools
word-count text_word_count
language local_language
author person
previous-comment comment_arrow_left arrow_previous
next-comment comment_arrow_right arrow_next
delete-comments comment_dismiss
show-comments comment_multiple comment
track-changes document_edit
show-changes eye
accept checkmark_circle
reject dismiss_circle
previous-change arrow_previous
next-change arrow_next
accept-all checkmark_circle
reject-all dismiss_circle
compare document_split_hint document_copy
zoom-menu zoom_in
zoom-in zoom_in
zoom-out zoom_out
zoom-100 zoom_fit
zoom-50 zoom_out
zoom-150 zoom_in
zoom-200 zoom_in
fit-width auto_fit_width arrow_autofit_width
fit-slide auto_fit_width arrow_autofit_width
one-page document_one_page
new-window window_new
navigation navigation
toggle-ribbon panel_top_contract chevron_up
ruler ruler
dark-mode dark_theme weather_moon
command-search search
rows-above table_insert_row table_stack_above
rows-below table_insert_row table_stack_below
columns-left table_insert_column table_stack_left
columns-right table_insert_column table_stack_right
delete-rows table_delete_row
delete-columns table_delete_column
delete-table table_dismiss
select-menu cursor
select-cell table_cell_edit table_simple
select-row table_stack_above table_simple
select-column table_stack_left table_simple
select-table table_simple
merge-cells table_cells_merge
split-cells table_cells_split
split-table split_vertical table_cells_split
autofit table_resize_column arrow_autofit_width
distribute-rows arrow_autofit_height
distribute-columns arrow_autofit_width
cell-top align_top
cell-middle align_center_vertical
cell-bottom align_bottom
repeat-header table_freeze_row table
table-to-text table_switch text_t
table-sum autosum math_formula
table-styles-menu table_settings table
tablestyle-grid table
tablestyle-academic table
tablestyle-blue table
tablestyle-elegant table
tablestyle-financial table
table-borders-all border_all
table-borders-outer border_outside border_all
table-borders-none border_none
cell-shading paint_bucket
tab-file document

slide-reset arrow_reset arrow_undo
slide-layout slide_layout
layout-title slide_text
layout-content slide_content
layout-two layout_column_two text_column_two
layout-title-only slide_text
layout-blank document
layout-center text_align_center
layout-one-two layout_column_three text_column_three
layout-two-one layout_column_three text_column_three
layout-over layout_row_two text_column_one
layout-four slide_grid grid
layout-six slide_grid apps
slide-shadow circle_shadow text_t
slide-clear-format eraser text_t
text-top align_top
text-middle align_center_vertical
text-bottom align_bottom
level-up text_indent_decrease_ltr text_indent_decrease
level-down text_indent_increase_ltr text_indent_increase
lines-one text_line_spacing
lines-half text_line_spacing
lines-two text_line_spacing
chart chart_multiple
arrange align_left
shapes-merge shape_union shapes
object-shadow square_shadow shape_organic
slide-size slide_size
slide-size-standard document_landscape slide_size
slide-size-wide document_width slide_size
slide-size-custom slide_settings slide_size
slide-background color_background color
slide-background-all color_background document
slide-footer document_footer
object-size resize arrow_autofit_width
object-fill color_fill paint_bucket
object-outline line_style line
line-width line_style line
transparency drop color_fill
text-align-vertical align_center_vertical
view-notes note document_text
view-notes-page note document_text
grid-visible grid slide_grid
guides-visible style_guide grid
view-normal document_one_page
view-sorter slide_grid grid
view-master slide_settings slide_layout
master-close chevron_left arrow_left
show-start play_circle slide_play
show-here play slide_play
show-presenter presenter video_person
shape-round-rectangle square_hint rectangle_landscape
shape-quadrat square
shape-round-quadrat square_hint square
shape-circle circle oval
shape-isosceles-triangle triangle
shape-right-triangle triangle_right triangle
shape-trapezoid shape_organic shapes
shape-diamond diamond
shape-parallelogram shape_organic shapes
shape-pentagon pentagon
shape-hexagon hexagon
shape-octagon shape_organic shapes
shape-cross add shapes
shape-ring circle oval
shape-block-arc shape_organic shapes
shape-circle-pie data_pie chart_multiple
shape-can spray_can database
shape-cube cube
shape-paper document
shape-frame frame
shape-right-arrow arrow_right
shape-left-arrow arrow_left
shape-up-arrow arrow_up
shape-down-arrow arrow_down
shape-left-right-arrow arrow_swap arrow_left
shape-up-down-arrow arrow_sort arrow_up
shape-quad-arrow arrow_move shapes
shape-chevron chevron_right
shape-pentagon-right pentagon chevron_right
shape-striped-right-arrow arrow_right shapes
shape-notched-right-arrow arrow_right shapes
shape-circular-arrow arrow_repeat_all arrow_redo
shape-smiley emoji emoji_laugh
shape-sun weather_sunny
shape-moon weather_moon
shape-lightning flash
shape-heart heart
shape-flower shape_organic shapes
shape-cloud cloud
shape-forbidden prohibited
shape-puzzle puzzle_piece
shape-left-bracket mention_brackets code
shape-right-bracket mention_brackets code
shape-left-brace braces code
shape-right-brace braces code
shape-flowchart-process flowchart
shape-flowchart-decision branch flowchart
shape-flowchart-data document_data flowchart
shape-flowchart-document document_text flowchart
shape-flowchart-terminator flowchart
shape-flowchart-preparation flowchart
shape-flowchart-manual-input text_t flowchart
shape-flowchart-connector branch flowchart
shape-star4 star
shape-star5 star
shape-star6 star
shape-star8 star
shape-star12 star
shape-star24 star
shape-bang star_add star
shape-vertical-scroll dual_screen_vertical_scroll document_text
shape-horizontal-scroll document_width document_text
shape-signet certificate ribbon
shape-rectangular-callout chat
shape-round-rectangular-callout chat_multiple chat
shape-round-callout chat_bubbles_question chat
shape-cloud-callout cloud chat
line-quarter line_horizontal_1 line
line-half line_horizontal_1 line
line-three-quarter line_horizontal_3 line
line-one line_horizontal_3 line
line-one-half line_horizontal_4 line
line-two-quarter line_horizontal_4 line
line-three line_horizontal_5 line
line-four-half line_horizontal_5 line
line-six line_style line
transparency-0 drop color_fill
transparency-15 drop color_fill
transparency-30 drop color_fill
transparency-50 drop color_fill
transparency-65 drop color_fill
transparency-80 drop color_fill
transparency-95 drop color_fill
transition slide_transition
transition-none slide_hide slide_transition
transition-fade slide_transition eye
transition-black slide_transition weather_moon
transition-push arrow_right slide_transition
transition-push-up arrow_up slide_transition
transition-wipe slide_transition arrow_right
transition-cut cut slide_transition
transition-split split_vertical slide_transition
transition-uncover eye slide_transition
transition-cover panel_right_contract slide_transition
transition-dissolve grid_dots slide_transition
transition-checkerboard table_checker grid
transition-random-bars arrow_shuffle slide_transition
transition-blinds panel_right_contract slide_transition
transition-clock clock slide_transition
transition-shape shape_organic slide_transition
transition-box box slide_transition
transition-comb line_style slide_transition
transition-all arrow_repeat_all slide_transition
transition-timing clock slide_transition
animation-appear eye
animation-fade eye_tracking eye
animation-wipe slide_transition
animation-none eye_off
animation-pane panel_right re_order_dots_horizontal
animation-timing clock animation
animation-earlier arrow_previous previous
animation-later arrow_next next
"""

codes = json.load(open(sys.argv[1], encoding="utf-8"))
rows, missing = [], []
for line in ICONS.split("\n"):
    if not line:
        continue
    key, *names = line.split()
    for name, size in ((n, s) for n in names for s in (20, 24, 16, 28, 32)):
        code = codes.get(f"ic_fluent_{name}_{size}_regular")
        if code:
            rows.append(f'    ("{key}", \'\\u{{{code:x}}}\'), // {name}')
            break
    else:
        missing.append(key)
out = """// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Written by tools/glyphs.py. The icons are Microsoft's Fluent System Icons,
// under the MIT licence in assets/.

pub const GLYPHS: &[(&str, char)] = &[
""" + "\n".join(rows) + "\n];\n"
open("crates/app/src/glyphs.rs", "w", encoding="utf-8", newline="\n").write(out)
print(len(rows), "icons; missing:", missing)
