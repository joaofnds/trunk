import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	added,
	changedFile,
	hunkWith,
} from "../../__tests__/helpers/changed-file.js";

import { makeCommit, makeFile } from "../../__tests__/helpers/factories.js";
import { graphOf } from "../../__tests__/helpers/graph-commits.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import {
	mountCommit,
	oneLineFile,
	openCommitFile,
	selectCommitFile,
} from "../../__tests__/helpers/repo/opened-commit-files.js";
import { detailFor } from "../../__tests__/helpers/repo-view-host.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { stubVirtualListLayout } from "../../__tests__/helpers/virtual-list-layout.js";
import { DiffPreferences } from "../../lib/diff/diff-preferences.svelte.js";
import RepoView from "./RepoView.svelte";

let host: RepositoryReadHost;
let diffPreferences: DiffPreferences;

beforeEach(() => {
	diffPreferences = new DiffPreferences();
	host = RepositoryReadHost.untilTestEnds();
	stubVirtualListLayout();
	host.seedGraph(
		graphOf([makeCommit({ oid: "commit-1", summary: "first commit" })]),
	);
	host.seedResponse("list_commit_files", [makeFile("f.ts"), makeFile("g.ts")]);
	host.seedResponse("get_commit_detail", detailFor("commit-1"));
	host.seedResponse("commit_stat", {
		files_changed: 2,
		insertions: 2,
		deletions: 0,
	});
});

describe(RepoView, () => {
	describe("commit file reuse", () => {
		it("returns to a loaded file without another backend read", async () => {
			await mountCommit(diffPreferences);
			await openCommitFile(host, "f.ts", "FIRST");
			await openCommitFile(host, "g.ts", "SECOND");

			await openCommitFile(host, "f.ts", "FIRST");

			expect(screen.getByText("FIRST")).toBeTruthy();
			expect(host.count("diff_commit_file")).toBe(2);
		});

		it("preserves syntax highlighting and word emphasis when returning to a file", async () => {
			await mountCommit(diffPreferences);
			const spans = [
				{ start: 0, end: 5, syntax_class: "syn-keyword", emphasized: true },
			];
			const highlighted = hunkWith("@@ -1 +1 @@", [
				{ ...added("TOKEN", 1), spans },
			]);
			host.seedResponse("diff_commit_file", changedFile([highlighted], "f.ts"));
			await selectCommitFile("f.ts");
			expect(await screen.findByText("TOKEN")).toHaveClass(
				"syn-keyword",
				"word-add",
			);
			await openCommitFile(host, "g.ts", "SECOND");

			await selectCommitFile("f.ts");

			expect(await screen.findByText("TOKEN")).toHaveClass(
				"syn-keyword",
				"word-add",
			);
			expect(host.count("diff_commit_file")).toBe(2);
		});

		it("reopens a closed file from its retained payload", async () => {
			await mountCommit(diffPreferences);
			await openCommitFile(host, "f.ts", "FIRST");

			await fireEvent.click(screen.getByRole("button", { name: "Close diff" }));
			await openCommitFile(host, "f.ts", "FIRST");

			expect(host.count("diff_commit_file")).toBe(1);
		});

		it("reuses a loaded binary file without requiring text hunks", async () => {
			await mountCommit(diffPreferences);
			host.seedResponse("diff_commit_file", {
				...oneLineFile("f.ts"),
				is_binary: true,
			});
			await selectCommitFile("f.ts");
			await screen.findByText("Binary file changed");
			await openCommitFile(host, "g.ts", "SECOND");

			await selectCommitFile("f.ts");
			await screen.findByText("Binary file changed");

			expect(host.count("diff_commit_file")).toBe(2);
		});

		it("reads a file again after selecting another commit", async () => {
			host.seedGraph(
				graphOf([
					makeCommit({ oid: "commit-1" }),
					makeCommit({ oid: "commit-2" }),
				]),
			);
			await mountCommit(diffPreferences);
			await openCommitFile(host, "f.ts", "FIRST COMMIT");
			host.seedResponse(
				"diff_commit_file",
				oneLineFile("f.ts", "SECOND COMMIT"),
			);

			host.seedResponse("get_commit_detail", detailFor("commit-2"));
			await fireEvent.click(
				screen.getByRole("button", { name: "Go to older commit" }),
			);
			await screen.findByText("SECOND COMMIT");

			expect(screen.queryByText("FIRST COMMIT")).toBeNull();
			expect(host.count("diff_commit_file")).toBe(2);
		});

		it("loads a retained hunk file again for full-file mode", async () => {
			const view = await mountCommit(diffPreferences);
			await openCommitFile(host, "f.ts", "FIRST HUNK");
			await openCommitFile(host, "g.ts", "SECOND HUNK");
			host.seedResponse("diff_commit_file", oneLineFile("g.ts", "SECOND FULL"));
			await view.rerender({ contentMode: "full" });
			await screen.findByText("SECOND FULL");

			await openCommitFile(host, "f.ts", "FIRST FULL");

			expect(screen.queryByText("FIRST HUNK")).toBeNull();
			expect(host.count("diff_commit_file")).toBe(4);
		});

		it("hides a retained hunk payload while that file's full content loads", async () => {
			const view = await mountCommit(diffPreferences);
			await openCommitFile(host, "g.ts", "SECOND HUNK");
			await openCommitFile(host, "f.ts", "FIRST HUNK");
			host.seedResponse("diff_commit_file", oneLineFile("f.ts", "FIRST FULL"));
			await view.rerender({ contentMode: "full" });
			await screen.findByText("FIRST FULL");
			const pending = host.holdNextReply("diff_commit_file");

			await selectCommitFile("g.ts");
			await pending.entered;

			expect(screen.queryByText("SECOND HUNK")).toBeNull();
			expect(screen.getByText("Loading diff…")).toBeTruthy();
		});

		it("keeps a full-file payload on screen while it reloads in the same mode", async () => {
			const view = await mountCommit(diffPreferences);
			await view.rerender({ contentMode: "full" });
			await openCommitFile(host, "f.ts", "FIRST FULL");
			const pending = host.holdNextReply("diff_commit_file");

			diffPreferences.ignoreWhitespace.choose(true);
			await pending.entered;

			expect(screen.getByText("FIRST FULL")).toBeTruthy();
			expect(screen.queryByText("Loading diff…")).toBeNull();
		});

		it("loads a retained file again after whitespace options change", async () => {
			await mountCommit(diffPreferences);
			await openCommitFile(host, "f.ts", "FIRST ORIGINAL");
			await openCommitFile(host, "g.ts", "SECOND ORIGINAL");
			host.seedResponse(
				"diff_commit_file",
				oneLineFile("g.ts", "SECOND FILTERED"),
			);
			diffPreferences.ignoreWhitespace.choose(true);
			await screen.findByText("SECOND FILTERED");

			await openCommitFile(host, "f.ts", "FIRST FILTERED");

			expect(screen.queryByText("FIRST ORIGINAL")).toBeNull();
			expect(host.count("diff_commit_file")).toBe(4);
		});

		it("drops a pending file response after returning to a loaded file", async () => {
			await mountCommit(diffPreferences);
			await openCommitFile(host, "f.ts", "FIRST");
			const pending = host.holdNextReply("diff_commit_file");
			await selectCommitFile("g.ts");
			await pending.entered;

			await selectCommitFile("f.ts");
			await screen.findByText("FIRST");
			pending.release(oneLineFile("g.ts", "STALE"));
			await repliesShown();
			await openCommitFile(host, "g.ts", "FRESH");

			expect(screen.getByText("FRESH")).toBeTruthy();
			expect(screen.queryByText("STALE")).toBeNull();
			expect(screen.queryByText("Loading diff…")).toBeNull();
			expect(host.count("diff_commit_file")).toBe(3);
		});

		describe("when a file read fails", () => {
			it("clears the failure when returning to a loaded file", async () => {
				await mountCommit(diffPreferences);
				await openCommitFile(host, "f.ts", "FIRST");
				const pending = host.holdNextReply("diff_commit_file");
				await selectCommitFile("g.ts");
				await pending.entered;
				pending.reject({ code: "not_found", message: "File unavailable" });
				await screen.findByRole("button", { name: "Retry" });

				await selectCommitFile("f.ts");
				await screen.findByText("FIRST");

				expect(screen.queryByRole("button", { name: "Retry" })).toBeNull();
				expect(host.count("diff_commit_file")).toBe(2);
			});

			it("retries a failed file through the backend", async () => {
				await mountCommit(diffPreferences);
				const pending = host.holdNextReply("diff_commit_file");
				await selectCommitFile("f.ts");
				await pending.entered;
				pending.reject({ code: "not_found", message: "File unavailable" });
				const retry = await screen.findByRole("button", { name: "Retry" });
				host.seedResponse("diff_commit_file", oneLineFile("f.ts", "RECOVERED"));

				await fireEvent.click(retry);
				await screen.findByText("RECOVERED");

				expect(host.count("diff_commit_file")).toBe(2);
			});
		});
	});
});
