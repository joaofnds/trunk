import { beforeEach, describe, expect, it } from "vitest";
import {
	aLineAuthor,
	FakeLineAuthors,
} from "../../__tests__/helpers/fake-line-authors.js";
import { pathKey } from "../files/file-status.js";
import type { ShownLines } from "../files/shown-file.js";
import type { Credits } from "./line-author.js";
import { RememberedLineAuthors } from "./remembered-line-authors.js";

const LINES: ShownLines = {
	side: { type: "commit", oid: "c0ffee0000000000000000000000000000000000" },
	path: pathKey("src/backoff.ts"),
	lines: { first: 12, last: 12 },
	shownId: null,
	ignoreWhitespace: false,
};

function linesOf(path: string): ShownLines {
	return { ...LINES, path: pathKey(path) };
}

describe(RememberedLineAuthors, () => {
	let git: FakeLineAuthors;

	function remembered(capacity = 10): RememberedLineAuthors {
		return new RememberedLineAuthors(git, capacity);
	}

	function pathsAsked(): string[] {
		return git.asked.map((span) => span.path);
	}

	beforeEach(() => {
		git = new FakeLineAuthors();
		git.seed(12, aLineAuthor("Ana Lima"));
	});

	it("answers the same lines from the first read of them", async () => {
		const authors = remembered();
		await authors.creditsOf(LINES);

		const again = await authors.creditsOf({ ...LINES });

		expect(again).toEqual({
			status: "credited",
			changes: [aLineAuthor("Ana Lima")],
		});
		expect(git.asked).toHaveLength(1);
	});

	it("reads lines once that are asked for again while they are read", async () => {
		const authors = remembered();
		git.hold();
		const first = authors.creditsOf(LINES);
		const second = authors.creditsOf(LINES);

		git.release();
		await Promise.all([first, second]);

		expect(git.asked).toHaveLength(1);
	});

	it("reads other lines of the file on their own", async () => {
		const authors = remembered();
		await authors.creditsOf(LINES);

		await authors.creditsOf({ ...LINES, lines: { first: 13, last: 13 } });

		expect(git.asked).toHaveLength(2);
	});

	it("reads again once told to forget", async () => {
		const authors = remembered();
		await authors.creditsOf(LINES);

		authors.forget();
		await authors.creditsOf(LINES);

		expect(git.asked).toHaveLength(2);
	});

	it("reads again after a read that failed", async () => {
		const authors = remembered();
		git.failOn(12, "git is busy");
		await expect(authors.creditsOf(LINES)).rejects.toThrow("git is busy");

		await expect(authors.creditsOf(LINES)).rejects.toThrow("git is busy");

		expect(git.asked).toHaveLength(2);
	});

	it("keeps what it read since it forgot when a read from before fails", async () => {
		const before = Promise.withResolvers<Credits>();
		const since = Promise.withResolvers<Credits>();
		const reads = [before, since];
		const authors = new RememberedLineAuthors(
			{
				creditsOf: () => {
					const read = reads.shift();
					if (!read) throw new Error("asked for more than two reads");

					return read.promise;
				},
			},
			10,
		);
		const stale = authors.creditsOf(LINES);
		authors.forget();
		const current = authors.creditsOf(LINES);

		before.reject(new Error("git is busy"));
		await expect(stale).rejects.toThrow("git is busy");

		expect(authors.creditsOf(LINES)).toBe(current);
	});

	it("forgets the read asked for longest ago past its capacity", async () => {
		const authors = remembered(2);
		for (const path of ["a.ts", "b.ts", "a.ts", "c.ts"]) {
			await authors.creditsOf(linesOf(path));
		}

		await authors.creditsOf(linesOf("a.ts"));
		await authors.creditsOf(linesOf("b.ts"));

		expect(pathsAsked()).toEqual(["a.ts", "b.ts", "c.ts", "b.ts"]);
	});
});
