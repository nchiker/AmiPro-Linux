---
id: preferences-general
title: Preferences, General page
area: reference
keywords: save new documents as, preferred format, undo levels, recent files, default style sheet, bak, backup, update check, recovery interval
see_also: preferences, crash-recovery, updates, saving-files
---
The General page holds these settings, in sections.

## New documents

- **Default style sheet**: a file name such as `_DEFAULT.STY`. A new blank document starts from it when a style-sheet folder holds it, and File › New… selects it until you use another sheet.
- **Paper without a style sheet**: Letter or A4, for a new blank document when the default sheet is not found. A style sheet's own page layout comes first.
- **Save new documents as**: Ami Pro (.SAM, the default), Native (.amipro), or Markdown (.md). A document with no file yet is offered that name and type in Save As; a document that already has a file keeps its own type. Markdown goes through Export's loss list before anything is written.

## Saving

- **Keep the original as NAME.SAM.bak**: the first save over an Ami Pro file keeps the old copy. See [Saving and Ami Pro files](saving-files).
- **Keep recovery copies while editing**, and, while it is on, how often to write one: 1, 2, 5, or 10 minutes. See [Crash recovery](crash-recovery).

## Editing

- **Measurement unit**: Inches (the first choice) or Centimetres. Lengths in dialogs, panels, and the rulers are shown in it, and a number you type without a unit is read in it; `in`, `"`, `cm`, `mm`, and `pt` always work. Changing it closes any open panel. Documents are not changed by it.
- **Undo levels** (1 to 1000): how many steps Undo can go back.
- **Recent files in the File menu** (0 to 9).

## Notes and glossary

- **Your initials on notes** and **Note colour**: the same settings as in the Notes panel.
- **Complete glossary names as you type**: the same switch as in the [Glossary](glossary) panel.

## Updates

- **Check for updates when the program starts**: at most once a day; see [Updates](updates).

A number you type outside its range is refused with a message showing the allowed range. The custom zoom is on the [View page](preferences-view).
