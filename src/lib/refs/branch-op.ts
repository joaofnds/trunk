import { reportErrorToast } from "../error-report.js";
import { safeInvoke } from "../invoke.js";
import type { OpenMessageEditor } from "../message-editor.js";

/** Runs after the gesture succeeds. The backend emits no `repo-changed` on an
 * `Err` path, so a caller that refreshes locally owns that refresh here. */
type OnDone = () => Promise<void> | void;

export async function mergeBranch({
	repoPath,
	branch,
	openMessageEditor,
	onDone,
}: {
	repoPath: string;
	branch: string;
	openMessageEditor: OpenMessageEditor;
	onDone?: OnDone | undefined;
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
			// Returning without continuing leaves the merge in progress on purpose —
			// the user resumes or aborts it from the operation banner.
			if (msg == null) return;
			await safeInvoke("merge_continue", { path: repoPath, message: msg });
		}

		await onDone?.();
	} catch (e) {
		reportErrorToast(e, "Merge failed");
	}
}

export async function rebaseBranch({
	repoPath,
	ontoBranch,
	onDone,
}: {
	repoPath: string;
	ontoBranch: string;
	onDone?: OnDone | undefined;
}): Promise<void> {
	try {
		await safeInvoke("rebase_branch", { path: repoPath, ontoBranch });

		await onDone?.();
	} catch (e) {
		reportErrorToast(e, "Rebase failed");
	}
}
