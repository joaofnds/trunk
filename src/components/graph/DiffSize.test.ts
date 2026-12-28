import { render, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import { diffSizeSegment } from "../../__tests__/helpers/graph/diff-size-segment.js";
import { tooltipOver } from "../../__tests__/helpers/hovered-tooltip.js";
import DiffSize from "./DiffSize.svelte";

describe(DiffSize, () => {
	const both = { insertions: 12, deletions: 3, files_changed: 4 };

	it("draws the lines added and the lines deleted, each at least a sliver", () => {
		render(DiffSize, { stat: both });

		expect(diffSizeSegment("add")).toHaveClass("min-w-px");
		expect(diffSizeSegment("delete")).toHaveClass("min-w-px");
	});

	it("fills its bar with the two sides, shared by their lines", () => {
		render(DiffSize, { stat: both });

		expect(diffSizeSegment("add")).toHaveStyle({ flexGrow: 12 });
		expect(diffSizeSegment("delete")).toHaveStyle({ flexGrow: 3 });
	});

	it("starts its bar at the column's edge, sized by how much changed", () => {
		render(DiffSize, { stat: both });

		const bar = screen.getByTestId("diff-stat-bar");
		expect(screen.getByTestId("diff-stat").firstElementChild).toBe(bar);
		expect(bar.style.width).toMatch(/%$/);
	});

	it("says its counts to a screen reader and draws none", () => {
		render(DiffSize, { stat: both });

		expect(screen.getByText("+12 −3, 4 files changed")).toHaveClass("sr-only");
		expect(screen.getByTestId("diff-stat")).toHaveTextContent(
			/^\+12 −3, 4 files changed$/,
		);
	});

	it("shows its counts in a tooltip", async () => {
		render(DiffSize, { stat: both });

		const tooltip = tooltipOver(screen.getByTestId("diff-stat"));

		expect(tooltip).toBe("+12 −3, 4 files changed");
	});

	it("counts one file in the singular", () => {
		render(DiffSize, { stat: { ...both, files_changed: 1 } });

		expect(screen.getByText("+12 −3, 1 file changed")).toBeInTheDocument();
	});

	it("rounds the outer end of each segment", () => {
		render(DiffSize, { stat: both });

		expect(diffSizeSegment("add")).toHaveClass("rounded-l-full");
		expect(diffSizeSegment("delete")).toHaveClass("rounded-r-full");
	});

	it.each([
		{ only: "add", insertions: 50, deletions: 0, other: "delete" },
		{ only: "delete", insertions: 0, deletions: 50, other: "add" },
	] as const)(
		"rounds both ends of a bar that only has $only lines",
		({ only, other, insertions, deletions }) => {
			render(DiffSize, { stat: { insertions, deletions, files_changed: 1 } });

			expect(diffSizeSegment(only)).toHaveClass("rounded-full");
			expect(diffSizeSegment(other)).toBeNull();
		},
	);

	it("marks files that changed with no line to count", () => {
		render(DiffSize, {
			stat: { insertions: 0, deletions: 0, files_changed: 3 },
		});

		expect(screen.getByTestId("diff-stat-neutral")).toBeInTheDocument();
		expect(screen.queryByTestId("diff-stat-bar")).toBeNull();
	});

	it("draws nothing for a commit that changes no file", () => {
		render(DiffSize, {
			stat: { insertions: 0, deletions: 0, files_changed: 0 },
		});

		const drawn = screen.getByTestId("diff-stat").children;
		expect(Array.from(drawn).map(({ className }) => className)).toEqual([
			"sr-only",
		]);
	});

	it("holds the place of a size not worked out yet", () => {
		render(DiffSize);

		expect(screen.getByTestId("diff-stat")).toHaveTextContent("—");
		expect(screen.queryByTestId("diff-stat-bar")).toBeNull();
	});
});
