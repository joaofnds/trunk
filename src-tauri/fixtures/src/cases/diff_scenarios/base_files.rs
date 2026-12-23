//! The files every scenario starts from.

use std::fmt::Write as _;

use crate::repo::Repo;

pub(super) fn write(repo: &mut Repo) {
    for (file, content) in FILES {
        repo.write(file, content);
    }
    repo.write("code/styles.css", &stylesheet());
}

/// One readable rule, and one long enough on its line to be left out of the word diff.
fn stylesheet() -> String {
    format!(
        ".card {{\n  border-radius: 6px;\n  padding: 12px;\n}}\n\n{}\n",
        minified_css()
    )
}

fn minified_css() -> String {
    let sides = ["top", "right", "bottom", "left"];
    let mut rules = String::new();
    for n in 0..12 {
        let side = sides[n % 4];
        write!(
            rules,
            "margin-{side}:0;padding-{side}:{n}px;border-{side}:1px solid #aabbcc;"
        )
        .expect("writing to a String cannot fail");
    }

    format!(".hero{{{rules}color:#112233;background:#445566;}}")
}

const FILES: &[(&str, &str)] = &[
    (
        "SCENARIO.md",
        r"# Case 6 — Diff rendering scenarios

One scenario per commit. Open this repo in Trunk, select a commit, open its
file, and check the commit body's expectation in the named view. Code
scenarios exercise the source view (word emphasis, split pairing, hunk
boundaries); markdown scenarios exercise the rendered view (copies and
merged styles) as well.

The working tree ends dirty on purpose:

- staged: `code/report.py` (one literal)
- unstaged: `code/metrics.rs` (one call) and `docs/guide.md` (one word)

Reset with `./build 02-diff-scenarios` from the repository root.
",
    ),
    (
        "code/metrics.rs",
        r"pub struct Metrics {
    samples: Vec<f64>,
    scale: u32,
}

impl Metrics {
    pub fn new() -> Self {
        Self { samples: Vec::new(), scale: 64 }
    }

    // Carried: the cache already answers the need. Ask it first, and say
    // which side answers it faster; when the cache side does, that gap is
    // recorded here, judged per call.
    pub fn push(&mut self, value: f64) {
        self.samples.push(value);
    }

    pub fn mean(&self) -> f64 {
        let sum: f64 = self.samples.iter().sum();
        sum / self.samples.len() as f64
    }
}
",
    ),
    (
        "code/client.ts",
        r#"import { endpoint, request } from "./http";

export function fetchUser(id: string): Promise<Response> {
  const a = endpoint(1);
  const query = new URLSearchParams({ id });
  const url = `${a}?${query}`;
  return request(url);
}

export const banner = "café aberto — bem-vindo, chef 👨‍🍳";
"#,
    ),
    (
        "code/server.go",
        "package main

import \"net/http\"

// On conflict, the more specific rule governs. The route's own settings win
// over this default. A handler override wins over this base handler. The
// config holds the reasons and wins where this file seems to differ.
func routes(mux *http.ServeMux) {
\tmux.HandleFunc(\"/health\", handleHealth)
\tmux.HandleFunc(\"/users\", handleUsers)
}

func handleHealth(w http.ResponseWriter, r *http.Request) {
\tw.WriteHeader(http.StatusOK)
\tw.Write([]byte(\"ok\"))
}

func handleUsers(w http.ResponseWriter, r *http.Request) {
\tw.WriteHeader(http.StatusOK)
\tw.Write([]byte(\"users\"))
}
",
    ),
    (
        "code/report.py",
        r#"def summary(rows):
    """Collect the totals for the daily report. Each row carries an amount
    and a currency, and the totals accumulate per currency so mixed rows
    never add up across currencies by accident."""
    totals = {}
    for row in rows:
        totals[row.currency] = totals.get(row.currency, 0) + row.amount
    return totals
"#,
    ),
    (
        "code/config.yaml",
        r"# Server section: bind address and request handling.
# Timeouts apply per request, not per connection.
server:
  host: 0.0.0.0
  port: 8080
  timeout_seconds: 30

# Logging section: structured output for the collector.
# The level applies to every module uniformly.
logging:
  level: info
  format: json

# Limits section: connection budgets for the listener.
# Burst rides on top of the steady-state cap.
limits:
  max_connections: 512
  burst: 64
  window_seconds: 60
",
    ),
    (
        "docs/guide.md",
        r"# Guide

Keep file names, symbols, and code out of the reply. They only say where
something is, and the reader would have to open a file to follow them. Say
what the finding means. The card holds the proof.

A question about the state of work gets the position now, never the story of
how it got there. What blocks it, the one thing worth doing, what the rest
waits on. Retelling the record is the failure this style exists to stop.

State a finding as fact. No headline in front of it, and no account of how or
when you found it. When there are several findings, the one with the biggest
consequence comes first, stated as what it would have cost.

The quick brown fox jumps over the lazy dog near the river bank today, while
the server configuration lives in a YAML file loaded at startup by the daemon
and metrics accumulate quietly in the background.
",
    ),
    (
        "docs/reference.md",
        r#"# Reference

## Verdicts

Every item ends with one of these verdicts, and the study is complete when
every item carries one:

- **Carried**: the corpus already answers the need. Cite where, and say which
  side answers it better; a difference is a gap judged under Import.
- **Import**: name the failure or gap observed here that the mechanism
  answers. A gap we can show today qualifies.
- **Declined**: everything else, with the reason recorded on the card.

## Limits

| limit | value | applies to |
| --- | --- | --- |
| max connections | 512 | server |
| burst | 64 | client |
| window | 60s | both |

## Snippets

```rust
fn scale(value: f64) -> f64 {
    value * 64.0
}
```

```ts
export const retries = 5;
export const backoff = "exponential";
```

```python
def window(seconds):
    return max(seconds, 60)
```

Steps to reproduce:

1. Install the toolchain with `mise install` and wait for it to finish.
2. Run the checks:

   ```bash
   just check --verbose
   ```

3. Read the summary in the terminal, then open the [dashboard](https://example.com/dash)
   and compare the totals against **the stored baseline** before shipping.

> The quote block stays calm and unchanged while everything around it moves,
> until the day it too gets edited.
"#,
    ),
    (
        "docs/i18n.md",
        r"# Internacionalização

A configuração é lida uma única vez na inicialização, e as alterações feitas
depois disso só têm efeito após o reinício do serviço — não há recarga quente.

Größenänderungen müssen über die Konfigurationsdatei erfolgen, damit die
Überwachung die Änderung sieht.

```markdown
# Exemplo

Uma lista dentro de um bloco de código:

- primeiro item
- segundo item
```
",
    ),
];
