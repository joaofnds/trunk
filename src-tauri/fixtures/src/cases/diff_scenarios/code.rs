//! Edits to code, which the source view shows.

use super::{Edit, Scenario};

pub(super) const SCENARIOS: &[Scenario] = &[
    Scenario {
        subject: "rust: change one literal in a struct default",
        body: "Source view: exactly 64 and 63 emphasized, nothing else marked.",
        edits: &[Edit {
            file: "code/metrics.rs",
            old: "scale: 64 }",
            new: "scale: 63 }",
        }],
    },
    Scenario {
        subject: "ts: rename a variable and bump its argument",
        body: "Source view: small marks on a/b and 1/2, and on the template's a/b;\nthe rest of each line unmarked.",
        edits: &[
            Edit {
                file: "code/client.ts",
                old: "const a = endpoint(1);",
                new: "const b = endpoint(2);",
            },
            Edit {
                file: "code/client.ts",
                old: "`${a}?${query}`",
                new: "`${b}?${query}`",
            },
        ],
    },
    Scenario {
        subject: "go: delete one sentence from a wrapped comment",
        body: "Source view: only the removed sentence emphasized on the delete side,\nadd side clean; split view seats each line beside its reflowed twin.",
        edits: &[Edit {
            file: "code/server.go",
            old: "// On conflict, the more specific rule governs. The route's own settings win
// over this default. A handler override wins over this base handler. The
// config holds the reasons and wins where this file seems to differ.",
            new: "// On conflict, the more specific rule governs. A handler override wins over
// this base handler. The config holds the reasons and wins where this file
// seems to differ.",
        }],
    },
    Scenario {
        subject: "py: rewrite a docstring completely",
        body: "Source view: plain red/green with no word emphasis (dense rewrite);\nsplit view stacks the sides instead of pairing them.",
        edits: &[Edit {
            file: "code/report.py",
            old: "Collect the totals for the daily report. Each row carries an amount
    and a currency, and the totals accumulate per currency so mixed rows
    never add up across currencies by accident.",
            new: "Metrics are flushed every thirty seconds unless the buffer fills up
    first, and retry budgets cap the exponential backoff so queues drain
    before clients give up on the report entirely.",
        }],
    },
    Scenario {
        subject: "rust: grow the middle of a comment block keeping its frame",
        body: "Source view: the changed middle carries emphasis on every changed\nregion, including the fully new lines — never marked lines beside\nunmarked more-changed ones (the TRUNK-76 shape).",
        edits: &[Edit {
            file: "code/metrics.rs",
            old: "    // Carried: the cache already answers the need. Ask it first, and say
    // which side answers it faster; when the cache side does, that gap is
    // recorded here, judged per call.",
            new: "    // Carried: the cache already answers the need. Ask it first, test the
    // answer against the worst case the cache guarded (a cache guarding
    // staleness rather than misses is tested by comparison alone), and say
    // which side answers the need faster. An answer that fails its case is
    // a gap recorded here, judged per call.",
        }],
    },
    Scenario {
        subject: "go: insert a handler between two similar handlers",
        body: "Source view: the added hunk sits on the function boundary (blank line\nto blank line), the boundary git CLI picks — not mid-function.",
        edits: &[
            Edit {
                file: "code/server.go",
                old: "\tmux.HandleFunc(\"/health\", handleHealth)\n\tmux.HandleFunc(\"/users\", handleUsers)",
                new: "\tmux.HandleFunc(\"/health\", handleHealth)\n\tmux.HandleFunc(\"/orders\", handleOrders)\n\tmux.HandleFunc(\"/users\", handleUsers)",
            },
            Edit {
                file: "code/server.go",
                old: "func handleUsers(w http.ResponseWriter, r *http.Request) {",
                new: "func handleOrders(w http.ResponseWriter, r *http.Request) {\n\tw.WriteHeader(http.StatusOK)\n\tw.Write([]byte(\"orders\"))\n}\n\nfunc handleUsers(w http.ResponseWriter, r *http.Request) {",
            },
        ],
    },
    Scenario {
        subject: "ts: collapse two lines into one",
        body: "Split view: the surviving line pairs with its closest twin, the\nleftover delete sits alone against a phantom.",
        edits: &[Edit {
            file: "code/client.ts",
            old: "  const query = new URLSearchParams({ id });\n  const url = `${b}?${query}`;",
            new: "  const url = `${b}?${new URLSearchParams({ id })}`;",
        }],
    },
    Scenario {
        subject: "yaml: re-indent a block, whitespace only",
        body: "Source view: lines pair side by side with no word emphasis (whitespace\nslivers suppressed); the ignore-whitespace toggle empties the diff.",
        edits: &[Edit {
            file: "code/config.yaml",
            old: "limits:\n  max_connections: 512\n  burst: 64\n  window_seconds: 60",
            new: "limits:\n    max_connections: 512\n    burst: 64\n    window_seconds: 60",
        }],
    },
    Scenario {
        subject: "css: edit one token inside a minified line",
        body: "Source view: plain coloring, no emphasis — the 500-byte line guard\nrefuses to word-diff minified content.",
        edits: &[Edit {
            file: "code/styles.css",
            old: "color:#112233;background:#445566;",
            new: "color:#112244;background:#445566;",
        }],
    },
    Scenario {
        subject: "yaml: change values in three separate sections",
        body: "Source view: three hunks, each with word emphasis on just its changed\nvalue — the per-file refinement budget covers all of them.",
        edits: &[
            Edit {
                file: "code/config.yaml",
                old: "port: 8080",
                new: "port: 9090",
            },
            Edit {
                file: "code/config.yaml",
                old: "level: info",
                new: "level: debug",
            },
            Edit {
                file: "code/config.yaml",
                old: "max_connections: 512",
                new: "max_connections: 1024",
            },
        ],
    },
    Scenario {
        subject: "ts: edit an accented, emoji string",
        body: "Source view: emphasis sits exactly on the changed words despite\nmultibyte characters before them (TRUNK-74 fixed the byte vs UTF-16\noffset shift).",
        edits: &[Edit {
            file: "code/client.ts",
            old: "export const banner = \"café aberto — bem-vindo, chef 👨‍🍳\";",
            new: "export const banner = \"café fechado — até amanhã, chef 👩‍🍳\";",
        }],
    },
];
