import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it, onTestFinished, vi } from "vitest";
import { press } from "../__tests__/helpers/press-button.js";
import { RepositoryReadHost } from "../__tests__/helpers/repository-read-host.js";
import { base, showComparison } from "../__tests__/helpers/shown-comparison.js";
import { exactLabel } from "../lib/relative-time.js";
import { SHOW_DELAY_MS } from "../lib/tooltip.js";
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

		await fireEvent.click(screen.getByTitle("src/main.ts"));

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

	describe("from the empty tree", () => {
		it("says so, and cannot be swapped", () => {
			showComparison({ base: null });

			expect(screen.getByTestId("compare-header")).toHaveTextContent(
				"empty tree",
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
				screen.getAllByTitle("Copy SHA").map((sha) => sha.textContent?.trim()),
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

		it("names its exact date, and shows it on hover", () => {
			vi.useFakeTimers();
			onTestFinished(() => {
				document.querySelector(".tooltip-pop")?.remove();
				vi.useRealTimers();
			});
			showComparison();
			const exact = exactLabel(base.author_timestamp);
			const [age] = screen.getAllByText(/ago$/);

			age.dispatchEvent(new MouseEvent("mouseenter"));
			vi.advanceTimersByTime(SHOW_DELAY_MS);

			expect(age).toHaveAttribute("aria-label", exact);
			expect(age).not.toHaveAttribute("title");
			expect(document.querySelector(".tooltip-pop")).toHaveTextContent(exact);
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
