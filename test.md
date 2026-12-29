# Heading 1

## Heading 2

### Heading 3

#### Heading 4

##### Heading 5

###### Heading 6

Setext heading
--------------

## Inline styles

**Bold**, *italic*, ***bold italic***, ~~strikethrough~~ and `inline code`.

Escaped characters stay literal: \*not italic\* and \# not a heading.

## Links

- [Web link](https://commonmark.org)
- Bare URL: https://github.github.com/gfm/
- Autolink: <https://example.com>
- Email: <someone@example.com>
- [Another Markdown file](README.md)
- [A heading in another file](README.md#vim-mode)
- [Jump to tables](#tables)
- [Broken link](missing.md)

## Images

![Local image](src-tauri/icons/128x128.png)

![Missing image](nope.png)

![Remote image](https://example.com/remote.png)

## Lists

- Bullet
- Another bullet
  - Nested bullet
    - Third level

1. First
2. Second
   1. Nested number

- [x] Finished task
- [ ] Open task with **bold** and a [link](https://example.com)

## Quotes

> A single-line quote.

> A quote with **bold** and `code`.
>
> > A nested quote.

## Code

```ts
function greet(name: string): string {
  return `hello ${name}`; // template string
}
```

```rust
fn main() {
    let total: u32 = (1..=10).sum();
    println!("{total}");
}
```

```python
def squares(n):
    return [i * i for i in range(n)]
```

```sh
make run FILE=test.md
```

    An indented code block.

## Diagrams

```mermaid
flowchart LR
  A[Open file] --> B{Cursor inside?}
  B -- yes --> C[Show source]
  B -- no --> D[Draw diagram]
```

```mermaid
sequenceDiagram
  Editor->>Disk: save
  Disk-->>Editor: ok
```

## Tables

| Left      | Center | Right | Empty |
| :-------- | :----: | ----: | ----- |
| **bold**  | `code` |     1 |       |
| *italic*  |        |    22 |       |
| a \| pipe | [link](https://example.com) | 333 | x |

Press `Tab` in this messy one to align it:

|name|qty|
|-|-:|
|apples|3|
|a much longer item name|12000|

## Rules

Above the rule.

---

Below the rule.

## Stays as raw source

Footnote reference[^1] and a [reference link][ref].

[^1]: Footnotes are not rendered.

[ref]: https://example.com

Inline math $a^2 + b^2$ and <kbd>HTML tags</kbd> are not rendered.

> | a table | in a quote |
> | ------- | ---------- |
> | stays   | raw        |

## Long line and unicode

This is one very long line that should wrap softly inside the column without any horizontal scrolling, however wide or narrow you make the window, and it keeps going so that there is something to wrap: café, naïve, 日本語, emoji 🎉.
