import { reportErrorToast } from "../error-report.js";
import { safeInvoke } from "../invoke.js";
import type { OpenMessageEditor } from "../message-editor.js";

export async function mergeBranch({
	repoPath,
	branch,
	openMessageEditor,
}: {
	repoPath: string;
	branch: string;
	openMessageEditor: OpenMessageEditor;
}): Promise<void> {
	try {
		const result = await safeInvoke("merge_branch_begin", {
			path: repoPath,
			branch,
		});

		if (result.kind === "ready") {
			const msg = await openMessageEditor({
				title: "Merge commit message",
				message: result.message,
			});
			// Returning without continuing leaves the merge in progress on purpose, since
			// the user resumes or aborts it from the operation banner.
			if (msg == null) return;

			await safeInvoke("merge_continue", { path: repoPath, message: msg });
		}
	} catch (e) {
		reportErrorToast(e, "Could not merge the branch");
	}
}

export async function rebaseBranch({
	repoPath,
	ontoBranch,
}: {
	repoPath: string;
	ontoBranch: string;
}): Promise<void> {
	try {
		await safeInvoke("rebase_branch", { path: repoPath, ontoBranch });
	} catch (e) {
		reportErrorToast(e, "Could not rebase the branch");
	}
}
