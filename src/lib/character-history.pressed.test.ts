import { describe, expect, it } from "vitest";
import {
	aChange,
	MadeUpHistory,
} from "../__tests__/helpers/made-up-history.js";
import { pressedText } from "../__tests__/helpers/pressed-text.js";
import {
	CHECKOUT,
	type PossibleMatch,
	type Reading,
	tracePressed,
} from "./character-history.js";
import type { Trail, TrailVersion } from "./file-history.js";
import type { UncommittedChange } from "./line-author.js";

const RETRY = "src/network/retry.ts";

const UNSTAGED: TrailVersion = { kind: "change", change: "unstaged" };
const STAGED: TrailVersion = { kind: "change", change: "staged" };
const UNTRACKED: TrailVersion = { kind: "change", change: "untracked" };
const BY_UNSTAGED: UncommittedChange = { commit: null, change: "unstaged" };
const BY_STAGED: UncommittedChange = { commit: null, change: "staged" };

const MIA = aChange({ commit: "mia", path: RETRY, line: 10, before: null });
const AT_MIA: TrailVersion = { kind: "start", commit: "mia", path: RETRY };

/** Mia added line 10 of the file. */
function miaHistory(): MadeUpHistory {
	const history = new MadeUpHistory();
	history.blames("mia", 10, MIA);
	return history;
}

/** Mia committed `  maxMs: 500,`, and an unstaged edit made it `900`. */
const EDITED_900: Trail = {
	versions: [UNSTAGED, AT_MIA],
	lines: [
		{
			version: 0,
			line: 10,
			text: "  maxMs: 900,",
			fate: { kind: "replaced", by: [{ hunk: 0, at: 0 }] },
		},
		{ version: 1, line: 10, text: "  maxMs: 500,", fate: { kind: "at_start" } },
	],
	hunks: [{ below: 1, removed: [1], added: [0] }],
	checkout: null,
	unlisted: [],
};

describe(tracePressed, () => {
	it("credits an unstaged edit with the characters it wrote, and the commit with the rest", async () => {
		const traced = await tracePressed(
			pressedText("900", EDITED_900),
			miaHistory(),
		);

		const edited = {
			kind: "edit",
			by: BY_UNSTAGED,
			line: "  maxMs: 900,",
			changes: [
				{
					wrote: { from: 9, to: 10 },
					earlier: { text: "5", line: 10, lineText: "  maxMs: 500,", from: 9 },
				},
			],
		};
		const created = {
			kind: "edit",
			by: MIA,
			line: "  maxMs: 500,",
			changes: [{ wrote: { from: 10, to: 12 }, earlier: null }],
		};
		expect(traced).toEqual({
			runs: [
				{ text: "9", origin: edited },
				{ text: "00", origin: created },
			],
			events: [edited, created],
		});
	});

	it("blames the line at the history start where the trail reaches it", async () => {
		const history = miaHistory();

		await tracePressed(pressedText("00", EDITED_900), history);

		expect(
			history.authors.asked.map(({ side, path, lines }) => ({
				side,
				path,
				lines,
			})),
		).toEqual([
			{
				side: { type: "commit", oid: "mia" },
				path: RETRY,
				lines: { first: 10, last: 10 },
			},
		]);
	});

	it("credits a file git does not track with every character", async () => {
		const trail: Trail = {
			versions: [UNTRACKED],
			lines: [
				{
					version: 0,
					line: 3,
					text: "hello",
					fate: { kind: "replaced", by: [] },
				},
			],
			hunks: [],
			checkout: null,
			unlisted: [],
		};

		const traced = await tracePressed(pressedText("ell", trail), miaHistory());

		const written = {
			kind: "edit",
			by: { commit: null, change: "untracked" },
			line: "hello",
			changes: [{ wrote: { from: 1, to: 4 }, earlier: null }],
		};
		expect(traced).toEqual({
			runs: [{ text: "ell", origin: written }],
			events: [written],
		});
	});

	it("credits a change with a line it added where none stood", async () => {
		const trail: Trail = {
			versions: [UNSTAGED, AT_MIA],
			lines: [
				{
					version: 0,
					line: 11,
					text: "jitter: true,",
					fate: { kind: "replaced", by: [{ hunk: 0, at: 0 }] },
				},
			],
			hunks: [{ below: 1, removed: [], added: [0] }],
			checkout: null,
			unlisted: [],
		};

		const traced = await tracePressed(
			pressedText("jitter", trail),
			miaHistory(),
		);

		const typed = {
			kind: "edit",
			by: BY_UNSTAGED,
			line: "jitter: true,",
			changes: [{ wrote: { from: 0, to: 6 }, earlier: null }],
		};
		expect(traced).toEqual({
			runs: [{ text: "jitter", origin: typed }],
			events: [typed],
		});
	});

	it("takes the characters on through a line a change kept as it was", async () => {
		const trail: Trail = {
			versions: [UNSTAGED, STAGED, AT_MIA],
			lines: [
				{
					version: 0,
					line: 10,
					text: "  maxMs: 500,",
					fate: { kind: "kept", below: 1 },
				},
				{
					version: 1,
					line: 10,
					text: "  maxMs: 500,",
					fate: { kind: "kept", below: 2 },
				},
				{
					version: 2,
					line: 10,
					text: "  maxMs: 500,",
					fate: { kind: "at_start" },
				},
			],
			hunks: [],
			checkout: null,
			unlisted: [],
		};

		const traced = await tracePressed(pressedText("500", trail), miaHistory());

		const created = {
			kind: "edit",
			by: MIA,
			line: "  maxMs: 500,",
			changes: [{ wrote: { from: 9, to: 12 }, earlier: null }],
		};
		expect(traced).toEqual({
			runs: [{ text: "500", origin: created }],
			events: [created],
		});
	});

	it("takes the characters on through a kept line too long to compare", async () => {
		const long = "x".repeat(1001);
		const trail: Trail = {
			versions: [UNSTAGED, AT_MIA],
			lines: [
				{ version: 0, line: 10, text: long, fate: { kind: "kept", below: 1 } },
				{ version: 1, line: 10, text: long, fate: { kind: "at_start" } },
			],
			hunks: [],
			checkout: null,
			unlisted: [],
		};

		const traced = await tracePressed(pressedText("x", trail), miaHistory());

		expect(traced.events).toEqual([
			{
				kind: "edit",
				by: MIA,
				line: long,
				changes: [{ wrote: { from: 0, to: 1 }, earlier: null }],
			},
		]);
	});

	it("credits a change with whitespace it changed on a line the diffs kept", async () => {
		const trail: Trail = {
			versions: [UNSTAGED, AT_MIA],
			lines: [
				{
					version: 0,
					line: 10,
					text: "  maxMs: 500,",
					fate: { kind: "kept", below: 1 },
				},
				{
					version: 1,
					line: 10,
					text: "\tmaxMs: 500,",
					fate: { kind: "at_start" },
				},
			],
			hunks: [],
			checkout: null,
			unlisted: [],
		};

		const traced = await tracePressed(pressedText("  m", trail), miaHistory());

		const indented = {
			kind: "edit",
			by: BY_UNSTAGED,
			line: "  maxMs: 500,",
			changes: [
				{
					wrote: { from: 0, to: 2 },
					earlier: { text: "\t", line: 10, lineText: "\tmaxMs: 500,", from: 0 },
				},
			],
		};
		const created = {
			kind: "edit",
			by: MIA,
			line: "\tmaxMs: 500,",
			changes: [{ wrote: { from: 1, to: 2 }, earlier: null }],
		};
		expect(traced).toEqual({
			runs: [
				{ text: "  ", origin: indented },
				{ text: "m", origin: created },
			],
			events: [indented, created],
		});
	});

	it("takes each character to the line of the hunk it came from", async () => {
		const LEO = aChange({ commit: "leo", path: RETRY, line: 11, before: null });
		const history = miaHistory();
		history.blames("mia", 11, LEO);
		/** An unstaged edit joined Mia's line 10 and Leo's line 11. */
		const joined: Trail = {
			versions: [UNSTAGED, AT_MIA],
			lines: [
				{
					version: 0,
					line: 10,
					text: "alphabeta",
					fate: { kind: "replaced", by: [{ hunk: 0, at: 0 }] },
				},
				{ version: 1, line: 10, text: "alpha", fate: { kind: "at_start" } },
				{ version: 1, line: 11, text: "beta", fate: { kind: "at_start" } },
			],
			hunks: [{ below: 1, removed: [1, 2], added: [0] }],
			checkout: null,
			unlisted: [],
		};

		const traced = await tracePressed(pressedText("beta", joined), history);

		const created = {
			kind: "edit",
			by: LEO,
			line: "beta",
			changes: [{ wrote: { from: 0, to: 4 }, earlier: null }],
		};
		expect(traced).toEqual({
			runs: [{ text: "beta", origin: created }],
			events: [created],
		});
	});

	describe("where the line is too long for the trail to send", () => {
		const LONG = "x".repeat(1_000_001);

		it("takes the characters on through a change that kept it as it was", async () => {
			const trail: Trail = {
				versions: [UNSTAGED, AT_MIA],
				lines: [
					{
						version: 0,
						line: 10,
						text: null,
						fate: { kind: "kept", below: 1 },
					},
					{ version: 1, line: 10, text: null, fate: { kind: "at_start" } },
				],
				hunks: [],
				checkout: null,
				unlisted: [],
			};

			const traced = await tracePressed(
				pressedText("x", trail, LONG),
				miaHistory(),
			);

			expect(traced.events).toEqual([
				{
					kind: "edit",
					by: MIA,
					line: LONG,
					changes: [{ wrote: { from: 0, to: 1 }, earlier: null }],
				},
			]);
		});

		it("blames the line where the view drew a history start", async () => {
			const trail: Trail = {
				versions: [AT_MIA],
				lines: [
					{ version: 0, line: 10, text: null, fate: { kind: "at_start" } },
				],
				hunks: [],
				checkout: null,
				unlisted: [],
			};

			const traced = await tracePressed(
				pressedText("x", trail, LONG),
				miaHistory(),
			);

			expect(traced.events.map((event) => event.by)).toEqual([MIA]);
		});

		it("credits a file git does not track with every character", async () => {
			const trail: Trail = {
				versions: [UNTRACKED],
				lines: [
					{
						version: 0,
						line: 10,
						text: null,
						fate: { kind: "replaced", by: [] },
					},
				],
				hunks: [],
				checkout: null,
				unlisted: [],
			};

			const traced = await tracePressed(
				pressedText("x", trail, LONG),
				miaHistory(),
			);

			expect(traced.events).toEqual([
				{
					kind: "edit",
					by: { commit: null, change: "untracked" },
					line: LONG,
					changes: [{ wrote: { from: 0, to: 1 }, earlier: null }],
				},
			]);
		});
	});

	describe("where the view drew the line as Git's checkout wrote it", () => {
		/** Mia committed `$Id$`, which Git's checkout expands on disk. */
		const EXPANDED: Trail = {
			versions: [UNSTAGED, AT_MIA],
			lines: [
				{
					version: 0,
					line: 10,
					text: "$Id$",
					fate: { kind: "kept", below: 1 },
				},
				{ version: 1, line: 10, text: "$Id$", fate: { kind: "at_start" } },
			],
			hunks: [],
			checkout: "$Id: 0123 $",
			unlisted: [],
		};

		it("credits Git's checkout with the characters it wrote, and the commit with the rest", async () => {
			const traced = await tracePressed(
				pressedText("$Id: 0123 $", EXPANDED),
				miaHistory(),
			);

			const checkedOut = {
				kind: "edit",
				by: CHECKOUT,
				line: "$Id: 0123 $",
				changes: [{ wrote: { from: 3, to: 10 }, earlier: null }],
			};
			const created = {
				kind: "edit",
				by: MIA,
				line: "$Id$",
				changes: [{ wrote: { from: 0, to: 4 }, earlier: null }],
			};
			expect(traced).toEqual({
				runs: [
					{ text: "$Id", origin: created },
					{ text: ": 0123 ", origin: checkedOut },
					{ text: "$", origin: created },
				],
				events: [checkedOut, created],
			});
		});

		it("lists Git's checkout first, then the changes not committed in the order the press passed them, then the commits", async () => {
			const trail: Trail = {
				versions: [UNSTAGED, STAGED, AT_MIA],
				lines: [
					{
						version: 0,
						line: 10,
						text: "abc$Id$",
						fate: { kind: "replaced", by: [{ hunk: 0, at: 0 }] },
					},
					{
						version: 1,
						line: 10,
						text: "ab$Id$",
						fate: { kind: "replaced", by: [{ hunk: 1, at: 0 }] },
					},
					{ version: 2, line: 10, text: "a$Id$", fate: { kind: "at_start" } },
				],
				hunks: [
					{ below: 1, removed: [1], added: [0] },
					{ below: 2, removed: [2], added: [1] },
				],
				checkout: "abc$Id: z $",
				unlisted: [],
			};

			const traced = await tracePressed(
				pressedText("abc$Id: z $", trail),
				miaHistory(),
			);

			expect(traced.events.map((event) => event.by)).toEqual([
				CHECKOUT,
				BY_UNSTAGED,
				BY_STAGED,
				MIA,
			]);
		});

		it("stops at Git's checkout where the line Git stores is too long to send", async () => {
			const trail: Trail = {
				...EXPANDED,
				lines: [
					{ version: 0, line: 10, text: null, fate: { kind: "too_large" } },
				],
			};

			const traced = await tracePressed(
				pressedText("0123", trail),
				miaHistory(),
			);

			const stop = {
				kind: "stopped",
				by: CHECKOUT,
				line: "$Id: 0123 $",
				reason: "too_large",
			};
			expect(traced).toEqual({
				runs: [{ text: "0123", origin: stop }],
				events: [stop],
			});
		});

		describe("where it doubled a character Git stores once", () => {
			const DOUBLED: Trail = {
				versions: [UNSTAGED, AT_MIA],
				lines: [
					{ version: 0, line: 10, text: "x", fate: { kind: "kept", below: 1 } },
					{ version: 1, line: 10, text: "x", fate: { kind: "at_start" } },
				],
				hunks: [],
				checkout: "xx",
				unlisted: [],
			};
			const STORED_X: Reading = {
				kind: "earlier",
				line: 10,
				lineText: "x",
				from: 0,
				to: 1,
			};
			const MATCH: PossibleMatch = {
				kind: "possible_match",
				by: CHECKOUT,
				step: { kind: "checkout" },
				line: "xx",
				characters: { from: 0, to: 2 },
				readings: [STORED_X, { kind: "written" }],
			};

			it("stops on the possible match Git's checkout left", async () => {
				const traced = await tracePressed(
					pressedText("xx", DOUBLED),
					miaHistory(),
				);

				expect(traced.events).toEqual([MATCH]);
			});

			it("follows the characters into the text the reader chose", async () => {
				const choice = { match: MATCH, reading: STORED_X };

				const traced = await tracePressed(
					pressedText("xx", DOUBLED),
					miaHistory(),
					[choice],
				);

				expect(traced.events.map((event) => [event.kind, event.by])).toEqual([
					["edit", CHECKOUT],
					["followed_match", CHECKOUT],
					["edit", MIA],
				]);
			});

			it("still stops where the choice names a change not committed", async () => {
				const step = { kind: "uncommitted", trailLine: 0, below: 1 } as const;

				const traced = await tracePressed(
					pressedText("xx", DOUBLED),
					miaHistory(),
					[{ match: { ...MATCH, step }, reading: STORED_X }],
				);

				expect(traced.events).toEqual([MATCH]);
			});
		});
	});

	describe("where a change had two versions below it, as in a merge", () => {
		const OURS = aChange({
			commit: "ours",
			path: RETRY,
			line: 2,
			before: null,
			time: 2,
		});
		const THEIRS = aChange({
			commit: "theirs",
			path: RETRY,
			line: 2,
			before: null,
			time: 1,
		});
		/** The staged resolution `resolved` of `ours` and `theirs`. */
		function resolution(ours: string, theirs: string, resolved: string): Trail {
			return {
				...RESOLVED,
				lines: [
					{ ...RESOLVED.lines[0], text: resolved },
					{ ...RESOLVED.lines[1], text: ours },
					{ ...RESOLVED.lines[2], text: theirs },
				],
			};
		}
		/** The staged resolution `abc` of `a` in ours and `ab` in theirs. */
		const RESOLVED: Trail = {
			versions: [
				STAGED,
				{ kind: "start", commit: "ours", path: RETRY },
				{ kind: "start", commit: "theirs", path: RETRY },
			],
			lines: [
				{
					version: 0,
					line: 2,
					text: "abc",
					fate: {
						kind: "replaced",
						by: [
							{ hunk: 0, at: 0 },
							{ hunk: 1, at: 0 },
						],
					},
				},
				{ version: 1, line: 2, text: "a", fate: { kind: "at_start" } },
				{ version: 2, line: 2, text: "ab", fate: { kind: "at_start" } },
			],
			hunks: [
				{ below: 1, removed: [1], added: [0] },
				{ below: 2, removed: [2], added: [0] },
			],
			checkout: null,
			unlisted: [],
		};

		/** The one `x` a version below holds, in ours or theirs alike. */
		const EARLIER_X: Reading = {
			kind: "earlier",
			line: 2,
			lineText: "x",
			from: 0,
			to: 1,
		};

		function mergedHistory(): MadeUpHistory {
			const history = new MadeUpHistory();
			history.blames("ours", 2, OURS);
			history.blames("theirs", 2, THEIRS);
			return history;
		}

		it("takes each character to the first version below that holds it, and credits the change with the rest", async () => {
			const traced = await tracePressed(
				pressedText("abc", RESOLVED),
				mergedHistory(),
			);

			const fromOurs = {
				kind: "edit",
				by: OURS,
				line: "a",
				changes: [{ wrote: { from: 0, to: 1 }, earlier: null }],
			};
			const fromTheirs = {
				kind: "edit",
				by: THEIRS,
				line: "ab",
				changes: [{ wrote: { from: 1, to: 2 }, earlier: null }],
			};
			const resolved = {
				kind: "edit",
				by: BY_STAGED,
				line: "abc",
				changes: [{ wrote: { from: 2, to: 3 }, earlier: null }],
			};
			expect(traced).toEqual({
				runs: [
					{ text: "a", origin: fromOurs },
					{ text: "b", origin: fromTheirs },
					{ text: "c", origin: resolved },
				],
				events: [resolved, fromOurs, fromTheirs],
			});
		});

		it("takes characters one version below leaves open to a later one that holds them", async () => {
			const traced = await tracePressed(
				pressedText("xx", resolution("x", "xx", "xx")),
				mergedHistory(),
			);

			const fromTheirs = {
				kind: "edit",
				by: THEIRS,
				line: "xx",
				changes: [{ wrote: { from: 0, to: 2 }, earlier: null }],
			};
			expect(traced).toEqual({
				runs: [{ text: "xx", origin: fromTheirs }],
				events: [fromTheirs],
			});
		});

		it("leaves the possible match in the first version below that leaves one", async () => {
			const traced = await tracePressed(
				pressedText("xx", resolution("x", "x", "xx")),
				mergedHistory(),
			);

			expect(traced.events).toEqual([
				{
					kind: "possible_match",
					by: BY_STAGED,
					step: { kind: "uncommitted", trailLine: 0, below: 1 },
					line: "xx",
					characters: { from: 0, to: 2 },
					readings: [EARLIER_X, { kind: "written" }],
				},
			]);
		});

		it("follows a reading the reader chose in a later version below", async () => {
			const trail = resolution("q", "x", "xx");
			const match: PossibleMatch = {
				kind: "possible_match",
				by: BY_STAGED,
				step: { kind: "uncommitted", trailLine: 0, below: 2 },
				line: "xx",
				characters: { from: 0, to: 2 },
				readings: [EARLIER_X, { kind: "written" }],
			};
			const choice = { match, reading: EARLIER_X };

			const traced = await tracePressed(
				pressedText("xx", trail),
				mergedHistory(),
				[choice],
			);

			const resolved = {
				kind: "edit",
				by: BY_STAGED,
				line: "xx",
				changes: [
					{
						wrote: { from: 1, to: 2 },
						earlier: { text: "q", line: 2, lineText: "q", from: 0 },
					},
				],
			};
			const fromTheirs = {
				kind: "edit",
				by: THEIRS,
				line: "x",
				changes: [{ wrote: { from: 0, to: 1 }, earlier: null }],
			};
			expect(traced).toEqual({
				runs: [
					{ text: "x", origin: fromTheirs },
					{ text: "x", origin: resolved },
				],
				events: [
					resolved,
					{
						kind: "followed_match",
						by: BY_STAGED,
						line: "xx",
						characters: { from: 0, to: 2 },
						choice,
					},
					fromTheirs,
				],
			});
		});
	});

	describe("where two earlier texts fit the same characters", () => {
		const SUMMED: Trail = {
			versions: [UNSTAGED, AT_MIA],
			lines: [
				{
					version: 0,
					line: 10,
					text: "f(x) + f(x)",
					fate: { kind: "replaced", by: [{ hunk: 0, at: 0 }] },
				},
				{ version: 1, line: 10, text: "f(x)", fate: { kind: "at_start" } },
			],
			hunks: [{ below: 1, removed: [1], added: [0] }],
			checkout: null,
			unlisted: [],
		};
		const SECOND_CALL = {
			...pressedText("f(x)", SUMMED),
			from: 7,
			to: 11,
		};
		const EARLIER_CALL: Reading = {
			kind: "earlier",
			line: 10,
			lineText: "f(x)",
			from: 0,
			to: 4,
		};
		const MATCH: PossibleMatch = {
			kind: "possible_match",
			by: BY_UNSTAGED,
			step: { kind: "uncommitted", trailLine: 0, below: 1 },
			line: "f(x) + f(x)",
			characters: { from: 7, to: 11 },
			readings: [EARLIER_CALL, { kind: "written" }],
		};

		it("stops on a possible match the change not committed left", async () => {
			const traced = await tracePressed(SECOND_CALL, miaHistory());

			expect(traced).toEqual({
				runs: [{ text: "f(x)", origin: MATCH }],
				events: [MATCH],
			});
		});

		it("follows the characters into the earlier text the reader chose", async () => {
			const choice = { match: MATCH, reading: EARLIER_CALL };

			const traced = await tracePressed(SECOND_CALL, miaHistory(), [choice]);

			const created = {
				kind: "edit",
				by: MIA,
				line: "f(x)",
				changes: [{ wrote: { from: 0, to: 4 }, earlier: null }],
			};
			expect(traced).toEqual({
				runs: [{ text: "f(x)", origin: created }],
				events: [
					{
						kind: "followed_match",
						by: BY_UNSTAGED,
						line: "f(x) + f(x)",
						characters: { from: 7, to: 11 },
						choice,
					},
					created,
				],
			});
		});

		it.each([
			[
				"another line of the trail",
				{ kind: "uncommitted", trailLine: 1, below: 1 } as const,
			],
			[
				"another version below",
				{ kind: "uncommitted", trailLine: 0, below: 2 } as const,
			],
			["a commit", { kind: "commit", commit: "mia", line: 10 } as const],
			["Git's checkout", { kind: "checkout" } as const],
		])("still stops where the choice names %s", async (_where, step) => {
			const traced = await tracePressed(SECOND_CALL, miaHistory(), [
				{ match: { ...MATCH, step }, reading: EARLIER_CALL },
			]);

			expect(traced.events).toEqual([MATCH]);
		});
	});

	it("names the version below where a kept line leaves a possible match", async () => {
		/** The trail quotes line 9 beside the kept line it follows. */
		const spaced: Trail = {
			versions: [UNSTAGED, AT_MIA],
			lines: [
				{
					version: 0,
					line: 10,
					text: "f(a,  b)",
					fate: { kind: "kept", below: 2 },
				},
				{ version: 1, line: 9, text: "g()", fate: null },
				{ version: 1, line: 10, text: "f(a, b)", fate: { kind: "at_start" } },
			],
			hunks: [],
			checkout: null,
			unlisted: [],
		};

		const traced = await tracePressed(pressedText("  ", spaced), miaHistory());

		expect(traced.events).toEqual([
			{
				kind: "possible_match",
				by: BY_UNSTAGED,
				step: { kind: "uncommitted", trailLine: 0, below: 1 },
				line: "f(a,  b)",
				characters: { from: 4, to: 6 },
				readings: [
					{ kind: "earlier", line: 10, lineText: "f(a, b)", from: 4, to: 5 },
					{ kind: "written" },
				],
			},
		]);
	});

	describe("where the trace cannot go further", () => {
		it("stops where the line or a hunk that wrote it is too large for the trail", async () => {
			const trail: Trail = {
				versions: [UNSTAGED],
				lines: [
					{ version: 0, line: 10, text: "maxMs", fate: { kind: "too_large" } },
				],
				hunks: [],
				checkout: null,
				unlisted: [],
			};

			const traced = await tracePressed(pressedText("Ms", trail), miaHistory());

			const stop = {
				kind: "stopped",
				by: BY_UNSTAGED,
				line: "maxMs",
				reason: "too_large",
			};
			expect(traced).toEqual({
				runs: [{ text: "Ms", origin: stop }],
				events: [stop],
			});
		});

		it("stops where whitespace a change kept is too large to compare", async () => {
			const kept = "x".repeat(1000);
			const reindented = ` ${kept}`;
			const trail: Trail = {
				versions: [UNSTAGED, AT_MIA],
				lines: [
					{
						version: 0,
						line: 10,
						text: reindented,
						fate: { kind: "kept", below: 1 },
					},
					{ version: 1, line: 10, text: kept, fate: { kind: "at_start" } },
				],
				hunks: [],
				checkout: null,
				unlisted: [],
			};

			const traced = await tracePressed(pressedText("xx", trail), miaHistory());

			expect(traced.events).toEqual([
				{
					kind: "stopped",
					by: BY_UNSTAGED,
					line: reindented,
					reason: "too_large",
				},
			]);
		});
	});
});
