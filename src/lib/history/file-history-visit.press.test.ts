import { beforeEach, describe, expect, it } from "vitest";
import type { FakeFileHistories } from "../../__tests__/helpers/fake-file-histories.js";
import { anObjectId } from "../../__tests__/helpers/object-ids.js";
import {
	COMMIT_DIFF,
	creditTo,
	EARLIER,
	LINES_WRITTEN,
	MIDDLE,
	NEWEST,
	OLDEST,
	RETRY,
	retryHistories,
	SHOWN_AT_TIP,
	TIP,
	visitFrom,
} from "../../__tests__/helpers/retry-histories.js";
import { pathKey } from "../files/file-status.js";
import type { ShownLines } from "../files/shown-file.js";
import type {
	HistoryScope,
	Pressed,
	PressStart,
	PressStep,
} from "./file-history.js";
import type { PressTarget } from "./history-press.svelte.js";

describe("a press for a file's history", () => {
	let histories: FakeFileHistories;

	beforeEach(() => {
		histories = retryHistories();
	});

	const SHOWN: ShownLines = {
		side: { type: "workingTree" },
		path: pathKey("src/retry.ts"),
		lines: { first: 12, last: 14 },
		shownId: null,
		ignoreWhitespace: false,
	};
	const LINES: PressTarget = { kind: "lines", shown: SHOWN };
	const UNSTAGED: PressStep = { change: "unstaged" };
	const AT_TIP: HistoryScope = {
		...RETRY,
		lines: { first: 12, last: 13 },
	};
	const AT_MERGED: HistoryScope = {
		commit: MIDDLE.commit,
		path: pathKey("src/retry.ts"),
		lines: { first: 4, last: 6 },
	};

	/** The start a press reached that lists the history `scope`. */
	function startOf({ commit, path, lines }: HistoryScope): PressStart {
		return { commit, path, lines: lines ?? null };
	}

	/** A press that reached the histories `starts` list. */
	function pressedTo(
		starts: readonly HistoryScope[],
		steps: readonly PressStep[] = [UNSTAGED],
	): Pressed {
		return { status: "pressed", steps, starts: starts.map(startOf) };
	}

	it("lists the history of the lines below the changes they passed", async () => {
		histories.seedPress(SHOWN, pressedTo([AT_TIP]));
		histories.seed(AT_TIP, [LINES_WRITTEN]);
		const visit = visitFrom(histories, COMMIT_DIFF);

		await visit.press(LINES);

		expect(visit.file).toEqual(AT_TIP);
		expect(visit.changes).toEqual([LINES_WRITTEN]);
		expect(visit.steps).toEqual([UNSTAGED]);
	});

	it("lists the whole file from a start only the place between two lines reached", async () => {
		histories.seedPress(SHOWN, pressedTo([RETRY]));
		const visit = visitFrom(histories, COMMIT_DIFF);

		await visit.press(LINES);

		expect(visit.file).toEqual(RETRY);
		expect(visit.changes).toEqual([NEWEST, MIDDLE, OLDEST]);
	});

	it("lists no history where a merge brought the lines from several commits", async () => {
		histories.seedPress(SHOWN, pressedTo([AT_TIP, AT_MERGED]));
		const visit = visitFrom(histories, COMMIT_DIFF);

		await visit.press(LINES);

		expect(visit.shown).toBe(true);
		expect(visit.file).toBeNull();
		expect(histories.asked).toEqual([]);
	});

	it("lists only the changes the lines passed where no commit holds them", async () => {
		histories.seedPress(SHOWN, pressedTo([]));
		const visit = visitFrom(histories, COMMIT_DIFF);

		await visit.press(LINES);

		expect(visit.shown).toBe(true);
		expect(visit.file).toBeNull();
		expect(visit.steps).toEqual([UNSTAGED]);
		expect(histories.asked).toEqual([]);
	});

	it("says why where no line of the file can be followed", async () => {
		histories.seedPress(SHOWN, { status: "refused", reason: "binary" });
		const visit = visitFrom(histories, COMMIT_DIFF);

		await visit.press(LINES);

		expect(visit.pressed?.state).toEqual({
			status: "refused",
			reason: "binary",
		});
		expect(visit.shown).toBe(true);
	});

	it("says why the press failed", async () => {
		histories.failPress(SHOWN, "Following these lines ran past 30 seconds");
		const visit = visitFrom(histories, COMMIT_DIFF);

		await visit.press(LINES);

		expect(visit.pressed?.state).toEqual({
			status: "failed",
			message: "Following these lines ran past 30 seconds",
		});
	});

	it("presses again on retry after a press that failed", async () => {
		histories.failPress(SHOWN, "Following these lines ran past 30 seconds");
		const visit = visitFrom(histories, COMMIT_DIFF);
		await visit.press(LINES);
		histories.seedPress(SHOWN, pressedTo([AT_TIP]));

		await visit.retry();

		expect(visit.file).toEqual(AT_TIP);
		expect(visit.steps).toEqual([UNSTAGED]);
	});

	it("is pressing until the press answers", async () => {
		histories.hold();
		const visit = visitFrom(histories, COMMIT_DIFF);

		const pressing = visit.press(LINES);

		expect(visit.shown).toBe(true);
		expect(visit.pressed?.state).toEqual({ status: "pressing" });
		histories.release();
		await pressing;
	});

	it("takes the whole file for what was pressed once it shows the last change to a line in it", async () => {
		histories.seedPress(SHOWN, pressedTo([]));
		const visit = visitFrom(histories, COMMIT_DIFF);
		await visit.press(LINES);

		await visit.showLastChange(creditTo(NEWEST, 12), SHOWN_AT_TIP);

		expect(visit.presses({ kind: "file", shown: SHOWN_AT_TIP })).toBe(true);
	});

	it("drops a press the reader moved on from", async () => {
		const other: PressTarget = {
			kind: "lines",
			shown: { ...SHOWN, lines: { first: 40, last: 40 } },
		};
		histories.seedPress(SHOWN, pressedTo([AT_TIP]));
		histories.seedPress(other.shown, pressedTo([RETRY], []));
		histories.hold();
		const visit = visitFrom(histories, COMMIT_DIFF);
		const first = visit.press(LINES);
		const second = visit.press(other);

		histories.releaseLatestFirst();
		await Promise.all([first, second]);

		expect(visit.pressed?.target).toBe(other);
		expect(visit.file).toEqual(RETRY);
		expect(visit.steps).toEqual([]);
	});

	it("hides the changes the lines passed once it lists another file", async () => {
		histories.seedPress(SHOWN, pressedTo([AT_TIP]));
		histories.seed(AT_TIP, [LINES_WRITTEN]);
		const visit = visitFrom(histories, COMMIT_DIFF);
		await visit.press(LINES);
		await visit.show(LINES_WRITTEN);

		await visit.followFile(pathKey("src/retry.test.ts"));

		expect(visit.steps).toEqual([]);
	});

	it("lists the pressed history again on the way back to the diff", async () => {
		histories.seedPress(SHOWN, pressedTo([AT_TIP]));
		histories.seed(AT_TIP, [LINES_WRITTEN]);
		const visit = visitFrom(histories, COMMIT_DIFF);
		await visit.press(LINES);
		await visit.show(LINES_WRITTEN);
		await visit.followFile(pathKey("src/retry.test.ts"));

		await visit.backToDiff();

		expect(visit.version).toBeNull();
		expect(visit.file).toEqual(AT_TIP);
		expect(visit.steps).toEqual([UNSTAGED]);
	});

	it("drops a failed press the reader moved on from", async () => {
		const other: PressTarget = { kind: "file", shown: SHOWN };
		histories.failPress(SHOWN, "git failed");
		histories.seedStarts(SHOWN, [{ ...RETRY, change: null }]);
		histories.hold();
		const visit = visitFrom(histories, COMMIT_DIFF);
		const first = visit.press(LINES);
		const second = visit.press(other);

		histories.releaseLatestFirst();
		await Promise.all([first, second]);

		expect(visit.pressed?.state.status).toBe("pressed");
		expect(visit.file).toEqual(RETRY);
	});

	it("drops a press answered after the history closed", async () => {
		histories.seedPress(SHOWN, pressedTo([AT_TIP]));
		histories.hold();
		const visit = visitFrom(histories, COMMIT_DIFF);
		const pressing = visit.press(LINES);
		visit.close();

		histories.release();
		await pressing;

		expect(visit.shown).toBe(false);
		expect(visit.file).toBeNull();
	});

	it("forgets the press once closed", async () => {
		histories.seedPress(SHOWN, pressedTo([]));
		const visit = visitFrom(histories, COMMIT_DIFF);
		await visit.press(LINES);

		visit.close();

		expect(visit.shown).toBe(false);
		expect(visit.pressed).toBeNull();
	});

	describe("presses", () => {
		it("the lines it pressed", async () => {
			const visit = visitFrom(histories, COMMIT_DIFF);
			await visit.press(LINES);

			expect(visit.presses({ kind: "lines", shown: { ...SHOWN } })).toBe(true);
		});

		it.each<[string, PressTarget]>([
			[
				"another last line",
				{
					kind: "lines",
					shown: { ...SHOWN, lines: { first: 12, last: 15 } },
				},
			],
			[
				"another first line",
				{
					kind: "lines",
					shown: { ...SHOWN, lines: { first: 11, last: 14 } },
				},
			],
			[
				"another side",
				{ kind: "lines", shown: { ...SHOWN, side: { type: "index" } } },
			],
			[
				"another commit",
				{
					kind: "lines",
					shown: { ...SHOWN, side: { type: "commit", oid: TIP } },
				},
			],
			[
				"another version drawn",
				{
					kind: "lines",
					shown: { ...SHOWN, shownId: anObjectId("b".repeat(40)) },
				},
			],
			[
				"whitespace ignored",
				{ kind: "lines", shown: { ...SHOWN, ignoreWhitespace: true } },
			],
			["the whole file", { kind: "file", shown: SHOWN }],
		])("not with %s", async (_, target) => {
			const visit = visitFrom(histories, COMMIT_DIFF);
			await visit.press(LINES);

			expect(visit.presses(target)).toBe(false);
		});

		it("not lines read before the working tree changed", async () => {
			const visit = visitFrom(histories, COMMIT_DIFF);
			await visit.press(LINES);

			visit.localWorkChanged();

			expect(visit.presses(LINES)).toBe(false);
		});

		it("the lines pressed again after the working tree changed", async () => {
			const visit = visitFrom(histories, COMMIT_DIFF);
			await visit.press(LINES);
			visit.localWorkChanged();

			await visit.press(LINES);

			expect(visit.presses(LINES)).toBe(true);
		});

		it("a commit's lines after the working tree changed", async () => {
			const atTip: PressTarget = {
				kind: "lines",
				shown: { ...SHOWN, side: { type: "commit", oid: TIP } },
			};
			const visit = visitFrom(histories, COMMIT_DIFF);
			await visit.press(atTip);

			visit.localWorkChanged();

			expect(visit.presses(atTip)).toBe(true);
		});

		it("not a commit's side after another commit's", async () => {
			const visit = visitFrom(histories, COMMIT_DIFF);
			await visit.press({
				kind: "lines",
				shown: { ...SHOWN, side: { type: "commit", oid: MIDDLE.commit } },
			});

			expect(
				visit.presses({
					kind: "lines",
					shown: { ...SHOWN, side: { type: "commit", oid: TIP } },
				}),
			).toBe(false);
		});
	});

	describe("for a whole file", () => {
		const FILE: PressTarget = {
			kind: "file",
			shown: { side: { type: "index" }, path: pathKey("src/retry.ts") },
		};

		it("lists the file's history from where it starts", async () => {
			histories.seedStarts(FILE.shown, [{ ...RETRY, change: null }]);
			const visit = visitFrom(histories, COMMIT_DIFF);

			await visit.press(FILE);

			expect(visit.file).toEqual(RETRY);
			expect(visit.changes).toEqual([NEWEST, MIDDLE, OLDEST]);
			expect(visit.steps).toEqual([]);
		});

		it("lists no history where a merge brought the file from several commits", async () => {
			histories.seedStarts(FILE.shown, [
				{ ...RETRY, change: null },
				{ ...EARLIER, change: null },
			]);
			const visit = visitFrom(histories, COMMIT_DIFF);

			await visit.press(FILE);

			expect(visit.file).toBeNull();
			expect(histories.asked).toEqual([]);
		});

		it("lists nothing where nothing below the side was ever committed", async () => {
			const visit = visitFrom(histories, COMMIT_DIFF);

			await visit.press(FILE);

			expect(visit.pressed?.state).toEqual({
				status: "pressed",
				steps: [],
				starts: [],
			});
			expect(visit.file).toBeNull();
		});

		it("says why it could not read where the file's history starts", async () => {
			histories.failStarts(FILE.shown, "");
			const visit = visitFrom(histories, COMMIT_DIFF);

			await visit.press(FILE);

			expect(visit.pressed?.state).toEqual({
				status: "failed",
				message: "Could not read where the file's history starts",
			});
		});
	});
});
