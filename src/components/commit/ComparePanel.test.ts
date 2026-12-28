import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	getAllByTooltip,
	getByTooltip,
} from "../../__tests__/helpers/by-tooltip.js";
import {
	base,
	showComparison,
} from "../../__tests__/helpers/commit/shown-comparison.js";
import { tooltipOver } from "../../__tests__/helpers/hovered-tooltip.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { exactLabel } from "../../lib/relative-time.js";
import ComparePanel from "./ComparePanel.svelte";

describe(ComparePanel, () => {
	let host: RepositoryReadHost;

	beforeEach(() => {
		host = RepositoryReadHost.untilTestEnds();
	});

	it("reads from the base to the target", () => {
		showComparison();

		expect(screen.getByTestId("compare-header")).toHaveTextContent(
			/aaaa111.*bbbb222/,
		);
	});

	it("opens a file from its list", async () => {
		const asked = showComparison();

		await fireEvent.click(getByTooltip(document.body, "src/main.ts"));

		expect(asked).toEqual(["open src/main.ts"]);
	});

	it.each([
		["Swap comparison direction", "swap"],
		["Close comparison", "close"],
	])("answers a small ghost button named %s", async (name, action) => {
		const asked = showComparison();

		await press(name);

		expect(asked).toEqual([action]);
		expect(screen.getByRole("button", { name })).toHaveClass(
			"w-control-sm",
			"bg-transparent",
		);
	});

	describe("from before the first commit", () => {
		it("says so, and cannot be swapped", () => {
			showComparison({ base: null });

			expect(screen.getByTestId("compare-header")).toHaveTextContent(
				/^Before the first commit/,
			);
			expect(
				screen.getByRole("button", { name: "Swap comparison direction" }),
			).toBeDisabled();
		});
	});

	describe("each commit", () => {
		it("shows its author and age", () => {
			showComparison();

			expect(screen.getAllByText("Test User")).toHaveLength(2);
			expect(screen.getAllByText(/ago$/)).toHaveLength(2);
		});

		it("sets its SHA in a plain badge", () => {
			showComparison();

			expect(
				getAllByTooltip(document.body, "Copy SHA").map((sha) =>
					sha.textContent?.trim(),
				),
			).toEqual(["aaaa111", "bbbb222"]);
			expect(screen.getByText("aaaa111")).toHaveClass(
				"bg-surface-chip",
				"font-mono",
				"font-medium",
				"text-text",
			);
		});

		it("copies its full oid from its SHA", async () => {
			showComparison();

			await press("aaaa111");

			expect(host.clipboard.text).toBe(base.oid);
		});

		it("names its exact date, and shows it on hover", async () => {
			showComparison();
			const exact = exactLabel(base.author_timestamp);
			const [age] = screen.getAllByText(/ago$/);

			const tooltip = tooltipOver(age);

			expect(age).toHaveAttribute("aria-label", exact);
			expect(tooltip).toBe(exact);
		});
	});

	describe("counting what changed", () => {
		// The totals hold a rename the list splits in two as one file, and the
		// count has to agree with the list under it.
		it("counts the files listed and totals the lines", () => {
			showComparison();

			expect(screen.getByText("1 file changed")).toBeInTheDocument();
			expect(screen.getByText("+48")).toBeInTheDocument();
			expect(screen.getByText("−102")).toBeInTheDocument();
		});

		it("counts the files alone until the lines are counted", () => {
			showComparison({ stat: null });

			expect(screen.getByText("1 file changed")).toBeInTheDocument();
			expect(screen.queryByText("+48")).toBeNull();
		});
	});
});
