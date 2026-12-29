import { reportErrorToast } from "../error-report.js";
import { safeInvoke } from "../invoke.js";
import type { OpenMessageEditor } from "../message-editor.js";
import { showToast } from "../toast.svelte.js";
import type { MenuRef } from "./shown-ref.js";

export async function mergeBranch({
	repoPath,
	branch,
	openMessageEditor,
}: {
	repoPath: string;
	branch: MenuRef;
	openMessageEditor: OpenMessageEditor;
}): Promise<void> {
	try {
		const result = await safeInvoke("merge_branch_begin", {
			path: repoPath,
			branch: branch.refName,
		});

		if (result.kind === "up_to_date") tellNothingToDo(branch);

		if (result.kind === "ready") {
			const message = await openMessageEditor({
				title: "Merge Commit Message",
				message: result.message,
			});
			// Returning without continuing leaves the merge in progress on purpose, since
			// the user resumes or aborts it from the operation banner.
			if (message == null) return;

			await safeInvoke("merge_continue", { path: repoPath, message: message });
		}
	} catch (error) {
		reportErrorToast(error, "Could not merge the branch");
	}
}

export async function rebaseBranch({
	repoPath,
	onto,
}: {
	repoPath: string;
	onto: MenuRef;
}): Promise<void> {
	try {
		const ended = await safeInvoke("rebase_branch", {
			path: repoPath,
			ontoBranch: onto.refName,
		});
		if (ended.kind === "up_to_date") tellNothingToDo(onto);
	} catch (error) {
		reportErrorToast(error, "Could not rebase the branch");
	}
}

function tellNothingToDo(branch: MenuRef): void {
	showToast(`Already up to date with ${branch.shown}`, "success");
}
