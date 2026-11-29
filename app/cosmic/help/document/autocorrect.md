---
id: autocorrect
title: AutoCorrect
area: document
keywords: autocorrect, auto correct, smart correct, typo, teh, two capitals, smart quotes, curly quotes, dash, replace as you type
see_also: spell-as-you-type, glossary, preferences
context: command:AutoCorrect
---
AutoCorrect puts common typing mistakes right as you finish a word, such as "teh" to "the".

## When it acts

A word is checked when you type a space, Enter, or one of `. , ; : ! ? )` after it. Only what you type is changed: not pasted, imported, or earlier text, and not what you type in dialogs or the find bar.

The status bar says what changed. Press **Ctrl+Z** straight away to get back what you typed; that word is then left as it is.

## Setting it up

Choose **Tools › AutoCorrect…**, which opens **Preferences › AutoCorrect**.

- **AutoCorrect** turns the whole feature on or off. It is on at first.
- **Replace from the list** (on).
- **Fix two capitals** (on): "THe" becomes "The". Plurals such as "IDs" and units such as "MHz" stay.
- **Start sentences with a capital** (off): abbreviations such as "e.g." can make it guess wrong.
- **Curly quotes and dashes** (off): quotes curl as you type them, and two hyphens become a dash.

## The list

To add an entry, type the word under **Replace** and its replacement under **With**, then press **Add** or Enter. A word selected in the document is filled in for you. The word to replace cannot hold a space or end in punctuation. A replacement keeps the case you type: "teh", "Teh", and "TEH" become "the", "The", and "THE".

Your entries come first and work in every language. The built-in ones are a short English list and are used only in documents whose language is English; switch off any you do not want. **Find in the list** narrows what is shown.

## What is left alone

Protected text, table cells that hold a formula, words with digits, web and e-mail addresses, file paths, a word you moved the caret to, and a word that names a [glossary](glossary) record. The curly quotes rule does not change quotes already in the text.
