use trunk_git::commit_id::CommitId;
use trunk_review::anchor::{Anchor, FileLines, Side, Source};
use trunk_review::channel::Channel;
use trunk_review::content_pin::ContentPin;
use trunk_review::reviewdb::ids::{ReviewId, ThreadId};
use trunk_review::reviewdb::threads::Thread;
use trunk_review::target::{Scope, Target};
use trunk_review::thread_state::ThreadState;

/// A target and the bytes its thread's line of JSON ends in, before the closing brace.
pub(super) struct Printed {
    pub target: Target,
    pub json: &'static str,
}

pub(super) fn lines_of_a_diff() -> Printed {
    Printed {
        target: Target::Diff {
            anchor: anchor(),
            scope: Scope::Lines,
        },
        json: r#","anchor":{"commit_oid":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","file_path":"a.txt","source":"Diff","side":"New","start_line":3,"end_line":5}"#,
    }
}

pub(super) fn a_whole_file_of_a_diff() -> Printed {
    Printed {
        target: Target::Diff {
            anchor: anchor(),
            scope: Scope::WholeFile,
        },
        json: r#","anchor":{"commit_oid":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","file_path":"a.txt","source":"Diff","side":"New","start_line":3,"end_line":5},"whole_file":true"#,
    }
}

pub(super) fn a_commit() -> Printed {
    Printed {
        target: Target::Commit(CommitId::repeating('c')),
        json: r#","commit_oid":"cccccccccccccccccccccccccccccccccccccccc""#,
    }
}

pub(super) fn lines_of_the_current_file() -> Printed {
    Printed {
        target: Target::CurrentFile {
            pin: pin(),
            scope: Scope::Lines,
        },
        json: r#","content_pin":{"file_path":"a.txt","start_line":2,"end_line":2,"block":"two","ordinal":1}"#,
    }
}

pub(super) fn a_whole_current_file() -> Printed {
    Printed {
        target: Target::CurrentFile {
            pin: pin(),
            scope: Scope::WholeFile,
        },
        json: r#","content_pin":{"file_path":"a.txt","start_line":2,"end_line":2},"whole_file":true"#,
    }
}

pub(super) const fn nothing() -> Printed {
    Printed {
        target: Target::None,
        json: "",
    }
}

pub(super) fn thread_on(target: Target) -> Thread {
    Thread {
        id: ThreadId::from("T"),
        review_id: ReviewId::from("R"),
        text: "why".to_owned(),
        target,
        cached_excerpt: None,
        state: ThreadState::Open,
        stale: false,
        channel: Channel::Human,
        resolved_start_line: None,
        created_at: 0,
        pending: false,
    }
}

fn anchor() -> Anchor {
    Anchor {
        commit_oid: CommitId::repeating('a'),
        lines: FileLines {
            file_path: "a.txt".to_owned(),
            source: Source::Diff,
            side: Side::New,
            start_line: 3,
            end_line: 5,
        },
    }
}

fn pin() -> ContentPin {
    ContentPin {
        file_path: "a.txt".to_owned(),
        block: "two".to_owned(),
        ordinal: 1,
        start_line: 2,
        end_line: 2,
    }
}
