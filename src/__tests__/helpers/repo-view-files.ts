import { fireEvent, screen, waitFor, within } from "@testing-library/svelte";
import { expect, vi } from "vitest";
import type { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import { REPO_CHANGE_DELAY_MS } from "../../lib/coalesced-task.js";
import type {
	FileDiff,
	FileStatus,
	WorkingTreeStatus,
} from "../../lib/command-replies.js";
import type { ContentMode } from "../../lib/types.js";
import { makeFile, makeMergeSides } from "./factories.js";
import { repliesShown } from "./replies-shown.js";
import {
	loadedFile,
	RepoViewHost,
	selectChangedLine,
} from "./repo-view-host.js";

function conflict(path: string): FileStatus {
	return { ...makeFile(path, "Conflicted"), can_take_sides: true };
}

export class RepoViewFiles extends RepoViewHost {
	seedStatus({
		staged = [],
		unstaged = [],
		conflicted = [],
	}: Partial<WorkingTreeStatus>): void {
		this.seedResponse("get_status", { staged, unstaged, conflicted });
	}

	async openUnstagedFile(
		file: FileDiff,
		{
			neighbors = [],
			...options
		}: {
			neighbors?: FileStatus[];
			reviewActive?: boolean;
			contentMode?: ContentMode;
		} = {},
	) {
		this.seedStatus({ unstaged: [makeFile(file.path), ...neighbors] });
		this.seedResponse("diff_unstaged", [file]);
		const view = await this.openRepository(options);

		await fireEvent.click(await screen.findByTitle(file.path));
		await vi.dynamicImportSettled();
		await screen.findByText(file.hunks[0].lines[0].content);

		return view;
	}

	async openSelection(file: FileDiff, mode: ContentMode) {
		const view = await this.openUnstagedFile(file);

		if (mode === "full") {
			await view.rerender({
				oncontentmodechange: (mode) =>
					void view.rerender({ contentMode: mode }),
			});
			await fireEvent.click(
				screen.getByRole("button", { name: "Show full file" }),
			);
			await screen.findByRole("button", { name: "Show hunks" });
		}

		const content = file.hunks[0].lines[0].content;
		await selectChangedLine(content);

		return screen.getByText(content).closest(".diff-line");
	}

	async pickTrackedFile(file: FileDiff): Promise<void> {
		this.seedResponse("list_tracked_files", [
			{ path: file.path, changed: false },
		]);
		this.seedResponse("open_current_file", [file]);

		await fireEvent.click(await screen.findByText(/Comment on a file/));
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

		await this.emit("review-show-panel", null);
		await this.pickTrackedFile(untouched);
		await view.rerender({ reviewActive: false });
		expect(screen.getByText(untouched.hunks[0].lines[0].content)).toBeVisible();

		return view;
	}

	async openConflict(
		path: string,
		{
			paths = [path],
			baseOid = null,
		}: { paths?: string[]; baseOid?: string | null } = {},
	) {
		this.seedStatus({ conflicted: paths.map(conflict) });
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

	async takeAllCurrent(path: string, remaining: string[]) {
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
			conflicted: remaining.map(conflict),
		};
		this.seedStatus(status);
		save.release(null);
		await refreshed.entered;
		refreshed.release(status);
		await repliesShown();
	}

	async reportWrite(path: string, scheduler: FakeScheduler): Promise<void> {
		await this.emitRepoChanged({ repo: "/repo", paths: [path] });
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
	const scroller = document.querySelector<HTMLElement>(
		".exact-virtual-viewport",
	);
	if (!scroller) throw new Error("diff scroller missing");

	return scroller;
}
