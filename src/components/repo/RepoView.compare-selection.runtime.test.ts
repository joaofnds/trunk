import { fireEvent, screen, waitFor } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { CLEAN } from "../../__tests__/helpers/dirty-counts.js";
import { makeCommit } from "../../__tests__/helpers/factories.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { RepoViewComparisons } from "../../__tests__/helpers/repo-view-comparisons.js";
import {
	clickCommit,
	commitRow,
	detailFor,
	listed,
	loadedFile,
	selectChangedLine,
} from "../../__tests__/helpers/repo-view-host.js";
import { aReview } from "../../__tests__/helpers/review-fixture.js";
import { aSessionCommit } from "../../__tests__/helpers/session-commit-fixture.js";
import { StoredReviews } from "../../__tests__/helpers/stored-reviews.js";
import { aThread } from "../../__tests__/helpers/thread-fixture.js";

let host: RepoViewComparisons;

beforeEach(() => {
	host = new RepoViewComparisons();
	host.install();
});

afterEach(() => host.dispose());

describe("RepoView comparison selection", () => {
	async function openMerge() {
		await host.openRepository({
			commits: [
				makeCommit({
					oid: "merge",
					summary: "merge change",
					parent_oids: ["first", "second"],
				}),
				makeCommit({ oid: "second", summary: "second change" }),
				makeCommit({ oid: "first", summary: "first change" }),
			],
		});
		host.seedCommit("merge");
		host.seedResponse("get_commit_detail", {
			...detailFor("merge"),
			parent_oids: ["first", "second"],
		});
		await clickCommit("merge");
		host.seedComparison();
		host.seedCommitDetails("second", "merge");
		await fireEvent.click(
			await screen.findByRole("button", { name: "Compare with second" }),
		);
	}

	it("compares a merge with the later parent the merge offers", async () => {
		await openMerge();

		expect(await screen.findByTestId("compare-header")).toHaveTextContent(
			/second change.*merge change/,
		);
		expect(host.comparedPairs).toEqual([
			{ path: "/repo", baseOid: "second", targetOid: "merge" },
		]);
	});

	it("returns to the merge when its comparison with a later parent closes", async () => {
		await openMerge();
		await screen.findByTestId("compare-header");

		await fireEvent.click(screen.getByLabelText("Close comparison"));

		expect(
			await screen.findByText("Changes against the first parent,"),
		).toBeVisible();
	});

	it("uses the first pick as the base when command-clicking a second commit", async () => {
		await host.openAnchor();

		await host.compareCommit({ baseOid: "first", targetOid: "third" });

		expect(host.comparedPairs).toEqual([
			{ path: "/repo", baseOid: "first", targetOid: "third" },
		]);
		expect(screen.getByTestId("compare-header")).toHaveTextContent(
			/first change.*third change/,
		);
	});

	it("includes the oldest commit in a shift-clicked range by comparing from its parent", async () => {
		await host.openRepository({
			commits: [
				makeCommit({
					oid: "third",
					summary: "third change",
					parent_oids: ["second"],
				}),
				makeCommit({
					oid: "second",
					summary: "second change",
					parent_oids: ["first"],
				}),
				makeCommit({ oid: "first", summary: "first change" }),
			],
		});
		await host.selectCommit("third");
		await screen.findByText("third.txt");
		host.seedComparison();
		host.seedCommitDetails("first", "third");

		await fireEvent.click(commitRow("second"), { shiftKey: true });

		expect(await screen.findByTestId("compare-header")).toHaveTextContent(
			/first change.*third change/,
		);
		expect(host.comparedPairs).toEqual([
			{ path: "/repo", baseOid: "first", targetOid: "third" },
		]);
	});

	it("hides a comment being written on a commit while a range from the first commit shows the same file", async () => {
		await host.openRepository({
			commits: [
				makeCommit({
					oid: "third",
					summary: "third change",
					parent_oids: ["first"],
				}),
				makeCommit({ oid: "first", summary: "first change" }),
			],
		});
		host.accepts("get_draft", "save_draft");
		await host.openFileOf("third");
		await selectChangedLine("third file content");
		await press(/^Comment Lines/);
		await fireEvent.input(screen.getByPlaceholderText(/^Leave a comment/), {
			target: { value: "about the third change" },
		});
		host.seedComparison([listed("third")]);
		host.seedCommitDetails("third");
		await fireEvent.click(commitRow("first"), { shiftKey: true });
		await screen.findByTestId("compare-header");

		host.seedResponse(
			"diff_compare_file",
			loadedFile("third", "everything up to third"),
		);
		await fireEvent.click(screen.getByRole("option", { name: /third\.txt/ }));
		await screen.findByText("everything up to third");

		expect(screen.queryByDisplayValue("about the third change")).toBeNull();
	});

	it("keeps the comparison when shift-clicking the selection anchor", async () => {
		await host.openForwardDiff();
		await fireEvent.click(screen.getByLabelText("Close diff"));

		await fireEvent.click(commitRow("first"), { shiftKey: true });

		expect(screen.getByTestId("compare-header")).toHaveTextContent(
			/first change.*third change/,
		);
		await fireEvent.click(screen.getByText("shared.txt"));
		expect(await screen.findByText("forward diff")).toBeVisible();
		expect(host.comparedPairs).toHaveLength(1);
		expect(host.count("diff_compare_file")).toBe(1);
	});

	it("reads the selected file once against the displayed base and target", async () => {
		await host.openComparison();

		await host.openComparisonFile("shared", "compared text");

		expect(host.count("diff_compare_file")).toBe(1);
		expect(
			host.requests.find(({ cmd }) => cmd === "diff_compare_file")?.args,
		).toMatchObject({
			baseOid: "first",
			targetOid: "third",
			filePath: "shared.txt",
		});
	});

	it("keeps the diff open without another read when its row is clicked again", async () => {
		await host.openForwardDiff();

		await fireEvent.click(screen.getByRole("option", { name: /shared\.txt/ }));
		await repliesShown();

		expect(screen.getByText("forward diff")).toBeVisible();
		expect(host.count("diff_compare_file")).toBe(1);
	});

	it("returns to the selected commit on Escape", async () => {
		await host.openComparison();

		await fireEvent.keyDown(window, { key: "Escape" });

		expect(await screen.findByText("first.txt")).toBeVisible();
		expect(screen.queryByTestId("compare-header")).toBeNull();
	});

	it("replaces the comparison with the details of a plain-clicked commit", async () => {
		await host.openComparison();

		await host.selectCommit("second");

		expect(await screen.findByText("second.txt")).toBeVisible();
		expect(screen.queryByTestId("compare-header")).toBeNull();
	});

	it("returns to staging when the work in progress row is clicked", async () => {
		host.seedResponse("get_dirty_counts", { ...CLEAN, staged: 1 });
		await host.openComparison();

		await fireEvent.click(await screen.findByText("// WIP"));

		expect(await screen.findByRole("button", { name: "Commit" })).toBeVisible();
		expect(screen.queryByTestId("compare-header")).toBeNull();
	});

	it("closes the comparison when a review jumps to a commit", async () => {
		new StoredReviews(host).seed("/repo", {
			review: aReview(),
			threads: [],
			commits: [
				aSessionCommit({
					oid: "second",
					short_oid: "second",
					summary: "second change",
				}),
			],
		});
		const view = await host.openComparison();
		host.seedCommit("second");
		await view.rerender({
			reviewActive: true,
			onleavereview: () => void view.rerender({ reviewActive: false }),
		});

		await fireEvent.click(
			await screen.findByLabelText("Jump to commit second"),
		);

		expect(await screen.findByText("second.txt")).toBeVisible();
		expect(screen.queryByTestId("compare-header")).toBeNull();
	});

	it("hides the file comment action on a comparison diff", async () => {
		await host.openComparison();

		await host.openComparisonFile("shared", "compared text");

		expect(screen.queryByRole("button", { name: "Comment File" })).toBeNull();
	});

	it("preserves the comparison and its diff when another tab receives Escape", async () => {
		const view = await host.openForwardDiff();
		await view.rerender({ tabActive: false });

		await fireEvent.keyDown(window, { key: "Escape" });

		expect(screen.getByText("forward diff")).toBeVisible();
		expect(screen.getByTestId("compare-header")).toBeVisible();
	});

	it("clears the commit comment badge while a comparison is open", async () => {
		new StoredReviews(host).seed("/repo", {
			review: aReview({ thread_count: 1 }),
			threads: [aThread({ text: "a note", commit_oid: "first" })],
			commits: [],
		});
		const view = await host.openRepository();
		let count: number | undefined;
		await view.rerender({
			oncommentcountschange: (counts) => {
				count = counts.view;
			},
		});
		await host.selectCommit("first");
		await waitFor(() => expect(count).toBe(1));

		await host.compareCommit({ baseOid: "first", targetOid: "third" });

		expect(count).toBe(0);
	});
});
