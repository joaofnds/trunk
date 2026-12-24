import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { makeFile } from "../../__tests__/helpers/factories.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { commitRow, fileDiff } from "../../__tests__/helpers/repo-view-host.js";
import { RepoViewSelection } from "../../__tests__/helpers/repo-view-selection.js";

let host: RepoViewSelection;

beforeEach(() => {
	host = RepoViewSelection.untilTestEnds();
});

describe("RepoView choosing something else while a pressed commit loads", () => {
	it("keeps a file of the working tree on screen", async () => {
		host.seedStatus({ unstaged: [makeFile("working.txt")] });
		host.seedResponse("diff_unstaged", [fileDiff("working")]);
		await host.openRepository();
		const first = await host.pressPending("first");
		await fireEvent.click(screen.getByText("working.txt"));
		await screen.findByText("working file content");

		await first.arrives();

		expect(screen.getByText("working file content")).toBeVisible();
		expect(host.selection.details).toBeNull();
	});

	it("keeps a file of the commit still on show", async () => {
		await host.openOn("first");
		const second = await host.pressPending("second");
		host.seedResponse("diff_commit_file", [fileDiff("first")]);
		await fireEvent.click(screen.getByText("first.txt"));
		await screen.findByText("first file content");

		await second.arrives();

		expect(screen.getByText("first file content")).toBeVisible();
		expect(host.selection.details).toBe("first");
	});

	it("keeps an unchanged file picked to comment on", async () => {
		host.seedResponse("list_tracked_files", [
			{ path: "current.txt", changed: false },
		]);
		host.seedResponse("open_current_file", [fileDiff("current")]);
		const view = await host.openRepository();
		const first = await host.pressPending("first");
		await view.rerender({ reviewActive: true });
		await fireEvent.click(await screen.findByText(/Comment on a file/));
		await fireEvent.click(
			await screen.findByRole("option", { name: "current.txt" }),
		);
		await screen.findByText("current file content");

		await first.arrives();
		await view.rerender({ reviewActive: false });

		expect(screen.getByText("current file content")).toBeVisible();
		expect(host.selection.details).toBeNull();
	});

	it("compares the pressed commit with the one still on show", async () => {
		await host.openOn("first");
		const second = await host.pressPending("second");
		host.seedComparison();
		host.seedCommitDetails("first", "second");
		await fireEvent.contextMenu(commitRow("second"));
		await repliesShown();

		host.contextMenu.choose("Compare with selected commit");
		await repliesShown();
		await second.arrives();

		expect(host.sent("list_compare_files")).toEqual([
			{ path: "/repo", baseOid: "first", targetOid: "second" },
		]);
		expect(screen.getByTestId("compare-header")).toHaveTextContent(
			/first change.*second change/,
		);
	});

	it("keeps a comparison made since", async () => {
		await host.openOn("first");
		await host.compareCommit({ baseOid: "first", targetOid: "second" });
		const third = await host.pressPending("third");
		await host.compareCommit({ baseOid: "third", targetOid: "fourth" });

		await third.arrives();

		expect(screen.getByTestId("compare-header")).toHaveTextContent(
			/third change.*fourth change/,
		);
	});
});
