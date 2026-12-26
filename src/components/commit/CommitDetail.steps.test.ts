import { fireEvent, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import { RecordedSteps } from "../../__tests__/helpers/commit/recorded-steps.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { ShownCommitDetail } from "../../__tests__/helpers/shown-commit-detail.js";
import type { CommitPager } from "../../lib/repo/commit-pager.js";
import CommitDetail from "./CommitDetail.svelte";

const place: CommitPager = {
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
			await ShownCommitDetail.show({
				steps: new RecordedSteps({ shown: place }),
			});

			expect(screen.getByText("12 / 340+")).toBeInTheDocument();
		});

		it.each([
			"Go to newer commit",
			"Go to older commit",
			"Close commit detail",
		])("draws %s as a small ghost icon control", async (name) => {
			await ShownCommitDetail.show({
				steps: new RecordedSteps({ shown: place }),
			});

			expect(screen.getByRole("button", { name })).toHaveClass(
				"w-control-sm",
				"bg-transparent",
			);
		});

		it.each([
			{ name: "Go to newer commit", oid: "newerOid123" },
			{ name: "Go to older commit", oid: "olderOid456" },
		])("goes to $oid on $name", async ({ name, oid }) => {
			const steps = new RecordedSteps({ shown: place });
			await ShownCommitDetail.show({ steps });

			await press(name);

			expect(steps.taken).toEqual([oid]);
		});

		it("offers no newer commit at the top of the history", async () => {
			await ShownCommitDetail.show({
				steps: new RecordedSteps({
					shown: place,
					from: { ...place, newerOid: null },
				}),
			});

			expect(
				screen.getByRole("button", { name: "Go to newer commit" }),
			).toBeDisabled();
		});

		it.each([
			{ key: "j", oid: "olderOid456" },
			{ key: "k", oid: "newerOid123" },
		])("goes to $oid on $key", async ({ key, oid }) => {
			const steps = new RecordedSteps({ shown: place });
			await ShownCommitDetail.show({ steps });

			await fireEvent.keyDown(window, { key });

			expect(steps.taken).toEqual([oid]);
		});

		it("leaves j and k to the review panel while it claims them", async () => {
			const steps = new RecordedSteps({ shown: place, keys: false });
			await ShownCommitDetail.show({ steps });

			await fireEvent.keyDown(window, { key: "j" });
			await fireEvent.keyDown(window, { key: "k" });

			expect(steps.taken).toEqual([]);
		});

		it.each([
			{ name: "Cmd+J", key: "j", metaKey: true },
			{ name: "Cmd+K", key: "k", metaKey: true },
			{ name: "Ctrl+J", key: "j", ctrlKey: true },
			{ name: "Alt+K", key: "k", altKey: true },
		])("goes nowhere on $name", async ({ name: _, ...keys }) => {
			const steps = new RecordedSteps({ shown: place });
			await ShownCommitDetail.show({ steps });

			await fireEvent.keyDown(window, keys);

			expect(steps.taken).toEqual([]);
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
				steps: new RecordedSteps({
					shown: { ...place, childOids: ["childOid789"] },
					from: place,
				}),
			});

			await press("childOi");

			expect(pane.followed).toEqual(["childOid789"]);
		});
	});
});
