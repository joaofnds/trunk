use std::ops::RangeInclusive;

use trunk_git::commit_id::CommitId;
use trunk_git::graph;

use crate::anchor::{Anchor, FileLines, Side};
use crate::follow::follow_while;
use crate::reviewdb::ids::ThreadId;
use crate::target::{Scope, Target};
use crate::test_review::{Comment, ReviewRepo, diff_lines, lines_of};

pub(crate) fn line(commit: CommitId, line: u32) -> Target {
    diff_lines(commit, lines_of("a.txt", line..=line))
}

pub(crate) fn line_before(commit: CommitId, line: u32) -> Target {
    diff_lines(
        commit,
        FileLines {
            side: Side::Old,
            ..lines_of("a.txt", line..=line)
        },
    )
}

pub(crate) fn whole_file(commit_oid: CommitId, lines: RangeInclusive<u32>) -> Target {
    Target::Diff {
        anchor: Anchor {
            commit_oid,
            lines: lines_of("a.txt", lines),
        },
        scope: Scope::WholeFile,
    }
}

impl ReviewRepo {
    pub(crate) fn comment_on_line(&self, commit: CommitId, number: u32) -> ThreadId {
        self.comment_on_code(line(commit, number))
    }

    pub(crate) fn comment_on_code(&self, code: Target) -> ThreadId {
        self.submit(Comment::saying("why?").on(code), 1_000)
    }

    pub(crate) fn follow(&self) -> usize {
        let mut repo = self.ctx.repo();
        let graph = graph::capture(&mut repo).unwrap();

        follow_while(
            &self.store,
            &self.canonical,
            &repo,
            &graph.commits,
            2_000,
            || true,
        )
        .unwrap()
    }
}
