import { describe, expect, it } from "vitest";
import { wrappedAt } from "../../__tests__/helpers/commit/wrapped-at.js";
import { unwrapped } from "./commit-body-unwrap.js";

const PROSE =
	"A comment on uncommitted work is anchored to a snapshot of every file. Any edit anywhere in the repository made the snapshot out of date, so the comment read as stale although its own file had not changed.";

const LINK =
	"https://github.com/JetBrains/intellij-community/blob/idea/251.23774.435/plugins/git4idea/src/dialog.kt";

describe(unwrapped, () => {
	it.each([64, 72, 80, 100])(
		"sets a paragraph wrapped at %d columns back on one line",
		(column) => {
			expect(unwrapped(wrappedAt(column, PROSE))).toBe(PROSE);
		},
	);

	it("keeps the empty line between two paragraphs", () => {
		const body = `${wrappedAt(72, PROSE)}\n\n${wrappedAt(72, PROSE)}`;

		expect(unwrapped(body)).toBe(`${PROSE}\n\n${PROSE}`);
	});

	it("sets a wrapped list item back on one line under its own marker", () => {
		const item = wrappedAt(70, PROSE).replaceAll("\n", "\n  ");

		expect(unwrapped(`- ${item}\n- ${item}`)).toBe(`- ${PROSE}\n- ${PROSE}`);
	});

	it("carries a sentence on past a bracketed link longer than the column", () => {
		const prose = `${PROSE} The JetBrains IDEs do the same (${LINK}). ${PROSE}`;

		expect(unwrapped(wrappedAt(72, prose))).toBe(prose);
	});

	it.each([
		{
			kind: "a list whose lines carry no marker",
			body: "read the refs\nread the stashes\nlay the commits out in lanes",
		},
		{
			kind: "a line that ended before it had to",
			body: "Fixed the crash.\nThe parser read past the end of the buffer when a file held no newline.",
		},
		{
			kind: "indented code",
			body: `Run this in the repository that holds the branch you want to move over:\n\n    git rebase --onto main feature~3 feature --exec "just check" --autostash\n    git push --force-with-lease`,
		},
		{
			kind: "a quote",
			body: "> The branch you are on has no commits of its own to keep, so nothing here\n> would be lost by leaving it.",
		},
		{
			kind: "a table",
			body: "| client | what it draws where a wrapped paragraph meets a narrow pane    |\n| ------ | --------------------------------------------------------------- |",
		},
		{
			kind: "trailers",
			body: "Co-authored-by: Ada Lovelace of the Analytical Engine <ada@example.com>\nSigned-off-by: Grace Hopper of the Harvard Mark One <grace@example.com>",
		},
		{
			kind: "links that each have a line",
			body: `Read from the source of each of the clients that draw this pane at all:\n${LINK}\n${LINK}`,
		},
	])("keeps $kind as written", ({ body }) => {
		expect(unwrapped(body)).toBe(body);
	});

	it("keeps what stands between two fences as written", () => {
		const fenced = `\`\`\`\n${wrappedAt(72, PROSE)}\n\`\`\``;

		expect(unwrapped(`${fenced}\n${wrappedAt(72, PROSE)}`)).toBe(
			`${fenced}\n${PROSE}`,
		);
	});
});
