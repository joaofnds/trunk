import { fireEvent, screen, waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { diffPanelHost } from "../__tests__/helpers/diff-panel-host.js";
import type { RepositoryReadHost } from "../__tests__/helpers/repository-read-host.js";
import { showDiff } from "../__tests__/helpers/shown-diff.js";
import { toastsShown } from "../__tests__/helpers/shown-toasts.js";
import { stagingCompletion } from "../__tests__/helpers/staging-completion.js";
import type { FileDiff } from "../lib/command-replies.js";

let host: RepositoryReadHost;

beforeEach(() => {
	host = diffPanelHost();
});

const untrackedDiff: FileDiff = {
	path: "src/new.ts",
	old_path: null,
	status: "Untracked",
	is_binary: false,
	old_size: null,
	new_size: null,
	old_id: null,
	new_id: null,
	hunks: [
		{
			header: "@@ -0,0 +1,1 @@",
			old_start: 0,
			old_lines: 0,
			new_start: 1,
			new_lines: 1,
			lines: [
				{
					origin: "Add",
					content: "const fresh = true;",
					old_lineno: null,
					new_lineno: 1,
					spans: [],
					pairing: { kind: "unknown" },
				},
			],
		},
	],
};

describe("DiffPanel discarding a file", () => {
	beforeEach(() => host.accepts("discard_file"));

	it("shows the Discard File button for unstaged diffs", async () => {
		await showDiff({
			diffKind: "unstaged",
			repoPath: "/test/repo",
			selectedPath: "src/main.ts",
		});

		expect(
			screen.getByRole("button", { name: "Discard File" }),
		).toBeInTheDocument();
	});

	it("hides the Discard File button for staged diffs", async () => {
		await showDiff({
			diffKind: "staged",
			repoPath: "/test/repo",
			selectedPath: "src/main.ts",
		});

		expect(screen.queryByRole("button", { name: "Discard File" })).toBeNull();
	});

	it("hides the Discard File button for commit diffs", async () => {
		await showDiff({
			diffKind: "commit",
			repoPath: "/test/repo",
			selectedPath: "src/main.ts",
		});

		expect(screen.queryByRole("button", { name: "Discard File" })).toBeNull();
	});

	it("discards the file after the user confirms", async () => {
		host.dialog.confirms();
		const completed = vi.fn(async () => {});

		await showDiff({
			diffKind: "unstaged",
			repoPath: "/test/repo",
			selectedPath: "src/main.ts",
			onstagingaction: () => stagingCompletion(completed),
		});

		await fireEvent.click(screen.getByRole("button", { name: "Discard File" }));

		await waitFor(() =>
			expect(host.sent("discard_file")).toEqual([
				{ path: "/test/repo", filePath: "src/main.ts" },
			]),
		);
		expect(completed).toHaveBeenCalledWith("discard");
	});

	it("keeps the file when the user cancels the confirmation", async () => {
		const completed = vi.fn(async () => {});

		await showDiff({
			diffKind: "unstaged",
			repoPath: "/test/repo",
			selectedPath: "src/main.ts",
			onstagingaction: () => stagingCompletion(completed),
		});

		await fireEvent.click(screen.getByRole("button", { name: "Discard File" }));
		await waitFor(() => expect(host.dialog.questions).toHaveLength(1));

		expect(host.sent("discard_file")).toEqual([]);
		expect(completed).not.toHaveBeenCalled();
	});

	it("renders Discard File before Stage File", async () => {
		await showDiff({
			diffKind: "unstaged",
			repoPath: "/test/repo",
			selectedPath: "src/main.ts",
		});

		const discard = screen.getByRole("button", { name: "Discard File" });
		const stage = screen.getByRole("button", { name: "Stage File" });

		expect(
			discard.compareDocumentPosition(stage) & Node.DOCUMENT_POSITION_FOLLOWING,
		).toBeTruthy();
	});

	it("warns the file will be permanently removed when it is untracked", async () => {
		await showDiff({
			fileDiffs: [untrackedDiff],
			diffKind: "unstaged",
			repoPath: "/test/repo",
			selectedPath: untrackedDiff.path,
		});

		await fireEvent.click(screen.getByRole("button", { name: "Discard File" }));

		await waitFor(() =>
			expect(host.dialog.questions).toEqual([
				expect.stringContaining("untracked and will be permanently removed"),
			]),
		);
		expect(host.dialog.confirmButtons).toEqual(["Delete"]);
	});

	it("warns changes will be discarded when the file is tracked", async () => {
		await showDiff({
			diffKind: "unstaged",
			repoPath: "/test/repo",
			selectedPath: "src/main.ts",
		});

		await fireEvent.click(screen.getByRole("button", { name: "Discard File" }));

		await waitFor(() =>
			expect(host.dialog.questions).toEqual([
				expect.stringContaining("Discard changes to src/main.ts"),
			]),
		);
		expect(host.dialog.confirmButtons).toEqual(["Discard"]);
	});

	it("reports an error and keeps the file when the discard fails", async () => {
		host.dialog.confirms();
		host.refuses("discard_file", {
			code: "git_error",
			message: "discard exploded",
		});
		const completed = vi.fn(async () => {});

		await showDiff({
			diffKind: "unstaged",
			repoPath: "/test/repo",
			selectedPath: "src/main.ts",
			onstagingaction: () => stagingCompletion(completed),
		});

		await fireEvent.click(screen.getByRole("button", { name: "Discard File" }));

		await waitFor(() =>
			expect(toastsShown()).toEqual([
				{ message: "discard exploded", kind: "error" },
			]),
		);
		expect(completed).not.toHaveBeenCalled();
	});
});
