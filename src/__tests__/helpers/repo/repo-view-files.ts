import { fireEvent, screen, waitFor, within } from "@testing-library/svelte";
import { expect, vi } from "vitest";
import type { FakeScheduler } from "../../../../tests/app/fakes/scheduler.js";
import { REPO_CHANGE_DELAY_MS } from "../../../lib/coalesced-task.js";
import type {
	FileDiff,
	FileStatus,
	ObjectId,
} from "../../../lib/command-replies.js";
import type { ContentMode } from "../../../lib/files/diff-modes.js";
import { findByTooltip } from "../by-tooltip.js";
import { DIFF_LINE, DIFF_VIEWPORT } from "../diff-parts.js";
import { aConflict, makeFile, makeMergeSides } from "../factories.js";
import { repliesShown } from "../replies-shown.js";
import {
	loadedFile,
	RepoViewHost,
	selectChangedLine,
} from "../repo-view-host.js";

export class RepoViewFiles extends RepoViewHost {
	async openUnstagedFile(
		file: FileDiff,
		{
			neighbors = [],
			...options
		}: {
			neighbors?: readonly FileStatus[];
			reviewActive?: boolean;
			contentMode?: ContentMode;
		} = {},
	) {
		this.seedStatus({ unstaged: [makeFile(file.path), ...neighbors] });
		this.seedResponse("diff_unstaged", file);
		const view = await this.openRepository(options);

		await fireEvent.click(await findByTooltip(document.body, file.path));
		await vi.dynamicImportSettled();
		await screen.findByText(file.hunks[0].lines[0].content);

		return view;
	}

	async openSelection(file: FileDiff, mode: ContentMode) {
		await this.openUnstagedFile(file);

		if (mode === "full") {
			await fireEvent.click(
				screen.getByRole("button", { name: "Show full file" }),
			);
			await screen.findByRole("button", { name: "Show hunks" });
		}

		const content = file.hunks[0].lines[0].content;
		await selectChangedLine(content);

		return screen.getByText(content).closest(DIFF_LINE);
	}

	async pickTrackedFile(file: FileDiff): Promise<void> {
		this.seedResponse("list_tracked_files", [
			{ path: file.path, changed: false },
		]);
		this.seedResponse("open_current_file", file);

		await fireEvent.click(await screen.findByText(/Comment on a File/));
		const finder = await screen.findByRole("listbox", {
			name: "Tracked files",
		});
		await fireEvent.click(await within(finder).findByRole("option"));
		await screen.findByText(file.hunks[0].lines[0].content);
	}

	async showTrackedFileOverStagingFile({
		contentMode,
		edited,
		untouched,
		neighbor,
	}: {
		contentMode: ContentMode;
		edited: FileDiff;
		untouched: FileDiff;
		neighbor: FileStatus;
	}) {
		const view = await this.openUnstagedFile(edited, {
			neighbors: [neighbor],
			reviewActive: true,
			contentMode,
		});

		await view.pressReview();
		await this.pickTrackedFile(untouched);
		await view.setReviewing(false);
		expect(screen.getByText(untouched.hunks[0].lines[0].content)).toBeVisible();

		return view;
	}

	async openConflict(
		path: string,
		{
			paths = [path],
			baseOid = null,
		}: { paths?: readonly string[]; baseOid?: ObjectId | null } = {},
	) {
		this.seedStatus({ conflicted: paths.map(aConflict) });
		this.seedResponse("can_take_sides", true);
		for (const file of paths) {
			const name = file.replace(".txt", "");
			const sides = {
				...makeMergeSides(`${name} ours`, `${name} theirs`),
				base_oid: baseOid,
			};
			if (file === path) {
				this.seedResponse("get_merge_sides", sides);
				continue;
			}

			this.holdNextReply(
				"get_merge_sides",
				(args) => args.filePath === file,
			).release(sides);
		}

		await this.openRepository();
		await fireEvent.click(await screen.findByText(path));
		await screen.findByRole("button", {
			name: "Take conflict 1 from Current (Ours)",
		});
	}

	async takeAllCurrent(path: string, remaining: readonly string[]) {
		const row = screen
			.getAllByTestId("staging-file")
			.find((file) => file.dataset.path === path);
		if (!row) throw new Error(`Missing conflicted file ${path}`);

		await fireEvent.contextMenu(row);
		await waitFor(() =>
			expect(this.contextMenu.items()).toContainEqual({
				label: "Take All Current",
				enabled: true,
			}),
		);

		const save = this.holdNextReply(
			"save_merge_result",
			(args) => args.filePath === path,
		);
		this.contextMenu.choose("Take All Current");
		await save.entered;

		const refreshed = this.holdNextReply("get_status");
		const status = {
			unstaged: [],
			staged: [makeFile(path)],
			conflicted: remaining.map(aConflict),
		};
		this.seedStatus(status);
		save.release();
		await refreshed.entered;
		refreshed.release(status);
		await repliesShown();
	}

	async reportWrite(path: string, scheduler: FakeScheduler): Promise<void> {
		await this.emitRepoChanged("/repo", { kind: "files", paths: [path] });
		await repliesShown();
		scheduler.advanceBy(REPO_CHANGE_DELAY_MS);
		await repliesShown();
	}
}

export function unchangedFile({
	name,
	content,
}: {
	name: string;
	content: string;
}): FileDiff {
	const file = loadedFile(name, content);
	const first = file.hunks[0];

	return {
		...file,
		hunks: [
			{
				...first,
				header: "@@ -1,1 +1,1 @@",
				old_start: 1,
				old_lines: 1,
				lines: [{ ...first.lines[0], origin: "Context", old_lineno: 1 }],
			},
		],
	};
}

export function diffScroller(): HTMLElement {
	const scroller = document.querySelector<HTMLElement>(DIFF_VIEWPORT);
	if (!scroller) throw new Error("diff scroller missing");

	return scroller;
}
