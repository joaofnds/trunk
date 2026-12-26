import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import {
	pressKey,
	RepoViewSelection,
} from "../../__tests__/helpers/repo/repo-view-selection.js";
import { commitRow } from "../../__tests__/helpers/repo-view-host.js";

let host: RepoViewSelection;

beforeEach(() => {
	host = RepoViewSelection.untilTestEnds();
});

async function pressInGraph(key: string): Promise<void> {
	const [graph] = screen
		.getAllByRole("listbox")
		.filter((list) => list.contains(commitRow("first")));

	await fireEvent.keyDown(graph, { key });
}

describe("RepoView stepping through the commits", () => {
	it.each([
		{ key: "ArrowDown", from: "first", to: "third" },
		{ key: "j", from: "first", to: "third" },
		{ key: "ArrowUp", from: "third", to: "first" },
		{ key: "k", from: "third", to: "first" },
	])(
		"steps on with $key from a commit that is still loading",
		async ({ key, from, to }) => {
			await host.openOn(from);
			const between = await host.pending("second", () => pressInGraph(key));
			const reached = await host.pending(to, () => pressInGraph(key));

			await reached.arrives();
			await between.arrives();

			expect(host.selection).toEqual({ row: to, details: to });
		},
	);

	it("shows the file of the last commit stepped to, whichever arrives first", async () => {
		await host.openRepository();
		await host.openFileOf("first");
		const second = await host.stepPending("second");
		const third = await host.stepPending("third");

		await third.arrives();
		await second.arrives();

		expect(screen.getByText("third file content")).toBeVisible();
		expect(screen.queryByText("second file content")).not.toBeInTheDocument();
	});

	it("leaves the selection of a tab in the background", async () => {
		const { rerender } = await host.openOn("first");
		await rerender({ tabActive: false });

		await pressKey("j");
		await repliesShown();
		await rerender({ tabActive: true });

		expect(host.selection.row).toBe("first");
	});
});
