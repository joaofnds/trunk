import { fireEvent, render, screen, within } from "@testing-library/svelte";
import RepoView from "../../../components/repo/RepoView.svelte";
import type { FileDiff } from "../../../lib/command-replies.js";
import type { DiffPreferences } from "../../../lib/diff/diff-preferences.svelte.js";
import { added, changedFile, hunkWith } from "../changed-file.js";
import { clockContext } from "../clock-context.js";
import { repoViewProps } from "../repo-view-props.js";
import type { RepositoryReadHost } from "../repository-read-host.js";

export function oneLineFile(path: string, content?: string): FileDiff {
	return changedFile(
		content === undefined ? [] : [hunkWith("@@ -1 +1 @@", [added(content, 1)])],
		path,
	);
}

export async function mountCommit(diffPreferences: DiffPreferences) {
	const view = render(RepoView, {
		props: repoViewProps({
			diffPreferences,
		}),
		context: clockContext(),
	});
	const rows = await screen.findAllByTestId("commit-row");
	await fireEvent.click(rows[0]);
	await screen.findByTestId("commit-detail");

	return view;
}

export async function openCommitFile(
	host: RepositoryReadHost,
	path: string,
	content: string,
) {
	host.seedResponse("diff_commit_file", oneLineFile(path, content));
	await fireEvent.click(
		within(screen.getByTestId("commit-detail")).getByText(path),
	);
	await screen.findByText(content);
}

export async function selectCommitFile(path: string) {
	await fireEvent.click(
		within(screen.getByTestId("commit-detail")).getByText(path),
	);
}
