import { screen, within } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import { hunksWith } from "../../__tests__/helpers/diff/diff-hunks.js";
import { gutterOf } from "../../__tests__/helpers/diff/diff-lines.js";
import { threadsWith } from "../../__tests__/helpers/diff/diff-threads.js";
import { FakeSelectedLines } from "../../__tests__/helpers/diff/fake-selected-lines.js";
import {
	selecting,
	showSideBySide,
} from "../../__tests__/helpers/diff/shown-hunks.js";
import { halvesOf } from "../../__tests__/helpers/diff/split-halves.js";
import { markerOn } from "../../__tests__/helpers/diff/thread-markers.js";
import {
	BINARY_ROW,
	COMMENT_ROW,
	DIFF_CONTENT,
	DIFF_ROWS,
	HUNK_HEADER,
	SPLIT_HALF,
	SPLIT_ROW,
} from "../../__tests__/helpers/diff-parts.js";
import {
	binaryFile,
	threadOn,
} from "../../__tests__/helpers/diff-row-fixture.js";
import { CONTROL_SM_HEIGHT } from "../../lib/chrome-heights.js";
import { FIXED_ROW_HEIGHTS } from "../../lib/diff/diff-row-heights.js";
import SplitView from "./SplitView.svelte";

describe(SplitView, () => {
	it("draws both halves of every row, the empty one tinted", () => {
		const { container } = showSideBySide();

		const rows = Array.from(container.querySelectorAll(SPLIT_ROW), (row) =>
			Array.from(row.querySelectorAll(SPLIT_HALF), (half) =>
				half.classList.contains("split-phantom") ? "empty" : "code",
			),
		);
		expect(rows).toEqual([
			["code", "code"],
			["code", "code"],
			["code", "empty"],
		]);
	});

	it("leaves room under the last row for the selection's actions to hang into", () => {
		const { container } = showSideBySide();

		const rowsHeight = 3 * 18;
		expect(container.querySelector(DIFF_CONTENT)).toHaveStyle({
			height: `${FIXED_ROW_HEIGHTS.hunkHeader + rowsHeight + CONTROL_SM_HEIGHT}px`,
		});
	});

	it("gives the hunk header the height its rows are placed by", () => {
		const { container } = showSideBySide();

		expect(container.querySelector(HUNK_HEADER)).toHaveStyle({
			height: `${FIXED_ROW_HEIGHTS.hunkHeader}px`,
		});
	});

	it("shows a binary file as one notice across both halves", () => {
		const { container } = showSideBySide({
			file: binaryFile(),
		});

		const notice = container.querySelector(BINARY_ROW);
		expect(notice).toHaveTextContent("Binary file");
		expect(notice).toHaveStyle({ width: `${window.innerWidth}px` });
		expect(container.querySelector(SPLIT_ROW)).toBeNull();
	});

	describe("threads", () => {
		it("are counted beside the numbers of their own side", () => {
			showSideBySide({
				threads: threadsWith({
					all: [threadOn("new", "New", 11), threadOn("old", "Old", 12)],
				}),
			});

			expect(markerOn("added one")).toHaveTextContent("1");
			expect(markerOn("removed two")).toHaveTextContent("1");
			expect(markerOn("removed one")).toBeNull();
		});

		it("sit under their row, across both halves", () => {
			const { container } = showSideBySide({
				threads: threadsWith({ all: [threadOn("t1", "New", 11)] }),
			});

			const thread = container.querySelector(`${DIFF_ROWS} ${COMMENT_ROW}`);
			expect(thread).toHaveStyle({ width: `${window.innerWidth}px` });
			expect(
				gutterOf("added one").compareDocumentPosition(thread as Node),
			).toBe(Node.DOCUMENT_POSITION_FOLLOWING);
		});
	});

	describe("a selection", () => {
		it("marks both halves of a context line", () => {
			showSideBySide({
				hunks: hunksWith({
					selection: new FakeSelectedLines({ lines: [0] }),
				}),
			});

			const { old, new: current } = halvesOf("context before");
			expect(old).toHaveClass("in-selection");
			expect(current).toHaveClass("in-selection");
		});

		it("holds its actions on the row of its last line", () => {
			showSideBySide({ hunks: selecting([0, 3]) });

			const row = screen.getByText("added one").closest(SPLIT_ROW);
			expect(
				within(row as HTMLElement).getByRole("button", {
					name: "Comment on 2 lines",
				}),
			).toBeVisible();
		});
	});

	it("offers no handle in either half of a line the diff does not select", () => {
		showSideBySide({
			hunks: hunksWith({
				selection: new FakeSelectedLines({
					selects: ({ origin }) => origin !== "Context",
				}),
			}),
		});

		const { old, new: current } = halvesOf("context before");
		expect(within(old).queryByRole("button")).toBeNull();
		expect(within(current).queryByRole("button")).toBeNull();
	});
});
