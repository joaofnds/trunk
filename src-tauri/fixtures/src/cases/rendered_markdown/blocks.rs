use super::Defect;

pub(super) fn badge() -> Defect {
    Defect {
        file: "README.md",
        before: r"# Project

![badge](badge.png) A caption that will change, beside a badge that will not.

The paragraph below is here so the file has more than one block.
"
        .to_string(),
        added: r"docs: add a readme with a badge",
        after: r"# Project

![badge](badge.png) A caption that has now changed, beside a badge that did not.

The paragraph below is here so the file has more than one block.
"
        .to_string(),
        edited: r"docs: reword the caption beside the badge

Rendered view: the caption's words are marked, and the badge is NOT.
A struck-through badge duplicated beside itself is the defect (TRUNK-102).
The image renders once, unmarked.",
    }
}

pub(super) fn unbolded_item() -> Defect {
    Defect {
        file: "CHECKLIST.md",
        before: r"# Checklist

- run the **full** suite before pushing
- update the changelog
- tag the release
"
        .to_string(),
        added: r"docs: add a checklist with one bold phrase",
        after: r"# Checklist

- run the full suite before pushing
- update the changelog
- tag the release
"
        .to_string(),
        edited: r"docs: unbold a phrase, formatting only

Rendered view: the first item is shown as it was, in bold, above how it is now,
each carrying its tint, and NO del/ins word marks, since no visible word changed.
A plain list that reads identically to an unchanged one is the defect (TRUNK-101).",
    }
}

pub(super) fn quote_that_gains_a_paragraph() -> Defect {
    Defect {
        file: "GAINED.md",
        before: r"# Gained a paragraph

> - one
> - two
"
        .to_string(),
        added: r"docs: add a short quoted list",
        after: r"# Gained a paragraph

> - one
> - two
>
> and a closing thought
"
        .to_string(),
        edited: r"docs: append a paragraph to a quoted list

Rendered view: BOTH sides are on screen. The after side showing nothing at
all is the defect — the quote stops being a container, and a diff that reads
one side's structure for both blanks the new content.",
    }
}

pub(super) fn shapes_that_stay() -> Defect {
    Defect {
        file: "STABLE.md",
        before: r"# Stable

> A quoted paragraph of prose, which is not a container and must keep the
> whole-fragment path it has always taken.

A list item whose source wraps
across two lines without changing a word.

- alpha
- beta
"
        .to_string(),
        added: r"docs: add the shapes that must not change",
        after: r"# Stable

> A quoted paragraph of prose, which is not a container and must keep the
> whole-fragment path it has always chosen.

A list item whose source wraps across two lines without changing a word.

- alpha
- beta
"
        .to_string(),
        edited: r"docs: edit quoted prose and rewrap a paragraph

Rendered view, two things at once.

The quoted prose marks the changed word: it is prose, not a container, so
the words are struck and inserted and no tint appears.

The rewrapped paragraph moved no rendered word, so the word merge declines
and the before/after PAIR renders, both copies washed, with the note
'The source changed, but it renders the same' under them. Two
identical-looking copies plus that note is CORRECT: the note is what tells
the reader why they read the same. What would be wrong is a del/ins mark on
a word, or the note missing so the two copies say nothing.",
    }
}

pub(super) fn raw_html() -> Defect {
    Defect {
        file: "HTMLBLOCK.md",
        before: r"# Wrapped in raw HTML

<details>
<summary>An expandable section</summary>
The prose inside is what the reader came for.
It is wrapped in tags the renderer refuses to emit.
</details>

A closing paragraph outside the block.
"
        .to_string(),
        added: r"docs: add a raw-HTML section",
        after: r"# Wrapped in raw HTML

<details>
<summary>An expandable section</summary>
The prose inside is what the reader came for.
It is wrapped in tags the renderer will not emit.
</details>

A closing paragraph outside the block.
"
        .to_string(),
        edited: r"docs: edit prose inside a raw-HTML block

Rendered view: the block's SOURCE is on screen as a code block, and the one line
that changed stands as it was above how it is, each tinted with its words marked.

Sanitization strips raw HTML by design, so this block renders to nothing at
all. Showing the source is what puts the change in front of the reader. An
empty tinted block is the defect, and an empty block under the note
'The source changed, but it renders the same' is the same defect stating
the opposite of the truth: the content is exactly what changed.",
    }
}

pub(super) fn task_list() -> Defect {
    Defect {
        file: "TASKS.md",
        before: r"# Tasks

- [ ] draft the release notes
- [x] run the suite
- [ ] tag the release
"
        .to_string(),
        added: r"docs: add a task list",
        after: r"# Tasks

- [ ] draft the release notes carefully
- [x] run the suite
- [ ] tag the release
"
        .to_string(),
        edited: r"docs: edit one item of a task list

Rendered view: the first item's added word is marked, and the checkboxes
render on every item. No mark anywhere, or a missing merged copy, is the
defect (TRUNK-112) — a task item is an ordinary list item to the reader.",
    }
}

pub(super) fn image_alone() -> Defect {
    Defect {
        file: "DIAGRAM.md",
        before: r"# Diagram

![the first badge](badge.png)

A paragraph after the image, so it is not the file's only block.
"
        .to_string(),
        added: r"docs: add a page whose block is only an image",
        after: r"# Diagram

![the second badge](badge.png)

A paragraph after the image, so it is not the file's only block.
"
        .to_string(),
        edited: r"docs: swap the image on the diagram page

Rendered view: the image renders on both sides, in split and inline alike.
An image-only paragraph carries no text, so the emptiness test read it as
blank and the split columns showed `![alt](badge.png)` in a code box while
inline rendered the picture. Markdown source in place of the image is the
defect.",
    }
}
