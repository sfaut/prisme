# Markdown of the notebooks

A Markdown cell takes the [syntax of GitHub](https://docs.github.com/en/get-started/writing-on-github/getting-started-with-writing-and-formatting-on-github/basic-writing-and-formatting-syntax). This page shows how to write each form, then what differs from GitHub.

To add a cell, point between two cells and choose **Markdown**. Three buttons in its header show its code, its code beside its preview, or its rendering alone. **Exécuter** (Run), or **Ctrl+Enter**, goes to the rendering.

## Text

| To write | Type |
|---|---|
| **Bold** | `**text**` or `__text__` |
| *Italic* | `*text*` or `_text_` |
| ***Bold and italic*** | `***text***` |
| ~~Struck through~~ | `~~text~~` or `~text~` |
| Subscript, superscript | `H<sub>2</sub>O`, `x<sup>2</sup>` |
| Underlined | `<ins>text</ins>` |
| A key of the keyboard | `<kbd>Ctrl</kbd>` |
| `Code` in a line | `` `code` `` |
| A character as it is | a backslash before it: `\*` |

A blank line starts a new paragraph. For a line break inside a paragraph, end the line with two spaces, a backslash or `<br>`.

## Headings

One to six `#`, then a space:

```markdown
# Title of the report
## Section
### Subsection
```

## Lists

```markdown
- An item
- Another
  - Below the other: two more spaces

1. First
2. Second
```

`*` and `+` work as `-`. A task list has a box before each item, checked by an `x`:

```markdown
- [x] Import the sales
- [ ] Check the returns
```

The boxes are changed in the code of the cell, not in its rendering.

## Quotes

```markdown
> A quote,
> on two lines.
```

## Alerts

Five kinds of framed text, each with its color, its icon and its title, written in the language of the interface:

```markdown
> [!NOTE]
> Useful information, even in a quick reading.
```

| Marker | Use |
|---|---|
| `[!NOTE]` | Useful information |
| `[!TIP]` | Advice to do something better or more easily |
| `[!IMPORTANT]` | What must be known to succeed |
| `[!WARNING]` | What needs attention at once, to avoid a problem |
| `[!CAUTION]` | Risk or bad outcome of an action |

Type `[!` at the start of a line: the editor offers the five kinds. **Enter** writes the marker of the one chosen and starts the line of its text. Each line of the alert starts with `>`, blank lines included:

```markdown
> [!WARNING]
> The sales of December are incomplete.
>
> The last import is that of the 26th.
```

The marker is alone on the first line of its quote. An alert goes neither in a list nor in another quote.

## Links and images

```markdown
[Prisme](https://github.com/sfaut/prisme)
https://github.com/sfaut/prisme
![Description of the image](https://example.com/chart.png)
```

An address alone becomes a link. A link to a heading of the same cell takes its text in lowercase, its spaces as hyphens and without punctuation:

```markdown
[See the returns](#returns-of-december)

## Returns of December
```

## Tables

```markdown
| Country | Sales | Share |
|:--------|------:|:-----:|
| France  | 1,204 | 62%   |
| Spain   |   738 | 38%   |
```

The colons of the second line align a column: `:--` on the left, `:-:` in the center, `--:` on the right. The columns of the code need not line up. A `|` inside a cell is written `\|`.

## Code

Three backquotes before and after keep the text as it is:

````markdown
```sql
SELECT country, sum(total)
FROM sales
GROUP BY country
```
````

The code is shown without syntax colors. To run a query, use a SQL cell.

## Footnotes

```markdown
The amounts are without taxes[^1].

[^1]: Taxes are those of the country of the customer.
```

The notes are gathered at the end of the cell, whatever their place in the code.

## Emojis, colors and rules

- An emoji goes by its name: `:rocket:`, `:warning:`, `:white_check_mark:`.
- A color in code, `` `#0969DA` ``, `` `rgb(9, 105, 218)` `` or `` `hsl(212, 92%, 45%)` ``, gets its sample.
- Three hyphens alone on a line, after a blank one, draw a horizontal rule.

## HTML

HTML goes among the Markdown, for example a part to unfold:

```markdown
<details>
<summary>Details of the computation</summary>

The **Markdown** works here too, after a blank line.

</details>
```

A comment, `<!-- to check -->`, is not shown. Scripts, forms and styles (`<style>`, `style="…"`) are removed. For a text with its own styles, use an HTML cell.

## What differs from GitHub

- What belongs to the site of GitHub stays plain text: mentions (`@name`), references to a ticket (`#12`) or to a commit.
- A link or an image needs its whole address: there is no repository to read a relative path from.
- The code has no syntax colors.
