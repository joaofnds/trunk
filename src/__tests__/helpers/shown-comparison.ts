import { render } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import ComparePanel from "../../components/commit/ComparePanel.svelte";
import { changedFile } from "./changed-file.js";
import { clockContext } from "./clock-context.js";
import { aCommitDetail } from "./shown-commit-detail.js";

export const base = aCommitDetail({
	oid: "aaaa111aaaaa",
	short_oid: "aaaa111",
});
const target = aCommitDetail({ oid: "bbbb222bbbbb", short_oid: "bbbb222" });

/** The comparison of `base` with a later commit, which changed one file, and
 *  what it asked for. */
export function showComparison(
	props: Partial<ComponentProps<typeof ComparePanel>> = {},
): readonly string[] {
	const asked: string[] = [];
	render(ComparePanel, {
		props: {
			repoPath: "/repo",
			treeViewEnabled: false,
			ontreeviewtoggle: () => {},
			base,
			target,
			fileDiffs: [changedFile([], "src/main.ts")],
			stat: { insertions: 48, deletions: 102, files_changed: 3 },
			selectedFile: null,
			onfileselect: (path) => asked.push(`open ${path}`),
			onswap: () => asked.push("swap"),
			onclose: () => asked.push("close"),
			onfilehistory: (file) => asked.push(`history of ${file.path}`),
			...props,
		},
		context: clockContext(),
	});

	return asked;
}
