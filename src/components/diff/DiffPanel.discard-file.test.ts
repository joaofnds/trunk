import { screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { DiffOwner } from "../../__tests__/helpers/diff-owner.js";
import { testDiff } from "../../__tests__/helpers/diff-panel-files.js";
import { diffPanelHost } from "../../__tests__/helpers/diff-panel-host.js";
import { press } from "../../__tests__/helpers/press-button.js";
import type { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { showDiff } from "../../__tests__/helpers/shown-diff.js";
import { errorsShown } from "../../__tests__/helpers/shown-toasts.js";
import { pathKey } from "../../lib/files/file-status.js";
import DiffPanel from "./DiffPanel.svelte";

const PATH = "src/main.ts";

describe(DiffPanel, () => {
	let host: RepositoryReadHost;
	let owner: DiffOwner;

	beforeEach(() => {
		host = diffPanelHost();
		host.accepts("discard_file");
		owner = new DiffOwner();
	});

	const showWork = (
		diffKind: "unstaged" | "staged" | "commit",
		file = testDiff,
	) =>
		showDiff({
			file: file,
			diffKind,
			repoPath: "/test/repo",
			selectedPath: pathKey(file.path),
			onstagingaction: owner.onstagingaction,
		});

	describe("Discard File", () => {
		it.each(["staged", "commit"] as const)(
			"is not offered on a %s diff",
			async (kind) => {
				await showWork(kind);

				expect(
					screen.queryByRole("button", { name: "Discard File" }),
				).toBeNull();
			},
		);

		it("comes before Stage File", async () => {
			await showWork("unstaged");

			const discard = screen.getByRole("button", { name: "Discard File" });
			const stage = screen.getByRole("button", { name: "Stage File" });
			expect(discard.compareDocumentPosition(stage)).toBe(
				Node.DOCUMENT_POSITION_FOLLOWING,
			);
		});

		it("discards the file once the user confirms", async () => {
			host.dialog.confirms();
			await showWork("unstaged");

			await press("Discard File");

			expect(host.sent("discard_file")).toEqual([
				{ path: "/test/repo", filePath: PATH },
			]);
			expect(owner.landed).toEqual([
				{ path: PATH, side: "unstaged", emptiedBy: "discard" },
			]);
		});

		it("keeps the file when the user cancels", async () => {
			await showWork("unstaged");

			await press("Discard File");

			expect(host.dialog.questions).toHaveLength(1);
			expect(host.sent("discard_file")).toEqual([]);
			expect(owner.landed).toEqual([]);
		});

		it("warns that the changes to a tracked file go", async () => {
			await showWork("unstaged");

			await press("Discard File");

			expect(host.dialog.questions).toEqual([
				expect.stringContaining("Discard changes to src/main.ts"),
			]);
			expect(host.dialog.confirmButtons).toEqual(["Discard"]);
		});

		it("warns that an untracked file goes for good", async () => {
			await showWork("unstaged", {
				...testDiff,
				path: "src/new.ts",
				status: "New",
				untracked: true,
			});

			await press("Discard File");

			expect(host.dialog.questions).toEqual([
				expect.stringContaining("untracked and will be permanently removed"),
			]);
			expect(host.dialog.confirmButtons).toEqual(["Delete"]);
		});

		it("says why when the file cannot be discarded", async () => {
			host.dialog.confirms();
			host.refuses("discard_file", {
				code: "git_error",
				message: "discard exploded",
			});
			await showWork("unstaged");

			await press("Discard File");

			expect(errorsShown()).toEqual(["discard exploded"]);
			expect(owner.landed).toEqual([]);
		});
	});
});
