import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import {
	aChange,
	aHunkOf,
	MadeUpHistory,
} from "../__tests__/helpers/made-up-history.js";
import {
	ALIGNMENT_LIMIT,
	CHECKOUT,
	type Credit,
	changesOf,
	creditName,
	creditShort,
	NoCommitBlamed,
	notCommitted,
	type PossibleMatch,
	type PressedText,
	type Reading,
	type TextEdit,
	type TraceStop,
	tracePressed,
} from "./character-history.js";

const RETRY = "src/network/retry.ts";
const BACKOFF = "src/http/backoff.ts";

const MIA = aChange({
	commit: "mia",
	path: BACKOFF,
	line: 10,
	before: null,
	time: 1,
});
const ADAM = aChange({
	commit: "adam",
	path: BACKOFF,
	line: 10,
	before: { commit: "mia", path: BACKOFF },
	time: 2,
});
const LEO = aChange({
	commit: "leo",
	path: RETRY,
	line: 10,
	before: { commit: "move", path: RETRY },
	time: 4,
});

/** Mia added `maxMs: 500`, Adam made it 1500, the file moved from
 *  src/http/backoff.ts to src/network/retry.ts in a commit that left the line as
 *  it was, and Leo made it 2500. */
function retryHistory(): MadeUpHistory {
	const history = new MadeUpHistory();
	history.blames(
		"leo",
		10,
		LEO,
		aHunkOf(
			{ start: 10, lines: ["  maxMs: 1500,"] },
			{ start: 10, lines: ["  maxMs: 2500,"] },
		),
	);
	history.blames(
		"move",
		10,
		ADAM,
		aHunkOf(
			{ start: 10, lines: ["  maxMs: 500,"] },
			{ start: 10, lines: ["  maxMs: 1500,"] },
		),
	);
	history.blames("mia", 10, MIA);
	return history;
}

/** Line `line` of the file as `commit` holds it at `path`, reading `text`. */
interface LineAt {
	readonly commit: string;
	readonly path: string;
	readonly line: number;
	readonly text: string;
}

/** `piece` selected where it first stands on the line `at`. */
function selecting(piece: string, at: LineAt): PressedText {
	const from = at.text.indexOf(piece);

	return pressedAt(at, from, from + piece.length);
}

/** The characters `from` to `to` pressed on the line `at`, in a view that drew
 *  the line as the commit holds it, so the press's trail starts there. */
function pressedAt(at: LineAt, from: number, to: number): PressedText {
	return {
		line: at.line,
		text: at.text,
		from,
		to,
		trail: {
			versions: [{ kind: "start", commit: at.commit, path: at.path }],
			lines: [
				{
					version: 0,
					line: at.line,
					text: at.text,
					fate: { kind: "at_start" },
				},
			],
			hunks: [],
			checkout: null,
			unlisted: [],
		},
	};
}

const AT_LEO = { commit: "leo", path: RETRY, line: 10, text: "  maxMs: 2500," };
const AT_MIA = {
	commit: "mia",
	path: BACKOFF,
	line: 10,
	text: "  maxMs: 500,",
};

const LEO_REPLACED = {
	kind: "edit",
	by: LEO,
	line: "  maxMs: 2500,",
	changes: [
		{
			wrote: { from: 9, to: 10 },
			earlier: { text: "1", line: 10, lineText: "  maxMs: 1500,", from: 9 },
		},
	],
};
const MIA_CREATED = {
	kind: "edit",
	by: MIA,
	line: "  maxMs: 500,",
	changes: [{ wrote: { from: 9, to: 12 }, earlier: null }],
};

describe(tracePressed, () => {
	it("lists the edits that wrote the selected characters, newest first", async () => {
		const history = retryHistory();

		const traced = await tracePressed(selecting("2500", AT_LEO), history);

		expect(traced).toEqual({
			runs: [
				{ text: "2", origin: LEO_REPLACED },
				{ text: "500", origin: MIA_CREATED },
			],
			events: [LEO_REPLACED, MIA_CREATED],
		});
	});

	it("credits the commit that added the file with each selected character", async () => {
		const history = retryHistory();

		const traced = await tracePressed(selecting("500", AT_MIA), history);

		expect(traced).toEqual({
			runs: [{ text: "500", origin: MIA_CREATED }],
			events: [MIA_CREATED],
		});
	});

	it("traces nothing for an empty selection", async () => {
		const history = retryHistory();

		const traced = await tracePressed(selecting("", AT_MIA), history);

		expect(traced).toEqual({ runs: [], events: [] });
	});

	it("leaves out the edits that changed the line around the selection", async () => {
		const history = retryHistory();

		const traced = await tracePressed(selecting("500", AT_LEO), history);

		expect(traced).toEqual({
			runs: [{ text: "500", origin: MIA_CREATED }],
			events: [MIA_CREATED],
		});
	});

	it("names no earlier text where an edit only added characters", async () => {
		const history = retryHistory();
		const selected = selecting("1500", {
			commit: "move",
			path: RETRY,
			line: 10,
			text: "  maxMs: 1500,",
		});

		const traced = await tracePressed(selected, history);

		const added = {
			kind: "edit",
			by: ADAM,
			line: "  maxMs: 1500,",
			changes: [{ wrote: { from: 9, to: 10 }, earlier: null }],
		};
		expect(traced).toEqual({
			runs: [
				{ text: "1", origin: added },
				{ text: "500", origin: MIA_CREATED },
			],
			events: [added, MIA_CREATED],
		});
	});

	it("names what an edit replaced from the first place the kept characters fit", async () => {
		const called = aChange({
			commit: "call",
			path: RETRY,
			line: 6,
			before: { commit: "base", path: RETRY },
		});
		const history = new MadeUpHistory();
		history.blames(
			"call",
			6,
			called,
			aHunkOf(
				{ start: 6, lines: ["  f(1);g(2);"] },
				{ start: 6, lines: ["  h(3);"] },
			),
		);
		const selected = selecting("h", {
			commit: "call",
			path: RETRY,
			line: 6,
			text: "  h(3);",
		});

		const traced = await tracePressed(selected, history);

		const replaced = {
			kind: "edit",
			by: called,
			line: "  h(3);",
			changes: [
				{
					wrote: { from: 2, to: 3 },
					earlier: { text: "f", line: 6, lineText: "  f(1);g(2);", from: 2 },
				},
			],
		};
		expect(traced).toEqual({
			runs: [{ text: "h", origin: replaced }],
			events: [replaced],
		});
	});

	it("blames each earlier line under the path the file had then", async () => {
		const history = retryHistory();

		await tracePressed(selecting("500", AT_LEO), history);

		expect(
			history.authors.asked.map(({ side, path, lines }) => ({
				side,
				path,
				lines,
			})),
		).toEqual([
			{
				side: { type: "commit", oid: "leo" },
				path: RETRY,
				lines: { first: 10, last: 10 },
			},
			{
				side: { type: "commit", oid: "move" },
				path: RETRY,
				lines: { first: 10, last: 10 },
			},
			{
				side: { type: "commit", oid: "mia" },
				path: BACKOFF,
				lines: { first: 10, last: 10 },
			},
		]);
	});

	it("follows a line that moved down since the edit that changed it", async () => {
		const history = retryHistory();
		history.blames("later", 12, LEO);
		const selected = selecting("2500", {
			...AT_LEO,
			commit: "later",
			line: 12,
		});

		const traced = await tracePressed(selected, history);

		expect(traced).toEqual({
			runs: [
				{ text: "2", origin: LEO_REPLACED },
				{ text: "500", origin: MIA_CREATED },
			],
			events: [LEO_REPLACED, MIA_CREATED],
		});
	});

	it("lists an edit that removed text from between two selected characters", async () => {
		const base = aChange({
			commit: "base",
			path: RETRY,
			line: 3,
			before: null,
			time: 1,
		});
		const fix = aChange({
			commit: "fix",
			path: RETRY,
			line: 3,
			before: { commit: "base", path: RETRY },
			time: 2,
		});
		const history = new MadeUpHistory();
		history.blames(
			"fix",
			3,
			fix,
			aHunkOf(
				{ start: 3, lines: ["  delay: 1_000,"] },
				{ start: 3, lines: ["  delay: 1000,"] },
			),
		);
		history.blames("base", 3, base);
		const selected = selecting("1000", {
			commit: "fix",
			path: RETRY,
			line: 3,
			text: "  delay: 1000,",
		});

		const traced = await tracePressed(selected, history);

		const removed = {
			kind: "edit",
			by: fix,
			line: "  delay: 1000,",
			changes: [
				{
					wrote: { from: 10, to: 10 },
					earlier: {
						text: "_",
						line: 3,
						lineText: "  delay: 1_000,",
						from: 10,
					},
				},
			],
		};
		const created = {
			kind: "edit",
			by: base,
			line: "  delay: 1_000,",
			changes: [{ wrote: { from: 9, to: 14 }, earlier: null }],
		};
		expect(traced).toEqual({
			runs: [{ text: "1000", origin: created }],
			events: [removed, created],
		});
	});

	it("leaves out text an edit removed at the edges of the selection", async () => {
		const base = aChange({
			commit: "base",
			path: RETRY,
			line: 3,
			before: null,
			time: 1,
		});
		const fix = aChange({
			commit: "fix",
			path: RETRY,
			line: 3,
			before: { commit: "base", path: RETRY },
			time: 2,
		});
		const history = new MadeUpHistory();
		history.blames(
			"fix",
			3,
			fix,
			aHunkOf(
				{ start: 3, lines: ["  delay: 1_000_000,"] },
				{ start: 3, lines: ["  delay: 1000000,"] },
			),
		);
		history.blames("base", 3, base);
		const text = "  delay: 1000000,";

		const traced = await tracePressed(
			pressedAt({ commit: "fix", path: RETRY, line: 3, text }, 10, 13),
			history,
		);

		const created = {
			kind: "edit",
			by: base,
			line: "  delay: 1_000_000,",
			changes: [{ wrote: { from: 11, to: 14 }, earlier: null }],
		};
		expect(traced).toEqual({
			runs: [{ text: "000", origin: created }],
			events: [created],
		});
	});

	it("follows the characters to each line they stood on before an edit joined lines", async () => {
		const created = aChange({
			commit: "base",
			path: RETRY,
			line: 4,
			before: null,
			time: 1,
		});
		const added = aChange({
			commit: "add",
			path: RETRY,
			line: 5,
			before: { commit: "base", path: RETRY },
			time: 2,
		});
		const joined = aChange({
			commit: "join",
			path: RETRY,
			line: 4,
			before: { commit: "add", path: RETRY },
			time: 3,
		});
		const history = new MadeUpHistory();
		history.blames(
			"join",
			4,
			joined,
			aHunkOf(
				{ start: 4, lines: ["  retries:", "    3,"] },
				{ start: 4, lines: ["  retries: 3,"] },
			),
		);
		history.blames("add", 4, created);
		history.blames(
			"add",
			5,
			added,
			aHunkOf({ start: 4, lines: [] }, { start: 5, lines: ["    3,"] }),
		);
		const selected = selecting("retries: 3", {
			commit: "join",
			path: RETRY,
			line: 4,
			text: "  retries: 3,",
		});

		const traced = await tracePressed(selected, history);

		const joining = {
			kind: "edit",
			by: joined,
			line: "  retries: 3,",
			changes: [
				{
					wrote: { from: 10, to: 10 },
					earlier: { text: "\n   ", line: 4, lineText: "  retries:", from: 10 },
				},
			],
		};
		const adding = {
			kind: "edit",
			by: added,
			line: "    3,",
			changes: [{ wrote: { from: 3, to: 5 }, earlier: null }],
		};
		const creating = {
			kind: "edit",
			by: created,
			line: "  retries:",
			changes: [{ wrote: { from: 2, to: 10 }, earlier: null }],
		};
		expect(traced).toEqual({
			runs: [
				{ text: "retries:", origin: creating },
				{ text: " 3", origin: adding },
			],
			events: [joining, adding, creating],
		});
	});

	it("follows the characters an edit moved onto a line of their own", async () => {
		const created = aChange({
			commit: "base",
			path: RETRY,
			line: 4,
			before: null,
			time: 1,
		});
		const split = aChange({
			commit: "split",
			path: RETRY,
			line: 5,
			before: { commit: "base", path: RETRY },
			time: 2,
		});
		const history = new MadeUpHistory();
		history.blames(
			"split",
			5,
			split,
			aHunkOf(
				{ start: 4, lines: ["  retries: 3,"] },
				{ start: 4, lines: ["  retries:", "    3,"] },
			),
		);
		history.blames("base", 4, created);
		const selected = selecting("3", {
			commit: "split",
			path: RETRY,
			line: 5,
			text: "    3,",
		});

		const traced = await tracePressed(selected, history);

		const creating = {
			kind: "edit",
			by: created,
			line: "  retries: 3,",
			changes: [{ wrote: { from: 11, to: 12 }, earlier: null }],
		};
		expect(traced).toEqual({
			runs: [{ text: "3", origin: creating }],
			events: [creating],
		});
	});

	it("follows a line of one character through an edit that wrote after it", async () => {
		const created = aChange({
			commit: "base",
			path: RETRY,
			line: 9,
			before: null,
			time: 1,
		});
		const closed = aChange({
			commit: "close",
			path: RETRY,
			line: 9,
			before: { commit: "base", path: RETRY },
			time: 2,
		});
		const history = new MadeUpHistory();
		history.blames(
			"close",
			9,
			closed,
			aHunkOf({ start: 9, lines: ["}"] }, { start: 9, lines: ["});"] }),
		);
		history.blames("base", 9, created);
		const selected = selecting("}", {
			commit: "close",
			path: RETRY,
			line: 9,
			text: "});",
		});

		const traced = await tracePressed(selected, history);

		const creating = {
			kind: "edit",
			by: created,
			line: "}",
			changes: [{ wrote: { from: 0, to: 1 }, earlier: null }],
		};
		expect(traced).toEqual({
			runs: [{ text: "}", origin: creating }],
			events: [creating],
		});
	});

	it("compares whole characters, so an accent added to a letter replaces it", async () => {
		const accented = aChange({
			commit: "accent",
			path: RETRY,
			line: 2,
			before: { commit: "base", path: RETRY },
		});
		const history = new MadeUpHistory();
		history.blames(
			"accent",
			2,
			accented,
			aHunkOf(
				{ start: 2, lines: ['  name: "cafe",'] },
				{ start: 2, lines: ['  name: "cafe\u0301",'] },
			),
		);
		const selected = selecting("e\u0301", {
			commit: "accent",
			path: RETRY,
			line: 2,
			text: '  name: "cafe\u0301",',
		});

		const traced = await tracePressed(selected, history);

		const replaced = {
			kind: "edit",
			by: accented,
			line: '  name: "cafe\u0301",',
			changes: [
				{
					wrote: { from: 12, to: 14 },
					earlier: {
						text: "e",
						line: 2,
						lineText: '  name: "cafe",',
						from: 12,
					},
				},
			],
		};
		expect(traced).toEqual({
			runs: [{ text: "e\u0301", origin: replaced }],
			events: [replaced],
		});
	});

	it("takes in the whole of a character the selection cuts through", async () => {
		const created = aChange({
			commit: "base",
			path: RETRY,
			line: 2,
			before: null,
		});
		const history = new MadeUpHistory();
		history.blames("base", 2, created);
		const text = '  icon: "👍🏽",';
		const cut = text.indexOf("👍🏽") + 1;

		const traced = await tracePressed(
			pressedAt({ commit: "base", path: RETRY, line: 2, text }, cut, cut + 1),
			history,
		);

		const creating = {
			kind: "edit",
			by: created,
			line: text,
			changes: [{ wrote: { from: 9, to: 13 }, earlier: null }],
		};
		expect(traced).toEqual({
			runs: [{ text: "👍🏽", origin: creating }],
			events: [creating],
		});
	});

	describe("where two earlier texts fit the same characters", () => {
		it("stops on a possible match and names each reading", async () => {
			const summed = aChange({
				commit: "sum",
				path: RETRY,
				line: 7,
				before: { commit: "base", path: RETRY },
			});
			const history = new MadeUpHistory();
			history.blames(
				"sum",
				7,
				summed,
				aHunkOf(
					{ start: 7, lines: ["  return f(x);"] },
					{ start: 7, lines: ["  return f(x) + f(x);"] },
				),
			);
			const text = "  return f(x) + f(x);";
			const from = text.lastIndexOf("f(x)");

			const traced = await tracePressed(
				pressedAt(
					{ commit: "sum", path: RETRY, line: 7, text },
					from,
					from + 4,
				),
				history,
			);

			const match = {
				kind: "possible_match",
				by: summed,
				step: { kind: "commit", commit: "sum", line: 7 },
				line: text,
				characters: { from: 16, to: 20 },
				readings: [
					{
						kind: "earlier",
						line: 7,
						lineText: "  return f(x);",
						from: 9,
						to: 13,
					},
					{ kind: "written" },
				],
			};
			expect(traced).toEqual({
				runs: [{ text: "f(x)", origin: match }],
				events: [match],
			});
		});

		it("names a possible match for each stretch the change left in more than one way", async () => {
			const summed = aChange({
				commit: "sum",
				path: RETRY,
				line: 7,
				before: { commit: "base", path: RETRY },
			});
			const history = new MadeUpHistory();
			history.blames(
				"sum",
				7,
				summed,
				aHunkOf(
					{ start: 7, lines: ["  sum(a);"] },
					{ start: 7, lines: ["  sum(a, a);"] },
				),
			);
			const selected = selecting("a, a", {
				commit: "sum",
				path: RETRY,
				line: 7,
				text: "  sum(a, a);",
			});

			const traced = await tracePressed(selected, history);

			const readings = [
				{ kind: "earlier", line: 7, lineText: "  sum(a);", from: 6, to: 7 },
				{ kind: "written" },
			];
			const first = {
				kind: "possible_match",
				by: summed,
				step: { kind: "commit", commit: "sum", line: 7 },
				line: "  sum(a, a);",
				characters: { from: 6, to: 7 },
				readings,
			};
			const second = { ...first, characters: { from: 9, to: 10 } };
			const added = {
				kind: "edit",
				by: summed,
				line: "  sum(a, a);",
				changes: [{ wrote: { from: 7, to: 9 }, earlier: null }],
			};
			expect(traced).toEqual({
				runs: [
					{ text: "a", origin: first },
					{ text: ", ", origin: added },
					{ text: "a", origin: second },
				],
				events: [added, first, second],
			});
		});

		it("names in a reading only the earlier text the characters could have kept together", async () => {
			const swapped = aChange({
				commit: "swap",
				path: RETRY,
				line: 5,
				before: { commit: "base", path: RETRY },
			});
			const history = new MadeUpHistory();
			history.blames(
				"swap",
				5,
				swapped,
				aHunkOf(
					{ start: 5, lines: ["  flags: rw,"] },
					{ start: 5, lines: ["  flags: wr,"] },
				),
			);
			const selected = selecting("wr", {
				commit: "swap",
				path: RETRY,
				line: 5,
				text: "  flags: wr,",
			});

			const traced = await tracePressed(selected, history);

			const match = {
				kind: "possible_match",
				by: swapped,
				step: { kind: "commit", commit: "swap", line: 5 },
				line: "  flags: wr,",
				characters: { from: 9, to: 11 },
				readings: [
					{
						kind: "earlier",
						line: 5,
						lineText: "  flags: rw,",
						from: 10,
						to: 11,
					},
					{ kind: "written" },
				],
			};
			expect(traced).toEqual({
				runs: [{ text: "wr", origin: match }],
				events: [match],
			});
		});

		it("lists no removal beside a possible match", async () => {
			const created = aChange({
				commit: "base",
				path: RETRY,
				line: 7,
				before: null,
				time: 1,
			});
			const trimmed = aChange({
				commit: "trim",
				path: RETRY,
				line: 7,
				before: { commit: "base", path: RETRY },
				time: 2,
			});
			const history = new MadeUpHistory();
			history.blames(
				"trim",
				7,
				trimmed,
				aHunkOf(
					{ start: 7, lines: ["  sum(a, a);"] },
					{ start: 7, lines: ["  sum(a);"] },
				),
			);
			history.blames("base", 7, created);
			const selected = selecting("a)", {
				commit: "trim",
				path: RETRY,
				line: 7,
				text: "  sum(a);",
			});

			const traced = await tracePressed(selected, history);

			const match = {
				kind: "possible_match",
				by: trimmed,
				step: { kind: "commit", commit: "trim", line: 7 },
				line: "  sum(a);",
				characters: { from: 6, to: 7 },
				readings: [
					{
						kind: "earlier",
						line: 7,
						lineText: "  sum(a, a);",
						from: 6,
						to: 7,
					},
					{
						kind: "earlier",
						line: 7,
						lineText: "  sum(a, a);",
						from: 9,
						to: 10,
					},
				],
			};
			const creating = {
				kind: "edit",
				by: created,
				line: "  sum(a, a);",
				changes: [{ wrote: { from: 10, to: 11 }, earlier: null }],
			};
			expect(traced).toEqual({
				runs: [
					{ text: "a", origin: match },
					{ text: ")", origin: creating },
				],
				events: [match, creating],
			});
		});
	});

	describe("when the reader follows a possible match", () => {
		const SUM_TEXT = "  return f(x) + f(x);";
		const RETURNED = aChange({
			commit: "base",
			path: RETRY,
			line: 7,
			before: null,
			time: 1,
		});
		const SUMMED = aChange({
			commit: "sum",
			path: RETRY,
			line: 7,
			before: { commit: "base", path: RETRY },
			time: 2,
		});
		const EARLIER_CALL: Reading = {
			kind: "earlier",
			line: 7,
			lineText: "  return f(x);",
			from: 9,
			to: 13,
		};
		const WRITTEN: Reading = { kind: "written" };
		const SECOND_CALL = selecting("f(x);", {
			commit: "sum",
			path: RETRY,
			line: 7,
			text: SUM_TEXT,
		});
		const SECOND_CALL_ONLY = { ...SECOND_CALL, to: SECOND_CALL.to - 1 };
		const SUM_MATCH: PossibleMatch = {
			kind: "possible_match",
			by: SUMMED,
			step: { kind: "commit", commit: "sum", line: 7 },
			line: SUM_TEXT,
			characters: { from: 16, to: 20 },
			readings: [EARLIER_CALL, WRITTEN],
		};

		/** The line returned `f(x)` from the start, and `sum` made it return
		 *  `f(x) + f(x)`. */
		function summedHistory(): MadeUpHistory {
			const history = new MadeUpHistory();
			history.blames(
				"sum",
				7,
				SUMMED,
				aHunkOf(
					{ start: 7, lines: ["  return f(x);"] },
					{ start: 7, lines: [SUM_TEXT] },
				),
			);
			history.blames("base", 7, RETURNED);
			return history;
		}

		it("follows the characters into the earlier text chosen", async () => {
			const choice = { match: SUM_MATCH, reading: EARLIER_CALL };

			const traced = await tracePressed(SECOND_CALL_ONLY, summedHistory(), [
				choice,
			]);

			const followed = {
				kind: "followed_match",
				by: SUMMED,
				line: SUM_TEXT,
				characters: { from: 16, to: 20 },
				choice,
			};
			const created = {
				kind: "edit",
				by: RETURNED,
				line: "  return f(x);",
				changes: [{ wrote: { from: 9, to: 13 }, earlier: null }],
			};
			expect(traced).toEqual({
				runs: [{ text: "f(x)", origin: created }],
				events: [followed, created],
			});
		});

		it("follows a choice listed after choices it never meets", async () => {
			const elsewhere = {
				...SUM_MATCH,
				step: { kind: "commit", commit: "other", line: 7 } as const,
			};

			const traced = await tracePressed(SECOND_CALL_ONLY, summedHistory(), [
				{ match: elsewhere, reading: EARLIER_CALL },
				{ match: SUM_MATCH, reading: EARLIER_CALL },
			]);

			expect(traced.runs).toEqual([
				{
					text: "f(x)",
					origin: {
						kind: "edit",
						by: RETURNED,
						line: "  return f(x);",
						changes: [{ wrote: { from: 9, to: 13 }, earlier: null }],
					},
				},
			]);
		});

		it("credits the commit with the characters chosen as written by it", async () => {
			const choice = { match: SUM_MATCH, reading: WRITTEN };

			const traced = await tracePressed(SECOND_CALL_ONLY, summedHistory(), [
				choice,
			]);

			const wrote = {
				kind: "edit",
				by: SUMMED,
				line: SUM_TEXT,
				changes: [{ wrote: { from: 16, to: 20 }, earlier: null }],
			};
			const followed = {
				kind: "followed_match",
				by: SUMMED,
				line: SUM_TEXT,
				characters: { from: 16, to: 20 },
				choice,
			};
			expect(traced).toEqual({
				runs: [{ text: "f(x)", origin: wrote }],
				events: [wrote, followed],
			});
		});

		describe("where one choice settles another match", () => {
			const DOUBLED_TEXT = "  sum(a, a);";
			const CREATED = aChange({
				commit: "base",
				path: RETRY,
				line: 7,
				before: null,
				time: 1,
			});
			const DOUBLED = aChange({
				commit: "double",
				path: RETRY,
				line: 7,
				before: { commit: "base", path: RETRY },
				time: 2,
			});
			const EARLIER_A: Reading = {
				kind: "earlier",
				line: 7,
				lineText: "  sum(a);",
				from: 6,
				to: 7,
			};
			const FIRST_A: PossibleMatch = {
				kind: "possible_match",
				by: DOUBLED,
				step: { kind: "commit", commit: "double", line: 7 },
				line: DOUBLED_TEXT,
				characters: { from: 6, to: 7 },
				readings: [EARLIER_A, WRITTEN],
			};
			const SECOND_A: PossibleMatch = {
				...FIRST_A,
				characters: { from: 9, to: 10 },
			};
			const FIRST_CALL: PossibleMatch = {
				...SUM_MATCH,
				characters: { from: 9, to: 13 },
			};
			/** Selected with the first call, the second one's match takes in the
			 *  space before it, which the earlier line also had. */
			const SPACED_SECOND_CALL: PossibleMatch = {
				...SUM_MATCH,
				characters: { from: 15, to: 20 },
				readings: [{ ...EARLIER_CALL, from: 8 }, WRITTEN],
			};

			/** The line called `sum(a)` from the start, and `double` made it
			 *  call `sum(a, a)`. */
			function doubledHistory(): MadeUpHistory {
				const history = new MadeUpHistory();
				history.blames(
					"double",
					7,
					DOUBLED,
					aHunkOf(
						{ start: 7, lines: ["  sum(a);"] },
						{ start: 7, lines: [DOUBLED_TEXT] },
					),
				);
				history.blames("base", 7, CREATED);
				return history;
			}

			it.each([
				["the first argument as written", FIRST_A, WRITTEN],
				["the second argument as the earlier one", SECOND_A, EARLIER_A],
			])(
				"compares the change again when the choice names %s",
				async (_what, match, reading) => {
					const choice = { match, reading };
					const selected = selecting("a, a", {
						commit: "double",
						path: RETRY,
						line: 7,
						text: DOUBLED_TEXT,
					});

					const traced = await tracePressed(selected, doubledHistory(), [
						choice,
					]);

					const wrote = {
						kind: "edit",
						by: DOUBLED,
						line: DOUBLED_TEXT,
						changes: [{ wrote: { from: 6, to: 9 }, earlier: null }],
					};
					const followed = {
						kind: "followed_match",
						by: DOUBLED,
						line: DOUBLED_TEXT,
						characters: match.characters,
						choice,
					};
					const creating = {
						kind: "edit",
						by: CREATED,
						line: "  sum(a);",
						changes: [{ wrote: { from: 6, to: 7 }, earlier: null }],
					};
					expect(traced).toEqual({
						runs: [
							{ text: "a, ", origin: wrote },
							{ text: "a", origin: creating },
						],
						events: [wrote, followed, creating],
					});
				},
			);

			it.each([
				["the first call as the earlier one", FIRST_CALL, EARLIER_CALL],
				["the second call as written", SPACED_SECOND_CALL, WRITTEN],
			])(
				"settles both calls when the choice names %s",
				async (_what, match, reading) => {
					const selected = selecting("f(x) + f(x)", {
						commit: "sum",
						path: RETRY,
						line: 7,
						text: SUM_TEXT,
					});

					const traced = await tracePressed(selected, summedHistory(), [
						{ match, reading },
					]);

					expect(traced.runs).toEqual([
						{
							text: "f(x)",
							origin: {
								kind: "edit",
								by: RETURNED,
								line: "  return f(x);",
								changes: [{ wrote: { from: 9, to: 13 }, earlier: null }],
							},
						},
						{
							text: " + f(x)",
							origin: {
								kind: "edit",
								by: SUMMED,
								line: SUM_TEXT,
								changes: [{ wrote: { from: 13, to: 20 }, earlier: null }],
							},
						},
					]);
				},
			);

			it("reports the stretches the commit wrote under the alignment chosen", async () => {
				const shuffled = aChange({
					commit: "shuffle",
					path: RETRY,
					line: 7,
					before: { commit: "base", path: RETRY },
					time: 2,
				});
				const history = new MadeUpHistory();
				history.blames(
					"shuffle",
					7,
					shuffled,
					aHunkOf(
						{ start: 7, lines: ["bac"] },
						{ start: 7, lines: ["axcbya"] },
					),
				);
				history.blames("base", 7, CREATED);
				const selected = selecting("axcbya", {
					commit: "shuffle",
					path: RETRY,
					line: 7,
					text: "axcbya",
				});
				const first: PossibleMatch = {
					kind: "possible_match",
					by: shuffled,
					step: { kind: "commit", commit: "shuffle", line: 7 },
					line: "axcbya",
					characters: { from: 0, to: 1 },
					readings: [
						{ kind: "earlier", line: 7, lineText: "bac", from: 1, to: 2 },
						WRITTEN,
					],
				};

				const traced = await tracePressed(selected, history, [
					{ match: first, reading: first.readings[0] },
				]);

				expect(traced.events[0]).toEqual({
					kind: "edit",
					by: shuffled,
					line: "axcbya",
					changes: [
						{ wrote: { from: 1, to: 2 }, earlier: null },
						{ wrote: { from: 3, to: 6 }, earlier: null },
					],
				});
			});
		});

		it.each([
			[
				"another stretch of the line",
				{ ...SUM_MATCH, characters: { from: 9, to: 13 } },
				EARLIER_CALL,
			],
			[
				"another line the commit left",
				{
					...SUM_MATCH,
					step: { kind: "commit", commit: "sum", line: 8 } as const,
				},
				EARLIER_CALL,
			],
			[
				"another commit",
				{
					...SUM_MATCH,
					step: { kind: "commit", commit: "other", line: 7 } as const,
				},
				EARLIER_CALL,
			],
			[
				"a reading the match does not offer",
				SUM_MATCH,
				{ ...EARLIER_CALL, from: 2, to: 6 },
			],
			["earlier text on another line", SUM_MATCH, { ...EARLIER_CALL, line: 6 }],
		])(
			"still stops where the choice names %s",
			async (_what, match, reading) => {
				const traced = await tracePressed(SECOND_CALL_ONLY, summedHistory(), [
					{ match, reading },
				]);

				expect(traced).toEqual({
					runs: [{ text: "f(x)", origin: SUM_MATCH }],
					events: [SUM_MATCH],
				});
			},
		);
	});

	describe("where the trace cannot go further", () => {
		it("stops where history ends at a shallow clone's edge", async () => {
			const edge = aChange({
				commit: "edge",
				path: RETRY,
				line: 10,
				before: null,
				boundary: true,
			});
			const history = new MadeUpHistory();
			history.blames("leo", 10, edge);

			const traced = await tracePressed(selecting("2500", AT_LEO), history);

			const stop = {
				kind: "stopped",
				by: edge,
				line: AT_LEO.text,
				reason: "history_ends",
			};
			expect(traced).toEqual({
				runs: [{ text: "2500", origin: stop }],
				events: [stop],
			});
		});

		it("stops where git's diff holds no change to the line blame names", async () => {
			const history = new MadeUpHistory();
			history.blames("leo", 10, LEO);

			const traced = await tracePressed(selecting("2500", AT_LEO), history);

			const stop = {
				kind: "stopped",
				by: LEO,
				line: AT_LEO.text,
				reason: "unmatched",
			};
			expect(traced).toEqual({
				runs: [{ text: "2500", origin: stop }],
				events: [stop],
			});
		});

		it("stops where git's diff holds other text on the line blame names", async () => {
			const history = new MadeUpHistory();
			history.blames(
				"leo",
				10,
				LEO,
				aHunkOf(
					{ start: 10, lines: ["  maxMs: 1500,"] },
					{ start: 10, lines: ["  maxMs: 3500,"] },
				),
			);

			const traced = await tracePressed(selecting("2500", AT_LEO), history);

			const stop = {
				kind: "stopped",
				by: LEO,
				line: AT_LEO.text,
				reason: "unmatched",
			};
			expect(traced).toEqual({
				runs: [{ text: "2500", origin: stop }],
				events: [stop],
			});
		});

		it("stops where git's diff holds the line's text on another line than blame names", async () => {
			const history = new MadeUpHistory();
			history.blames(
				"leo",
				10,
				LEO,
				aHunkOf(
					{ start: 12, lines: ["  maxMs: 1500,"] },
					{ start: 12, lines: ["  maxMs: 2500,"] },
				),
			);

			const traced = await tracePressed(selecting("2500", AT_LEO), history);

			const stop = {
				kind: "stopped",
				by: LEO,
				line: AT_LEO.text,
				reason: "unmatched",
			};
			expect(traced).toEqual({
				runs: [{ text: "2500", origin: stop }],
				events: [stop],
			});
		});

		it("stops where the change is too large to compare", async () => {
			const side = Math.sqrt(ALIGNMENT_LIMIT);
			const text = "b".repeat(side);
			const history = new MadeUpHistory();
			history.blames(
				"leo",
				10,
				LEO,
				aHunkOf(
					{ start: 10, lines: ["a".repeat(side - 1)] },
					{ start: 10, lines: [text] },
				),
			);
			const selected = selecting("bb", {
				commit: "leo",
				path: RETRY,
				line: 10,
				text,
			});

			const traced = await tracePressed(selected, history);

			const stop = {
				kind: "stopped",
				by: LEO,
				line: text,
				reason: "too_large",
			};
			expect(traced).toEqual({
				runs: [{ text: "bb", origin: stop }],
				events: [stop],
			});
		});

		it("compares a change right at the limit", async () => {
			const side = Math.sqrt(ALIGNMENT_LIMIT) - 1;
			const text = "b".repeat(side);
			const history = new MadeUpHistory();
			history.blames(
				"leo",
				10,
				LEO,
				aHunkOf(
					{ start: 10, lines: ["a".repeat(side)] },
					{ start: 10, lines: [text] },
				),
			);
			const selected = selecting("bb", {
				commit: "leo",
				path: RETRY,
				line: 10,
				text,
			});

			const traced = await tracePressed(selected, history);

			expect(traced.events).toEqual([
				expect.objectContaining({ kind: "edit", by: LEO }),
			]);
		});
	});

	describe("where blame names no commit for a line", () => {
		it("fails naming the line", async () => {
			const history = new MadeUpHistory();
			history.authors.seedAt({ type: "commit", oid: "leo" }, 10, {
				commit: null,
				change: "unstaged",
			});

			const tracing = tracePressed(selecting("2500", AT_LEO), history);

			await expect(tracing).rejects.toEqual(new NoCommitBlamed(10));
		});
	});

	describe("where no line of the file can be credited", () => {
		it("fails saying why", async () => {
			const history = new MadeUpHistory();
			history.authors.refuse({ type: "commit", oid: "leo" }, "tooLarge");

			const tracing = tracePressed(selecting("2500", AT_LEO), history);

			await expect(tracing).rejects.toThrow(
				"This file is too large for Trunk to name who wrote each line.",
			);
		});
	});
});

describe("changesOf", () => {
	function anEdit(by: Credit, line: string): TextEdit {
		return { kind: "edit", by, line, changes: [] };
	}

	it("lists each commit the trace met, newest first, with who made it and the path the file had there", () => {
		const events = [
			anEdit(LEO, "  maxMs: 2500,"),
			anEdit(MIA, "  maxMs: 500,"),
		];

		const changes = changesOf({ runs: [], events });

		expect(changes).toEqual([
			{
				commit: "leo",
				summary: "Change leo",
				authorName: "Ana Lima",
				authorTime: 4,
				path: RETRY,
				change: { kind: "edited" },
				lines: [{ number: 10, text: "  maxMs: 2500,", written: true }],
			},
			{
				commit: "mia",
				summary: "Change mia",
				authorName: "Ana Lima",
				authorTime: 1,
				path: BACKOFF,
				change: { kind: "added" },
				lines: [{ number: 10, text: "  maxMs: 500,", written: true }],
			},
		]);
	});

	it("lists a commit the trace met on several lines once, naming each line from the top", () => {
		const events = [
			anEdit({ ...LEO, sourceLine: 12 }, "  max: 2,"),
			anEdit({ ...LEO, sourceLine: 11 }, "  min: 1,"),
			anEdit({ ...LEO, sourceLine: 12 }, "  max: 2,"),
		];

		const changes = changesOf({ runs: [], events });

		expect(changes).toEqual([
			expect.objectContaining({
				commit: "leo",
				lines: [
					{ number: 11, text: "  min: 1,", written: true },
					{ number: 12, text: "  max: 2,", written: true },
				],
			}),
		]);
	});

	it("names a commit that changed the line under another path than the file had before a rename", () => {
		const moved = { ...LEO, before: { commit: "mia", path: BACKOFF } };

		const [change] = changesOf({
			runs: [],
			events: [anEdit(moved, "  maxMs: 2500,")],
		});

		expect(change.change).toEqual({
			kind: "renamed",
			oldPath: BACKOFF,
			edited: true,
		});
	});

	it("lists no change that no commit holds", () => {
		const events = [
			anEdit(CHECKOUT, "$Id: 0123 $"),
			anEdit({ commit: null, change: "unstaged" }, "  maxMs: 900,"),
			anEdit(MIA, "  maxMs: 500,"),
		];

		const changes = changesOf({ runs: [], events });

		expect(changes.map((change) => change.commit)).toEqual(["mia"]);
	});

	it("names no addition where history ends at a shallow clone's edge", () => {
		const edge = aChange({
			commit: "edge",
			path: RETRY,
			line: 10,
			before: null,
			boundary: true,
		});
		const stop: TraceStop = {
			kind: "stopped",
			by: edge,
			line: "  maxMs: 2500,",
			reason: "history_ends",
		};

		const [change] = changesOf({ runs: [], events: [stop] });

		expect(change.change).toEqual({ kind: "edited" });
	});
});

describe("notCommitted", () => {
	function anEdit(by: Credit, line: string): TextEdit {
		return { kind: "edit", by, line, changes: [] };
	}

	it("gathers what the trace met at each change no commit holds, in the order the trace met them", () => {
		const unstaged = { commit: null, change: "unstaged" } as const;
		const staged = { commit: null, change: "staged" } as const;
		const expanded = anEdit(CHECKOUT, "$Id: 0123 $");
		const edited = anEdit(unstaged, "  maxMs: 900,");
		const stagedEdit = anEdit(staged, "  maxMs: 700,");
		const alsoEdited = anEdit(unstaged, "  minMs: 90,");
		const events = [
			expanded,
			edited,
			stagedEdit,
			alsoEdited,
			anEdit(MIA, "  maxMs: 500,"),
		];

		const met = notCommitted({ runs: [], events });

		expect(met).toEqual([
			{ by: CHECKOUT, events: [expanded] },
			{ by: unstaged, events: [edited, alsoEdited] },
			{ by: staged, events: [stagedEdit] },
		]);
	});
});

describe(creditName, () => {
	it.each([
		["the author of a commit", MIA, "Ana Lima"],
		[
			"a change not committed yet",
			{ commit: null, change: "keptByReview" } as const,
			"Kept by a review",
		],
		["Git's checkout", CHECKOUT, "Git's checkout"],
	])("names %s", (_what, by, name) => {
		expect(creditName(by)).toBe(name);
	});
});

describe(creditShort, () => {
	it.each([
		[
			"a commit by its short SHA",
			{ ...MIA, commit: "0123456789ab" },
			"0123456",
		],
		[
			"a change not committed yet as the credit names it",
			{ commit: null, change: "staged" } as const,
			"Staged",
		],
		["Git's checkout as the credit names it", CHECKOUT, "Git's checkout"],
	])("names %s", (_what, by, short) => {
		expect(creditShort(by)).toBe(short);
	});
});

describe("ALIGNMENT_LIMIT", () => {
	it("is the bound the press sends a trail within", () => {
		const press = readFileSync(
			resolve(process.cwd(), "src-tauri/git/src/press.rs"),
			"utf8",
		);
		const found = press.match(/pub const MAX_TRAIL_CELLS: usize = ([\d_]+);/);

		expect(Number(found?.[1].replaceAll("_", ""))).toBe(ALIGNMENT_LIMIT);
	});
});
