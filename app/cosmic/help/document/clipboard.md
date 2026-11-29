---
id: clipboard
title: Cut, copy, paste, and delete
area: document
keywords: clipboard, cut, copy, paste, plain text, delete, ctrl+x, ctrl+c, ctrl+v, rtf, spreadsheet, cells, table, html
see_also: paste-special, undo-redo, pictures
context: command:Cut, command:Copy, command:Paste, command:PastePlainText, command:Delete
---
**Cut** (Ctrl+X) and **Copy** (Ctrl+C) take the selection to the desktop clipboard; Cut also removes it. **Paste** (Ctrl+V) inserts the clipboard at the caret, replacing a selection. **Delete** removes the selection, or the character after the caret.

## What Paste brings

Paste looks at what the clipboard holds. Formatted text (RTF) from another program keeps its character formatting; otherwise plain text is pasted. If the clipboard holds only an image, or a path or address of an image file, a picture is inserted instead.

## Pasting from a spreadsheet

Copy cells in a spreadsheet and press **Paste**.

- **In the main text** they become a new table, with lines around every cell. Bold, italic, underline, strikethrough, text colour, cell colour, alignment, line breaks in a cell, and merged cells come with them. This works when the spreadsheet puts a table on the clipboard as HTML (or as formatted text); tabbed text by itself stays text.
- **In a table** they fill the cells from the one the caret is in. A table in the text gains rows if it needs them. The table keeps its own lines; a cell's colour changes only if the copied cell had one. Cells are not merged in a table that already exists.

Text is set in the Table Text style. The spreadsheet's fonts, column widths, borders, and formulas are not copied; numbers arrive as the spreadsheet showed them. A web page selection with text around a table is pasted as ordinary text, as is a copy of more than 10,000 cells, 250 columns, or 4,000 rows.

To paste the cells as tabbed text, use **Paste as Plain Text**.

**Paste as Plain Text** (Ctrl+Shift+V) keeps just the characters and gives them the formatting at the caret.

If Paste finds nothing, the status bar says so; try again, since the desktop sometimes reports the clipboard a moment late.

To choose among the formats on the clipboard, use [Paste Special](paste-special). Each paste or cut is one undo step.
