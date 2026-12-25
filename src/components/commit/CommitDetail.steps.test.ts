import { fireEvent, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import { press } from "../../__tests__/helpers/press-button.js";
import { ShownCommitDetail } from "../../__tests__/helpers/shown-commit-detail.js";
import type { CommitPager } from "../../lib/repo/commit-pager.js";
import CommitDetail from "./CommitDetail.svelte";

const pager: CommitPager = {
	index: 12,
	total: 340,
	hasMore: true,
	newerOid: "newerOid123",
	olderOid: "olderOid456",
	childOids: [],
};

describe(CommitDetail, () => {
	describe("stepping through the history", () => {
		it("counts the commit among the ones read so far", async () => {
			await ShownCommitDetail.show({ pager, stepFrom: pager });

			expect(screen.getByText("12 / 340+")).toBeInTheDocument();
		});

		it.each([
			"Go to newer commit",
			"Go to older commit",
			"Close commit detail",
		])("draws %s as a small ghost icon control", async (name) => {
			await ShownCommitDetail.show({ pager, stepFrom: pager });

			expect(screen.getByRole("button", { name })).toHaveClass(
				"w-control-sm",
				"bg-transparent",
			);
		});

		it.each([
			{ name: "Go to newer commit", oid: "newerOid123" },
			{ name: "Go to older commit", oid: "olderOid456" },
		])("goes to $oid on $name", async ({ name, oid }) => {
			const pane = await ShownCommitDetail.show({ pager, stepFrom: pager });

			await press(name);

			expect(pane.navigated).toEqual([oid]);
		});

		it("offers no newer commit at the top of the history", async () => {
			await ShownCommitDetail.show({
				pager,
				stepFrom: { ...pager, newerOid: null },
			});

			expect(
				screen.getByRole("button", { name: "Go to newer commit" }),
			).toBeDisabled();
		});

		it.each([
			{ key: "j", oid: "olderOid456" },
			{ key: "k", oid: "newerOid123" },
		])("goes to $oid on $key", async ({ key, oid }) => {
			const pane = await ShownCommitDetail.show({ pager, stepFrom: pager });

			await fireEvent.keyDown(window, { key });

			expect(pane.navigated).toEqual([oid]);
		});

		it("leaves j and k to the review panel while it claims them", async () => {
			const pane = await ShownCommitDetail.show({
				pager,
				stepFrom: pager,
				pagerKeys: false,
			});

			await fireEvent.keyDown(window, { key: "j" });
			await fireEvent.keyDown(window, { key: "k" });

			expect(pane.navigated).toEqual([]);
		});

		it.each([
			{ name: "Cmd+J", key: "j", metaKey: true },
			{ name: "Cmd+K", key: "k", metaKey: true },
			{ name: "Ctrl+J", key: "j", ctrlKey: true },
			{ name: "Alt+K", key: "k", altKey: true },
		])("goes nowhere on $name", async ({ name: _, ...keys }) => {
			const pane = await ShownCommitDetail.show({ pager, stepFrom: pager });

			await fireEvent.keyDown(window, keys);

			expect(pane.navigated).toEqual([]);
		});
	});

	describe("the commit's relatives", () => {
		it("goes to its parent", async () => {
			const pane = await ShownCommitDetail.show();

			await press("parent1");

			expect(pane.followed).toEqual(["parent1abc"]);
		});

		it("goes to its child", async () => {
			const pane = await ShownCommitDetail.show({
				pager: { ...pager, childOids: ["childOid789"] },
			});

			await press("childOi");

			expect(pane.followed).toEqual(["childOid789"]);
		});
	});
});
