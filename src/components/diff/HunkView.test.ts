import { screen, within } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import { COMPOSER_ROW } from "../../__tests__/helpers/composer-parts.js";
import { hunksWith } from "../../__tests__/helpers/diff/diff-hunks.js";
import { lineOf } from "../../__tests__/helpers/diff/diff-lines.js";
import { threadsWith } from "../../__tests__/helpers/diff/diff-threads.js";
import { FakeSelectedLines } from "../../__tests__/helpers/diff/fake-selected-lines.js";
import {
	COMPOSER_TEXT,
	composerOn,
} from "../../__tests__/helpers/diff/open-composer.js";
import {
	selecting,
	showInline,
} from "../../__tests__/helpers/diff/shown-hunks.js";
import { markerOn } from "../../__tests__/helpers/diff/thread-markers.js";
import {
	COMMENT_ROW,
	DIFF_CONTENT,
	DIFF_LINE,
	DIFF_ROWS,
} from "../../__tests__/helpers/diff-parts.js";
import { threadOn } from "../../__tests__/helpers/diff-row-fixture.js";
import { reportWidthOf } from "../../__tests__/helpers/fake-resize-observer.js";
import { measurementsOf } from "../../__tests__/helpers/measurements-of.js";
import { textsOf } from "../../__tests__/helpers/texts-of.js";
import { CONTROL_SM_HEIGHT } from "../../lib/chrome-heights.js";
import { HUNK_HEADER_HEIGHT } from "../../lib/diff/diff-row-heights.js";
import HunkView from "./HunkView.svelte";

describe(HunkView, () => {
	it("measures what building the rows and their heights was about", async () => {
		const measurements = await measurementsOf(() => showInline());

		expect(measurements.get("diff.buildRows")).toEqual({ lines: 4 });
		expect(measurements.get("diff.rowHeights")).toEqual({
			rows: 5,
			wrap: "false",
		});
	});

	it("leaves room under the last line for the selection's actions to hang into", () => {
		const { container } = showInline();

		const linesHeight = 4 * 18;
		expect(container.querySelector(DIFF_CONTENT)).toHaveStyle({
			height: `${HUNK_HEADER_HEIGHT + linesHeight + CONTROL_SM_HEIGHT}px`,
		});
	});

	describe("a selection", () => {
		it("is outlined at its first and last line", () => {
			showInline({ hunks: selecting([0, 1]) });

			expect(lineOf("context before")).toHaveClass(
				"in-selection",
				"selection-first",
			);
			expect(lineOf("removed one")).toHaveClass(
				"in-selection",
				"selection-last",
			);
		});

		it("holds its actions on its last line", () => {
			showInline({ hunks: selecting([0, 1]) });

			expect(
				within(lineOf("removed one")).getByRole("button", {
					name: "Comment on 2 Lines",
				}),
			).toBeVisible();
		});
	});

	it("offers no handle on a line the diff does not select", () => {
		showInline({
			hunks: hunksWith({
				selection: new FakeSelectedLines({
					selects: ({ origin }) => origin !== "Context",
				}),
			}),
		});

		expect(within(lineOf("context before")).queryByRole("button")).toBeNull();
	});

	describe("threads", () => {
		it("are counted beside the numbers of the line they hang on", () => {
			showInline({
				threads: threadsWith({
					all: [threadOn("t1", "New", 11), threadOn("t2", "New", 11)],
				}),
			});

			expect(markerOn("added one")).toHaveTextContent("2");
			expect(markerOn("context before")).toBeNull();
		});

		it("are counted in the most urgent of their states", () => {
			showInline({
				threads: threadsWith({
					all: [
						{ ...threadOn("t1", "New", 11), state: "done" },
						{ ...threadOn("t2", "New", 11), state: "addressed" },
					],
				}),
			});

			expect(
				markerOn("added one")?.style.getPropertyValue("--thread-tone"),
			).toBe("var(--color-thread-addressed)");
		});

		it("stay at the pane's left edge while the code pans", () => {
			const { container } = showInline({
				threads: threadsWith({ all: [threadOn("t1", "New", 11)] }),
			});

			expect(
				container.querySelector(`${DIFF_ROWS} ${COMMENT_ROW}`),
			).toHaveStyle("position: sticky; left: 0");
		});
	});

	describe("the open composer", () => {
		it("sits under the line its comment ends on", () => {
			const { container } = showInline({ composer: composerOn(10) });

			const rows = textsOf(
				container,
				`${DIFF_ROWS} :is(${DIFF_LINE}, ${COMPOSER_ROW})`,
			);
			expect(rows.slice(0, 3)).toEqual([
				expect.stringContaining("context before"),
				expect.stringContaining(COMPOSER_TEXT),
				expect.stringContaining("removed one"),
			]);
		});

		it("pushes down the lines under it as it grows", () => {
			const observed = reportWidthOf(
				(element) => element.matches(COMPOSER_ROW),
				900,
			);
			const { container } = showInline({ composer: composerOn(10) });

			observed.resize(900, 260);

			const linesHeight = 4 * 18;
			expect(container.querySelector(DIFF_CONTENT)).toHaveStyle({
				height: `${HUNK_HEADER_HEIGHT + linesHeight + 260 + CONTROL_SM_HEIGHT}px`,
			});
		});

		it("stays at the pane's left edge while the code pans", () => {
			showInline({ composer: composerOn(10) });

			expect(screen.getByText(COMPOSER_TEXT).closest(COMPOSER_ROW)).toHaveStyle(
				"position: sticky; left: 0",
			);
		});
	});
});
