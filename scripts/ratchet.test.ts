import { describe, expect, it } from "vitest";
import {
	breaches,
	citationsIn,
	classLookupsIn,
	emDashesIn,
	guessedWaitsIn,
	helpersIn,
	isSource,
	isTestCode,
	joinedAbsencesIn,
	mockFunctionsIn,
	moduleMocksIn,
	notOpenErrorsIn,
	rustHelpersIn,
} from "./ratchet.js";

describe(moduleMocksIn, () => {
	it("counts each module a test replaces, its own or a package's", () => {
		const source = `
			vi.mock("../lib/invoke.js", async () => ({}));
			vi.doMock(import("../lib/toast.svelte.js"));
			vi.mock("@tauri-apps/api/core", () => ({}));
		`;

		expect(moduleMocksIn(source)).toBe(3);
	});

	it("counts a mock whose module is on the next line", () => {
		expect(moduleMocksIn('vi.mock(\n\t"../lib/invoke.js",\n)')).toBe(1);
	});

	it("leaves out a clock or a function a test controls", () => {
		expect(moduleMocksIn("vi.useFakeTimers(); vi.mocked(open);")).toBe(0);
	});
});

describe(mockFunctionsIn, () => {
	it("counts each mocked callback, with an answer or a type or neither", () => {
		const source = `
			const onclose = vi.fn();
			const load = vi.fn(async () => full);
			const typed = vi.fn<() => void>();
		`;

		expect(mockFunctionsIn(source)).toBe(3);
	});

	it("leaves out a spy on what the browser answers", () => {
		expect(mockFunctionsIn('vi.spyOn(navigator, "platform", "get")')).toBe(0);
	});
});

describe(classLookupsIn, () => {
	it("counts each lookup by a class, wherever the selector names it", () => {
		const source = `
			row.closest(".diff-line");
			document.querySelectorAll<HTMLElement>("li .badge, svg");
			container.querySelector(
				".binary-row",
			);
			page.locator('[data-pane="full"] .viewport');
			textsOf(row, ".gutter-num");
		`;

		expect(classLookupsIn(source)).toBe(5);
	});

	it("counts a constant that holds a class to look for", () => {
		expect(classLookupsIn('const BADGE = ".toolbar-badge";')).toBe(1);
	});

	it("leaves out a role, an attribute and a tag", () => {
		const source = `
			row.closest("[data-diff-line]");
			bar.querySelector('button[aria-label="Close tab"]');
			link.closest("a");
		`;

		expect(classLookupsIn(source)).toBe(0);
	});

	it.each([
		{ writer: "the backend", source: 'cell.querySelector(".syn-keyword");' },
		{ writer: "lucide", source: 'pill.querySelector(".lucide-laptop");' },
	])("leaves out the classes $writer writes", ({ source }) => {
		expect(classLookupsIn(source)).toBe(0);
	});

	it("leaves out a method called inside a template", () => {
		const source = `const LINE = \`\${"long ".repeat(30)}tail\`;`;

		expect(classLookupsIn(source)).toBe(0);
	});

	it("leaves out a file name", () => {
		expect(classLookupsIn('const NOTES = "docs/notes.md";')).toBe(0);
	});
});

describe(citationsIn, () => {
	it("counts a card, a scratch path and a file with its line", () => {
		const source = `
			// The listener missed it (TRUNK-45).
			/// Measured by /tmp/hl-probe.
			/* As types.rs:295 has it. */
		`;

		expect(citationsIn(source)).toBe(3);
	});

	it("counts a decision or a milestone named by its number", () => {
		const source = `
			// The pins are the repository's (D8).
			// Pruning is milestone 2's.
		`;

		expect(citationsIn(source)).toBe(2);
	});

	it("counts a document only the author's machine holds", () => {
		const source = `
			/// The bytes git writes (doc-45 §3.3).
			// The clock .boris/CONTEXT.md asks for.
		`;

		expect(citationsIn(source)).toBe(2);
	});

	it("leaves out a section of a published standard", () => {
		expect(citationsIn("// The fence CommonMark §4.5 closes.")).toBe(0);
	});

	it("counts a comment in markup", () => {
		expect(citationsIn("<!-- keeps\n\tTRUNK-45 fixed -->")).toBe(1);
	});

	it("leaves out code that only looks like a citation", () => {
		const source = `
			let dir = "/tmp/trunk";
			let url = "http://localhost/tmp/x";
		`;

		expect(citationsIn(source)).toBe(0);
	});

	it("leaves out a file named without its line", () => {
		expect(citationsIn("// The shape src/lib/types.ts gives it.")).toBe(0);
	});
});

describe(emDashesIn, () => {
	it("counts each one in a comment", () => {
		const source = `
			/// Kept \u2014 and named \u2014 on purpose.
			/* The rail \u2014 not the wash. */
		`;

		expect(emDashesIn(source)).toBe(3);
	});

	it("leaves out one the program shows", () => {
		expect(emDashesIn('let absent = "\u2014";')).toBe(0);
	});
});

describe(guessedWaitsIn, () => {
	it("counts each wait for one step of a promise", () => {
		const source = `
			await Promise.resolve();
			await Promise.resolve();
		`;

		expect(guessedWaitsIn(source)).toBe(2);
	});

	it.each([
		"await new Promise((resolve) => setTimeout(resolve, 0));",
		"await new Promise<void>((done) => setTimeout(done, 1_000));",
		"return new Promise((r) => setTimeout(r));",
	])("counts the fixed sleep in %s", (source) => {
		expect(guessedWaitsIn(source)).toBe(1);
	});

	it("leaves out a stub that answers with a settled promise", () => {
		expect(guessedWaitsIn("return Promise.resolve();")).toBe(0);
	});

	it("leaves out a wait for everything already under way", () => {
		expect(guessedWaitsIn("await setImmediate();")).toBe(0);
	});
});

describe(helpersIn, () => {
	it("counts each function, class and arrow function a test file declares", () => {
		const source = `
class FakePan implements Pan {}
async function mount(): Promise<void> {}
const linesOf = (commit: number): string => "";
const rowOf = async <T,>(id: T) => id;
`;

		expect(helpersIn(source)).toBe(4);
	});

	it("counts a function declared inside a describe", () => {
		const source = `
describe("a list", () => {
	function mountList(count: number) {}
});
`;

		expect(helpersIn(source)).toBe(1);
	});

	it("counts an arrow function the tests of a describe share", () => {
		const source = `
describe("a list", () => {
	const row = () => screen.getByRole("option");

	describe.each(["old", "new"])("on the %s side", (side) => {
		const cell = async (
			text: string,
		) => find(text, side);
	});
});
`;

		expect(helpersIn(source)).toBe(2);
	});

	it("leaves out an arrow function one test keeps to itself", () => {
		const source = `
describe("a list", () => {
	it("scrolls", () => {
		const top = () => pane.scrollTop;
	});

	it.each([1, 2])(
		"scrolls %d rows",
		(rows) => {
			const top = () => pane.scrollTop;
		},
	);
});
`;

		expect(helpersIn(source)).toBe(0);
	});

	it("leaves out a value and a callback handed to a test", () => {
		const source = `
const ROW_HEIGHT = 18;
const anchor: Anchor = { side: "New" };
const paths = files.map((file) => file.path);

afterEach(() => cleanup());
`;

		expect(helpersIn(source)).toBe(0);
	});
});

describe(rustHelpersIn, () => {
	it("counts each function, type, impl and macro declared among tests", () => {
		const source = `
struct Raw<'a> {
    author: &'a [u8],
}

impl Raw<'_> {
    fn read(&self) -> Commit {}
}

type Pair = (u32, u32);

pub(super) async fn commit_at(time: i64) -> Oid {}

macro_rules! cases {
    ($($name:ident,)*) => {$(
        #[test]
        fn $name() {}
    )*};
}

#[tokio::test(start_paused = true)]
async fn reads_the_author() {}
`;

		expect(rustHelpersIn(source)).toBe(5);
	});

	it("counts a function declared in a module of tests", () => {
		const source = `
mod when_the_branch_is_gone {
    use super::*;

    const fn missing() -> &'static str {}

    #[test]
    fn refuses_to_rename() {}
}
`;

		expect(rustHelpersIn(source)).toBe(1);
	});

	it("counts a function beside a list of cases, each of them a test", () => {
		const source = `
fn dots(cell: u8) -> char {}

mod dots {
    dot_cases! {
        // The mask names no side.
        on_no_side: 0 => ' ',
        on_every_side: 15 => '+',
    }
}
`;

		expect(rustHelpersIn(source)).toBe(1);
	});

	it("leaves out an import, a value and what one test declares inside itself", () => {
		const source = `
mod listings;

use listings::listed;

const NAMES: [&str; 2] = ["a", "b"];

#[test]
fn lists_every_name() {
    struct Counted(usize);

    fn count() -> Counted {}
}
`;

		expect(rustHelpersIn(source)).toBe(0);
	});

	it("leaves out Rust that a test quotes", () => {
		const source = `
#[test]
fn reads_a_function() {
    let source = r#"
fn quoted() {}
"#;
}
`;

		expect(rustHelpersIn(source)).toBe(0);
	});

	it("leaves out a file that holds no test", () => {
		const source = `
#[cfg(test)]
mod tests;

fn listed() {}

macro_rules! cases {
    ($name:ident) => {
        #[test]
        fn $name() {}
    };
}

macro_rules! cases_in_two_directions {
    ($($name:ident,)*) => {$(
        mod $name {
            #[test]
            fn applied() {}
        }
    )*};
}

command_set! {
    repository:
    commands::staging::stage_all,
}
`;

		expect(rustHelpersIn(source)).toBe(0);
	});
});

describe(joinedAbsencesIn, () => {
	it("counts each denial of several classes at once", () => {
		expect(
			joinedAbsencesIn(`
				expect(row).not.toHaveClass("h-row", "mx-2");
				expect(row).not.toHaveClass("h-row mx-2");
				expect(row).not.toHaveClass(
					"h-row",
					"mx-2",
				);
			`),
		).toBe(3);
	});

	it("leaves out a denial of one class, and classes expected together", () => {
		expect(
			joinedAbsencesIn(`
				expect(row).not.toHaveClass("h-row");
				expect(row).not.toHaveClass(
					"message-text-dimmed",
				);
				expect(row).toHaveClass("h-row", "mx-2");
			`),
		).toBe(0);
	});
});

describe(notOpenErrorsIn, () => {
	it("counts each error built with the code of a repository not open", () => {
		const source = `
			TrunkError::new(Code::NotOpen, "Repository closed")
			rejection(
				Code::NotOpen,
				&format!("Repository not open: {name}"),
			)
		`;

		expect(notOpenErrorsIn(source)).toBe(2);
	});

	it("leaves out code that asks whether an error has it", () => {
		const source = `
			Err(error) if error.code == Code::NotOpen => {}
			assert_eq!(error.code, Code::NotOpen);
		`;

		expect(notOpenErrorsIn(source)).toBe(0);
	});
});

describe(isTestCode, () => {
	it.each([
		"src/App.test.ts",
		"src/__tests__/helpers/factories.ts",
		"tests/app/harness/index.ts",
		"scripts/release.test.ts",
	])("holds %s", (path) => {
		expect(isTestCode(path)).toBe(true);
	});

	it.each([
		"src/lib/invoke.ts",
		"scripts/release.ts",
		"src-tauri/tests/suite/remote.rs",
	])("leaves out %s", (path) => {
		expect(isTestCode(path)).toBe(false);
	});
});

describe(isSource, () => {
	it.each([
		"src/App.svelte",
		"src/app.css",
		"src/App.test.ts",
		"src-tauri/git/src/refs.rs",
		"src-tauri/tests/suite/remote.rs",
		"tests/app/harness/index.ts",
		"scripts/contrast/contrast.ts",
	])("holds %s", (path) => {
		expect(isSource(path)).toBe(true);
	});

	it.each(["docs/release.md", "scripts/ratchet.json"])(
		"leaves out %s",
		(path) => {
			expect(isSource(path)).toBe(false);
		},
	);
});

describe(breaches, () => {
	it("is empty when every file holds what is recorded", () => {
		expect(breaches({ "a.ts": 2 }, { "a.ts": 2 })).toEqual([]);
	});

	it("reports a file that gained one", () => {
		expect(breaches({ "a.ts": 3 }, { "a.ts": 2 })).toEqual([
			"a.ts holds 3, and only 2 are recorded. Take the new one out.",
		]);
	});

	it("reports a file that was never recorded", () => {
		expect(breaches({ "a.ts": 1 }, {})).toEqual([
			"a.ts holds 1, and only 0 are recorded. Take the new one out.",
		]);
	});

	it("reports a file that lost one until its count is lowered", () => {
		expect(breaches({ "a.ts": 1 }, { "a.ts": 2 })).toEqual([
			"a.ts holds 1, and 2 are recorded. Lower its count in scripts/ratchet.json to 1.",
		]);
	});

	it("reports a recorded file that holds none any more", () => {
		expect(breaches({}, { "a.ts": 2 })).toEqual([
			"a.ts holds 0, and 2 are recorded. Take it out of scripts/ratchet.json.",
		]);
	});
});
