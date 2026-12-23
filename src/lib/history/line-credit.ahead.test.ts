import { beforeEach, describe, expect, it } from "vitest";
import {
	COMMIT_SIDES,
	CreditedReader,
} from "../../__tests__/helpers/credited-reader.js";
import {
	added,
	changedFile,
	hunkWith,
	removed,
} from "../../__tests__/helpers/diff-row-fixture.js";
import { aLineAuthor } from "../../__tests__/helpers/fake-line-authors.js";
import { LineCredit } from "./line-credit.svelte.js";

const old = removed("retry(1000)", 7);
const line = added("retry(2500)", 12);
const next = added("retry(5000)", 13);
const { before, after } = COMMIT_SIDES;

function changedAt(path: string) {
	return changedFile([hunkWith("@@ -7 +12,2 @@", [old, line, next])], path);
}

describe(LineCredit, () => {
	describe("in a file read ahead of the reader", () => {
		const file = changedAt("src/main.ts");
		let reader: CreditedReader;

		beforeEach(() => {
			reader = new CreditedReader();
		});

		function filesRead() {
			return reader.authors.asked.map(({ path, side }) => ({ path, side }));
		}

		it("answers the first line the pointer moves to at once", async () => {
			await reader.credit.readAhead(file);

			void reader.credit.point(file, next, "new");

			expect(reader.credit.answer).toMatchObject({
				change: { name: "Line 13" },
			});
		});

		it("answers a removed line at once too", async () => {
			reader.authors.seedAt(before, 7, aLineAuthor("Bo Chen"));
			await reader.credit.readAhead(file);

			void reader.credit.point(file, old, "old");

			expect(reader.credit.answer).toMatchObject({
				change: { name: "Bo Chen" },
			});
		});

		it("names no line", async () => {
			await reader.credit.readAhead(file);

			expect(reader.credit.answer).toEqual({ status: "none" });
			expect(reader.credit.chosenLine).toBeNull();
		});

		it("reads each version once, however often it is read ahead", async () => {
			await reader.credit.readAhead(file);
			await reader.credit.readAhead(file);

			expect(reader.authors.asked).toMatchObject([
				{ side: after, lines: { first: 12, last: 13 } },
				{ side: before, lines: { first: 7, last: 7 } },
			]);
		});

		it("reads the line the reader moves to before the rest", async () => {
			reader.authors.hold();
			const ahead = reader.credit.readAhead(changedAt("a.ts"));

			void reader.credit.point(changedAt("b.ts"), line, "new");
			reader.authors.release();
			await ahead;

			expect(filesRead()).toEqual([
				{ path: "a.ts", side: after },
				{ path: "b.ts", side: after },
				{ path: "a.ts", side: before },
			]);
		});

		it("leaves the rest of a file once another is read ahead", async () => {
			reader.authors.hold();
			const first = reader.credit.readAhead(changedAt("a.ts"));

			const second = reader.credit.readAhead(changedAt("b.ts"));
			reader.authors.release();
			await Promise.all([first, second]);

			expect(filesRead()).toEqual([
				{ path: "a.ts", side: after },
				{ path: "b.ts", side: after },
				{ path: "b.ts", side: before },
			]);
		});

		it("still reads the reader's line after a file with nothing to read", async () => {
			await reader.credit.readAhead(changedFile([]));

			await reader.credit.point(file, line, "new");

			expect(reader.credit.answer).toMatchObject({
				change: { name: "Line 12" },
			});
		});

		it("tries again where the read ahead failed and the reader moves there", async () => {
			reader.authors.failOn(12, "git is busy");
			await reader.credit.readAhead(file);

			await reader.credit.point(file, next, "new");

			expect(filesRead().filter(({ side }) => side === after)).toHaveLength(2);
		});

		it("reads nothing with the credit turned off", async () => {
			reader.enabled = false;

			await reader.credit.readAhead(file);

			expect(reader.authors.asked).toEqual([]);
		});

		it("leaves the rest of the file once the credit is turned off", async () => {
			reader.authors.hold();
			const ahead = reader.credit.readAhead(file);

			reader.enabled = false;
			reader.authors.release();
			await ahead;

			expect(filesRead()).toEqual([{ path: "src/main.ts", side: after }]);
		});
	});
});
