import { fireEvent, screen } from "@testing-library/svelte";
import { vi } from "vitest";
import type { CommandError } from "../../../lib/command-replies.js";
import { repliesShown } from "../replies-shown.js";
import {
	fileDiff,
	listed,
	loadedFile,
	type RepoViewHost,
} from "../repo-view-host.js";

export async function clickStageHunk() {
	await vi.dynamicImportSettled();
	await fireEvent.click(
		await screen.findByRole("button", { name: "Stage hunk" }),
	);
}

export async function openDiffThenReloadItRejectedAs(
	host: RepoViewHost,
	rejection: CommandError,
) {
	const file = loadedFile("one", "first file content");
	host.seedResponse("get_status", {
		unstaged: [listed("one")],
		staged: [],
		conflicted: [],
	});
	host.seedResponse("diff_unstaged", file);
	await host.openRepository();
	await fireEvent.click(await screen.findByText(file.path));
	await screen.findByText("first file content");
	const reload = host.holdNextReply("diff_unstaged");

	await host.emitRepoChanged("/repo", { kind: "command", revision: null });
	await reload.entered;
	reload.reject(rejection);
	await repliesShown();
}

export async function stageHunkWithStatusRejectedAs(
	host: RepoViewHost,
	rejection: CommandError,
) {
	const file = loadedFile("one", "first file content");
	host.seedResponse("get_status", {
		unstaged: [listed("one")],
		staged: [],
		conflicted: [],
	});
	host.seedResponse("diff_unstaged", file);
	await host.openRepository();
	await fireEvent.click(await screen.findByText(file.path));
	host.seedResponse("stage_hunk", { file_still_changed: true });
	const status = host.holdNextReply("get_status");

	await clickStageHunk();
	await status.entered;
	status.reject(rejection);
	await repliesShown();
}

export async function openCurrentFile(host: RepoViewHost) {
	host.seedResponse("open_current_file", fileDiff("current"));
	await pickCurrentFile(host);
	await screen.findByText("current file content");
}

export async function reloadCurrentFileRejectedAs(
	host: RepoViewHost,
	rejection: CommandError,
) {
	const reload = host.holdNextReply("open_current_file");
	await host.emitRepoChanged("/repo", { kind: "command", revision: null });
	await reload.entered;

	reload.reject(rejection);
	await repliesShown();
}

export async function pickCurrentFile(host: RepoViewHost) {
	host.seedResponse("list_tracked_files", [
		{ path: "current.txt", changed: false },
	]);

	const view = await host.openRepository();
	await view.setReviewing(true);

	await fireEvent.click(await screen.findByText(/Comment on a File/));
	await fireEvent.click(
		await screen.findByRole("option", { name: "current.txt" }),
	);
}
