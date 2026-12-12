import { fireEvent, screen, within } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import {
	commitRow,
	detailFor,
	drainReplies,
	fileDiff,
	hunkless,
	loadedFile,
	RepoViewHost,
} from "../__tests__/helpers/repo-view-host.js";
import { toasts } from "../lib/toast.svelte.js";

let host: RepoViewHost;

beforeEach(() => {
	host = new RepoViewHost();
	host.install();
});

afterEach(() => host.dispose());

describe("RepoView comparisons", () => {
	it("opens a comparison file before totals arrive and keeps it open if they fail", async () => {
		await host.openRepository();
		await host.selectCommit("first");
		await screen.findByText("first.txt");
		const totals = host.holdNextReply("compare_stat");

		await host.compareCommit("first", "third", [hunkless("comparison")]);
		await host.openComparisonFile("comparison", "compared content");
		totals.reject({ code: "git_error", message: "statistics unavailable" });
		await drainReplies();

		expect(screen.getByText("compared content")).toBeVisible();
		expect(toasts.items).toEqual([]);
	});

	it("keeps the reversed totals when the original comparison finishes last", async () => {
		await host.openRepository();
		await host.selectCommit("first");
		await screen.findByText("first.txt");
		const forward = host.holdNextReply("compare_stat");
		await host.compareCommit("first", "third", [hunkless("comparison")]);

		host.seedComparison([hunkless("reversed")]);
		const reversed = host.holdNextReply("compare_stat");
		host.seedCommitDetails("third", "first");
		await fireEvent.click(
			screen.getByRole("button", { name: "Swap comparison direction" }),
		);
		expect(await reversed.entered).toMatchObject({
			baseOid: "third",
			targetOid: "first",
		});
		expect(await screen.findByText("reversed.txt")).toBeVisible();
		reversed.release({ files_changed: 1, insertions: 7, deletions: 19 });
		await screen.findByText("+7");
		forward.release({ files_changed: 1, insertions: 19, deletions: 7 });
		await drainReplies();

		expect(screen.getByText("+7")).toBeVisible();
		expect(screen.getByText("−19")).toBeVisible();
		expect(screen.queryByText("+19")).toBeNull();
	});

	it("opens a shared file against the visible pair and switches it with the new header", async () => {
		await host.openRepository();
		await host.selectCommit("first");
		await screen.findByText("first.txt");
		await host.compareCommit("first", "second", [hunkless("shared")]);
		const files = host.holdNextReply("list_compare_files");
		host.seedCommitDetails("first", "third");
		await fireEvent.click(commitRow("third"), { metaKey: true });
		await files.entered;

		const diff = host.holdNextReply("diff_compare_file");
		await fireEvent.click(screen.getByText("shared.txt"));
		expect(await diff.entered).toMatchObject({
			baseOid: "first",
			targetOid: "second",
		});
		diff.release([loadedFile("shared", "second payload")]);
		await screen.findByText("second payload");
		expect(screen.getByTestId("compare-header")).toHaveTextContent(
			"second change",
		);

		host.seedResponse("diff_compare_file", [
			loadedFile("shared", "third payload"),
		]);
		files.release([hunkless("shared")]);
		await within(screen.getByTestId("compare-header")).findByText(
			"third change",
		);
		expect(await screen.findByText("third payload")).toBeVisible();
		expect(screen.queryByText("second payload")).toBeNull();
	});

	it("skips line counts when the comparison closes before the list arrives", async () => {
		await host.openRepository();
		await host.selectCommit("first");
		await screen.findByText("first.txt");
		const list = host.holdNextReply("list_compare_files");
		await fireEvent.click(commitRow("second"), { metaKey: true });
		await list.entered;
		await fireEvent.keyDown(window, { key: "Escape" });

		list.release([hunkless("abandoned")]);
		await drainReplies();

		expect(screen.queryByTestId("compare-header")).toBeNull();
		expect(host.count("compare_stat")).toBe(0);
	});

	it("skips comparison totals after the repository closes", async () => {
		const view = await host.openRepository();
		await host.selectCommit("first");
		await screen.findByText("first.txt");
		const files = host.holdNextReply("list_compare_files");
		host.seedCommitDetails("first", "third");
		await fireEvent.click(commitRow("third"), { metaKey: true });
		await files.entered;

		view.unmount();
		files.release([hunkless("abandoned")]);
		await drainReplies();

		expect(host.count("compare_stat")).toBe(0);
	});

	it("ignores a failed comparison swap after the repository closes", async () => {
		const view = await host.openRepository();
		await host.selectCommit("first");
		await screen.findByText("first.txt");
		await host.compareCommit("first", "third");
		const files = host.holdNextReply("list_compare_files");
		host.seedCommitDetails("third", "first");
		await fireEvent.click(
			screen.getByRole("button", { name: "Swap comparison direction" }),
		);
		await files.entered;

		view.unmount();
		files.reject({ code: "git_error", message: "swap failed" });
		await drainReplies();

		expect(toasts.items).toEqual([]);
	});

	it("keeps a newer comparison after an older ref lookup resolves", async () => {
		host.seedBranch();
		await host.openRepository();
		await host.selectCommit("first");
		await screen.findByText("first.txt");
		const ref = host.holdNextReply("resolve_ref");
		await fireEvent.click(await screen.findByText("topic"));
		await ref.entered;
		await host.compareCommit("first", "third");

		host.seedCommit("second");
		ref.release("second");
		await drainReplies();

		expect(screen.getByTestId("compare-header")).toHaveTextContent(
			"first change",
		);
		expect(screen.getByTestId("compare-header")).toHaveTextContent(
			"third change",
		);
	});

	it("keeps a newer comparison-file selection after an older ref lookup resolves", async () => {
		host.seedBranch();
		await host.openRepository();
		await host.selectCommit("first");
		await screen.findByText("first.txt");
		await host.compareCommit("first", "third", [fileDiff("comparison")]);
		const ref = host.holdNextReply("resolve_ref");
		await fireEvent.click(await screen.findByText("topic"));
		await ref.entered;
		host.seedResponse("diff_compare_file", [fileDiff("comparison")]);
		await fireEvent.click(screen.getByText("comparison.txt"));
		await screen.findByText("comparison file content");

		host.seedCommit("second");
		ref.release("second");
		await drainReplies();

		expect(screen.getByText("comparison file content")).toBeVisible();
		expect(screen.getByTestId("compare-header")).toHaveTextContent(
			"third change",
		);
	});

	describe("comparison file content mode", () => {
		it("offers a retry when the file read fails without a message", async () => {
			await host.openRepository();
			await host.selectCommit("first");
			await screen.findByText("first.txt");
			await host.compareCommit("first", "third", [hunkless("compare")]);
			const read = host.holdNextReply("diff_compare_file");
			await fireEvent.click(screen.getByText("compare.txt"));
			await read.entered;
			await screen.findByText("Loading diff…");

			read.reject({ code: "git_error", message: "" });
			await drainReplies();

			expect(screen.queryByText("Loading diff…")).toBeNull();
			expect(screen.getByText("Failed to load diff")).toBeVisible();
			expect(screen.getByRole("button", { name: "Retry" })).toBeVisible();
		});

		it("shows the commit file in the mode chosen while a comparison covered it", async () => {
			const view = await host.openRepository();
			await host.selectCommit("first");
			await screen.findByText("first.txt");
			const files = host.holdNextReply("list_compare_files");
			host.seedComparison();
			host.seedCommitDetails("first", "third");
			await fireEvent.click(commitRow("third"), { metaKey: true });
			await files.entered;
			await fireEvent.click(screen.getByText("first.txt"));
			await screen.findByText("first file content");
			files.release([hunkless("comparison")]);
			await screen.findByText("comparison.txt");
			await host.openComparisonFile("comparison", "comparison hunk");
			host.seedResponse("diff_compare_file", [
				loadedFile("comparison", "comparison full"),
			]);
			host.seedResponse("diff_commit_file", [
				loadedFile("first", "commit full"),
			]);

			await view.rerender({ contentMode: "full" });
			await screen.findByText("comparison full");
			await fireEvent.click(
				screen.getByRole("button", { name: "Close comparison" }),
			);
			await drainReplies();

			expect(screen.queryByText("Loading diff…")).toBeNull();
			expect(screen.getByText("commit full")).toBeVisible();
		});

		it("renders from the empty tree when the selected range includes the root", async () => {
			await host.openRepository();
			await host.selectCommit("first");
			await screen.findByText("first.txt");
			const markdown = { ...fileDiff("guide"), path: "guide.md" };
			host.seedComparison([markdown]);
			host.seedResponse("get_commit_detail", {
				...detailFor("first"),
				parent_oids: ["second"],
			});
			host.seedResponse("diff_compare_file", [markdown]);

			await fireEvent.click(commitRow("third"), { shiftKey: true });
			await fireEvent.click(await screen.findByText("guide.md"));
			const rendered = host.holdNextReply("render_markdown_diff");
			await fireEvent.click(await screen.findByTitle("Show rendered markdown"));

			expect(await rendered.entered).toMatchObject({
				beforeRev: { type: "empty" },
				afterRev: { type: "commit", oid: "first" },
			});
			rendered.release({ rows: [], changedLines: [], whitespaceOnly: false });
		});

		describe("when a comparison covers the current file after leaving review", () => {
			beforeEach(async () => {
				const markdown = { ...fileDiff("comparison"), path: "guide.md" };
				host.seedResponse("list_tracked_files", [
					{ path: "current.txt", changed: false },
				]);
				host.seedResponse("open_current_file", [fileDiff("current")]);
				host.seedResponse("diff_compare_file", [markdown]);
				const view = await host.openRepository();
				await host.selectCommit("first");
				await screen.findByText("first.txt");
				await host.compareCommit("first", "third", [markdown]);

				await view.rerender({ reviewActive: true });
				await fireEvent.click(await screen.findByText(/Comment on a file/));
				await fireEvent.click(
					await screen.findByRole("option", { name: "current.txt" }),
				);
				await screen.findByText("current file content");
				await view.rerender({ reviewActive: false });
				await fireEvent.click(await screen.findByText("guide.md"));
				await screen.findByText("comparison file content");
			});

			it("closes the visible comparison file on the first Escape", async () => {
				await fireEvent.keyDown(window, { key: "Escape" });

				expect(screen.queryByText("comparison file content")).toBeNull();
				expect(screen.getByText("current file content")).toBeVisible();
			});

			it("renders the comparison revisions", async () => {
				const rendered = host.holdNextReply("render_markdown_diff");
				await fireEvent.click(
					await screen.findByTitle("Show rendered markdown"),
				);

				expect(await rendered.entered).toMatchObject({
					beforeRev: { type: "commit", oid: "first" },
					afterRev: { type: "commit", oid: "third" },
				});
				rendered.release({ rows: [], changedLines: [], whitespaceOnly: false });
			});
		});

		it("hides a retained comparison hunk payload while that file's full content loads", async () => {
			const view = await host.openRepository();
			await host.selectCommit("first");
			await screen.findByText("first.txt");
			await host.compareCommit("first", "third", [
				hunkless("one"),
				hunkless("two"),
			]);
			await host.openComparisonFile("one", "one hunk");
			await host.openComparisonFile("two", "two hunk");
			host.seedResponse("diff_compare_file", [loadedFile("two", "two full")]);
			await view.rerender({ contentMode: "full" });
			await screen.findByText("two full");
			const pending = host.holdNextReply("diff_compare_file");

			await fireEvent.click(screen.getByText("one.txt"));
			await pending.entered;

			expect(screen.queryByText("one hunk")).toBeNull();
			expect(screen.getByText("Loading diff…")).toBeTruthy();
		});

		it("keeps a comparison file on screen while it reloads in the same mode", async () => {
			await host.openRepository();
			await host.selectCommit("first");
			await screen.findByText("first.txt");
			await host.compareCommit("first", "third", [hunkless("one")]);
			await host.openComparisonFile("one", "one original");
			const pending = host.holdNextReply("diff_compare_file");

			await fireEvent.click(screen.getByTitle("Ignore whitespace changes"));
			await pending.entered;

			expect(screen.getByText("one original")).toBeVisible();
		});
	});

	it("keeps a comparison swap after an older ref lookup resolves", async () => {
		host.seedBranch();
		await host.openRepository();
		await host.selectCommit("first");
		await screen.findByText("first.txt");
		await host.compareCommit("first", "third");
		const ref = host.holdNextReply("resolve_ref");
		await fireEvent.click(await screen.findByText("topic"));
		await ref.entered;
		host.seedCommitDetails("third", "first");
		await fireEvent.click(
			screen.getByRole("button", { name: "Swap comparison direction" }),
		);
		await drainReplies();

		host.seedCommit("second");
		ref.release("second");
		await drainReplies();

		expect(screen.getByTestId("compare-header")).toHaveTextContent(
			"third change",
		);
		expect(
			host.requests.filter(({ cmd }) => cmd === "list_compare_files").at(-1)
				?.args,
		).toMatchObject({ baseOid: "third", targetOid: "first" });
	});

	it("keeps a comparison closed after an older ref lookup resolves", async () => {
		host.seedBranch();
		await host.openRepository();
		await host.selectCommit("first");
		await screen.findByText("first.txt");
		await host.compareCommit("first", "third");
		const ref = host.holdNextReply("resolve_ref");
		await fireEvent.click(await screen.findByText("topic"));
		await ref.entered;
		await fireEvent.click(
			screen.getByRole("button", { name: "Close comparison" }),
		);
		await screen.findByText("first.txt");

		host.seedCommit("second");
		ref.release("second");
		await drainReplies();

		expect(screen.queryByTestId("compare-header")).toBeNull();
		expect(screen.getByTestId("commit-detail")).toHaveTextContent(
			"first change",
		);
	});

	it("finishes pending anchor metadata while a comparison owns navigation", async () => {
		await host.openRepository();
		const anchor = host.holdNextReply("get_commit_detail");
		await host.selectCommit("first");
		await anchor.entered;
		await host.compareCommit("first", "third");

		anchor.release(detailFor("first"));
		await drainReplies();
		await fireEvent.click(
			screen.getByRole("button", { name: "Close comparison" }),
		);

		expect(await screen.findByText("first.txt")).toBeVisible();
		expect(screen.getByTestId("commit-detail")).toHaveTextContent(
			"first change",
		);
	});
});
