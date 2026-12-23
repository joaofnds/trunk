import { describe, expect, it } from "vitest";
import {
	breaches,
	citationsIn,
	clockReadsIn,
	guessedWaitsIn,
	helpersIn,
	isProduction,
	isTestCode,
	mockFunctionsIn,
	moduleMocksIn,
} from "./ratchet.js";

describe("moduleMocksIn", () => {
	it("counts each module a test replaces, its own or a package's", () => {
		const source = `
			vi.mock("../lib/invoke.js", async () => ({}));
			vi.doMock(import("$lib/toast.svelte.js"));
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

describe("mockFunctionsIn", () => {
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

describe("citationsIn", () => {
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

	it("leaves out the unit tests at the end of a Rust file", () => {
		const source = `
			fn shown() {}

			#[cfg(test)]
			mod tests {
				// Red before TRUNK-45.
			}
		`;

		expect(citationsIn(source)).toBe(0);
	});
});

describe("clockReadsIn", () => {
	it("counts each read of a clock and each sleep", () => {
		const source = `
			let started = std::time::Instant::now();
			let at = SystemTime::now();
			std::thread::sleep(wait);
			let again = Instant::now;
		`;

		expect(clockReadsIn(source)).toBe(4);
	});

	it("leaves out a wait on a channel with a deadline", () => {
		expect(clockReadsIn("answer.recv_timeout(DEADLINE)")).toBe(0);
	});

	it("leaves out the unit tests at the end of a Rust file", () => {
		const source = `
			#[cfg(test)]
			mod tests {
				let started = Instant::now();
			}
		`;

		expect(clockReadsIn(source)).toBe(0);
	});
});

describe("guessedWaitsIn", () => {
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

describe("helpersIn", () => {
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

describe("isTestCode", () => {
	it.each([
		"src/App.test.ts",
		"src/__tests__/helpers/factories.ts",
		"tests/app/harness/dom.ts",
	])("holds %s", (path) => {
		expect(isTestCode(path)).toBe(true);
	});

	it.each([
		"src/lib/invoke.ts",
		"scripts/ratchet.test.ts",
		"src-tauri/tests/test_remote/main.rs",
	])("leaves out %s", (path) => {
		expect(isTestCode(path)).toBe(false);
	});
});

describe("isProduction", () => {
	it.each([
		"src/App.svelte",
		"src/lib/invoke.ts",
		"src-tauri/src/lib.rs",
		"src-tauri/git/src/refs.rs",
	])("holds %s", (path) => {
		expect(isProduction(path)).toBe(true);
	});

	it.each([
		"src/App.test.ts",
		"src/__tests__/helpers/factories.ts",
		"src-tauri/tests/test_remote/main.rs",
		"src-tauri/src/serve/arrivals/tests.rs",
		"scripts/ratchet.ts",
	])("leaves out %s", (path) => {
		expect(isProduction(path)).toBe(false);
	});
});

describe("breaches", () => {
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
