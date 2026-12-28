use super::{Edit, Scenario};

pub(super) const SCENARIOS: &[Scenario] = &[
    Scenario {
        subject: "md: delete one sentence from a hard-wrapped paragraph",
        body: "Rendered view: only the removed sentence struck; the rewrapped rest\ncarries no marks. Source view: same, plus reflow pairing.",
        edits: &[Edit {
            file: "docs/guide.md",
            old: "Keep file names, symbols, and code out of the reply. They only say where
something is, and the reader would have to open a file to follow them. Say
what the finding means. The card holds the proof.",
            new: "Keep file names, symbols, and code out of the reply. Say what the finding
means. The card holds the proof.",
        }],
    },
    Scenario {
        subject: "md: rewrite a sentence keeping the paragraph frame",
        body: "Merged rendered view: one struck run and one inserted run per rewritten\nregion, separated by a space — no word-by-word jammed pairs (the\nTRUNK-77 shape).",
        edits: &[Edit {
            file: "docs/guide.md",
            old: "A question about the state of work gets the position now, never the story of
how it got there. What blocks it, the one thing worth doing, what the rest
waits on. Retelling the record is the failure this style exists to stop.",
            new: "Every reply states the position now, never the story of how it got there.
Asked about the state of work: what blocks it, the one thing worth doing,
what the rest waits on. Retelling the record is the failure this style
exists to stop.",
        }],
    },
    Scenario {
        subject: "md: rewrap a paragraph without changing words",
        body: "Rendered view: nothing visibly changed (same words, new wrap).\nSource view: the reflowed lines pair with their twins, no emphasis.",
        edits: &[Edit {
            file: "docs/guide.md",
            old: "State a finding as fact. No headline in front of it, and no account of how or
when you found it. When there are several findings, the one with the biggest
consequence comes first, stated as what it would have cost.",
            new: "State a finding as fact. No headline in front of it, and no
account of how or when you found it. When there are several findings,
the one with the biggest consequence comes first, stated as what it
would have cost.",
        }],
    },
    Scenario {
        subject: "md: rewrite a paragraph completely",
        body: "Rendered view: full before/after wash, no word marks (dense rewrite);\nthe merged view keeps the before and after copies for this block.",
        edits: &[Edit {
            file: "docs/guide.md",
            old: "The quick brown fox jumps over the lazy dog near the river bank today, while
the server configuration lives in a YAML file loaded at startup by the daemon
and metrics accumulate quietly in the background.",
            new: "Retry budgets cap exponential backoff so queues drain before clients give
up, and every dashboard tile answers one question about the last five
minutes without a single shared counter between them.",
        }],
    },
    Scenario {
        subject: "md: edit one clause inside a bullet",
        body: "Rendered view: del/ins marks on exactly the changed clause inside the\nCarried bullet; the other bullets carry no tint.",
        edits: &[Edit {
            file: "docs/reference.md",
            old: "Cite where, and say which\n  side answers it better; a difference is a gap judged under Import.",
            new: "Cite where, test the\n  citation against its worst case; a difference is a gap judged under Import.",
        }],
    },
    Scenario {
        subject: "md: delete one bullet and insert another",
        body: "Rendered view: the removed bullet tinted red as a whole item, the new\nbullet green as a whole item — item tint, not word marks.",
        edits: &[Edit {
            file: "docs/reference.md",
            old: "- **Import**: name the failure or gap observed here that the mechanism
  answers. A gap we can show today qualifies.
- **Declined**: everything else, with the reason recorded on the card.",
            new: "- **Declined**: everything else, with the reason recorded on the card.
- **Unverified**: only running the code could settle it; say why reading
  the files cannot.",
        }],
    },
    Scenario {
        subject: "md: edit a table cell and its header",
        body: "Rendered view: word marks inside just the changed header cell and the\nchanged value cell; the rest of the table untouched, one header row.",
        edits: &[
            Edit {
                file: "docs/reference.md",
                old: "| limit | value | applies to |",
                new: "| limit | value | scope |",
            },
            Edit {
                file: "docs/reference.md",
                old: "| max connections | 512 | server |",
                new: "| max connections | 1024 | server |",
            },
        ],
    },
    Scenario {
        subject: "md: change a heading",
        body: "Rendered view: word marks on the changed word inside the heading.",
        edits: &[Edit {
            file: "docs/reference.md",
            old: "## Limits",
            new: "## Budgets",
        }],
    },
    Scenario {
        subject: "md: edit fenced code in rust, ts, and python",
        body: "Rendered view: in each code block the changed line stands as it was above how\nit is, both tinted with the changed word marked.",
        edits: &[
            Edit {
                file: "docs/reference.md",
                old: "    value * 64.0",
                new: "    value * 63.0",
            },
            Edit {
                file: "docs/reference.md",
                old: "export const retries = 5;",
                new: "export const retries = 7;",
            },
            Edit {
                file: "docs/reference.md",
                old: "    return max(seconds, 60)",
                new: "    return max(seconds, 90)",
            },
        ],
    },
    Scenario {
        subject: "md: edit code inside a list item",
        body: "Rendered view: the list item's code block changes without fabricated\nspaces in the code (the TRUNK-79 territory: marks inside pre reached\nthrough a container leaf).",
        edits: &[Edit {
            file: "docs/reference.md",
            old: "   just check --verbose",
            new: "   just check --quiet",
        }],
    },
    Scenario {
        subject: "md: unbold a phrase, formatting only",
        body: "Rendered view: the item keeps a wash/tint (markup-only change);\nno del/ins word marks, since no visible words changed.",
        edits: &[Edit {
            file: "docs/reference.md",
            old: "compare the totals against **the stored baseline** before shipping",
            new: "compare the totals against the stored baseline before shipping",
        }],
    },
    Scenario {
        subject: "md: edit inline code and a link target",
        body: "Rendered view: word marks on the inline code change; the link's text is\nunchanged while its destination moved — the change should still be\nvisible, not silent.",
        edits: &[
            Edit {
                file: "docs/reference.md",
                old: "with `mise install` and wait",
                new: "with `mise run setup` and wait",
            },
            Edit {
                file: "docs/reference.md",
                old: "[dashboard](https://example.com/dash)",
                new: "[dashboard](https://example.com/metrics)",
            },
        ],
    },
    Scenario {
        subject: "md: edit a blockquote",
        body: "Rendered view: word marks on the inserted word inside the quote block.",
        edits: &[Edit {
            file: "docs/reference.md",
            old: "> The quote block stays calm and unchanged while everything around it moves,",
            new: "> The quote block stays calm and mostly unchanged while everything around it\n> moves,",
        }],
    },
    Scenario {
        subject: "md: edit accented prose and a markdown fence",
        body: "Rendered view: marks sit on the changed accented words (multibyte\noffsets), and the markdown fence renders as code — its bullet edit shows\nas a code change, not as a rendered list.",
        edits: &[
            Edit {
                file: "docs/i18n.md",
                old: "depois disso só têm efeito após o reinício do serviço — não há recarga quente.",
                new: "depois disso já têm efeito imediatamente, sem reinício — a recarga é quente.",
            },
            Edit {
                file: "docs/i18n.md",
                old: "- segundo item",
                new: "- segundo item editado",
            },
        ],
    },
    Scenario {
        subject: "md: change a heading's level",
        body: "Rendered view: the old heading above the new one, each at its own size,\nsince the words are the same and only the size shows the change.",
        edits: &[Edit {
            file: "docs/reference.md",
            old: "## Snippets",
            new: "### Snippets",
        }],
    },
    Scenario {
        subject: "md: turn a bulleted list into a numbered one",
        body: "Rendered view: the old list with its bullets above the new list with its\nnumbers, since one list can show only one of the two.",
        edits: &[
            Edit {
                file: "docs/reference.md",
                old: "- **Carried**",
                new: "1. **Carried**",
            },
            Edit {
                file: "docs/reference.md",
                old: "- **Declined**",
                new: "2. **Declined**",
            },
            Edit {
                file: "docs/reference.md",
                old: "- **Unverified**",
                new: "3. **Unverified**",
            },
        ],
    },
];
