import { screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import { getByTooltip } from "../../__tests__/helpers/by-tooltip.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import {
	aCommitDetail,
	ShownCommitDetail,
} from "../../__tests__/helpers/shown-commit-detail.js";
import CommitDetail from "./CommitDetail.svelte";

describe(CommitDetail, () => {
	it("names the commit's author", async () => {
		await ShownCommitDetail.show();

		expect(screen.getByText("Test User")).toBeInTheDocument();
		expect(screen.getByText("test@test.com")).toBeInTheDocument();
	});

	it("closes from its close button", async () => {
		const pane = await ShownCommitDetail.show();

		await press("Close commit detail");

		expect(pane.closes).toBe(1);
	});

	describe("the commit's id", () => {
		it("reads short, in a plain badge", async () => {
			await ShownCommitDetail.show();

			const badge = getByTooltip(document.body, "Copy SHA");

			expect(badge).toHaveTextContent("abc123d");
			expect(badge).toHaveClass(
				"bg-surface-chip",
				"font-mono",
				"font-medium",
				"text-text",
			);
		});

		it("is copied whole on a click", async () => {
			const { clipboard } = RepositoryReadHost.untilTestEnds();
			await ShownCommitDetail.show();

			await press("abc123d");

			expect(clipboard.text).toBe("abc123def456");
		});
	});

	describe("with a merge", () => {
		const merge = aCommitDetail({
			parent_oids: ["first00aaa", "second0bbb", "third00ccc"],
		});

		it("names the first parent its changes are against", async () => {
			await ShownCommitDetail.show({ commitDetail: merge });

			expect(
				screen.getByText("Changes against the first parent,"),
			).toHaveTextContent("Changes against the first parent, first00");
		});

		it("offers to compare it with each parent but the first", async () => {
			await ShownCommitDetail.show({ commitDetail: merge });

			const offers = screen.getAllByRole("button", { name: /^Compare with/ });

			expect(offers.map((button) => button.textContent?.trim())).toEqual([
				"Compare with second0",
				"Compare with third00",
			]);
		});

		it("compares it with the parent a button names", async () => {
			const pane = await ShownCommitDetail.show({ commitDetail: merge });

			await press("Compare with third00");

			expect(pane.compared).toEqual(["third00ccc"]);
		});
	});

	it.each([
		{ what: "a commit with one parent", commitDetail: aCommitDetail() },
		{
			what: "a stash, whose later parents hold what it saved",
			commitDetail: aCommitDetail({
				parent_oids: ["base000aaa", "index00bbb", "untrac0ccc"],
				is_stash: true,
			}),
		},
	])("names no parent the changes are against for $what", async (shown) => {
		await ShownCommitDetail.show({ commitDetail: shown.commitDetail });

		expect(
			screen.queryByText("Changes against the first parent,"),
		).not.toBeInTheDocument();
	});
});
