import { render } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import ComparePanel from "../../../components/commit/ComparePanel.svelte";
import { lineCountsOf } from "../../../lib/files/line-counts.js";
import { clockContext } from "../clock-context.js";
import { makeFile } from "../factories.js";
import { aCommitDetail } from "../shown-commit-detail.js";

export const base = aCommitDetail({
	oid: "aaaa111aaaaa",
	short_oid: "aaaa111",
});
const target = aCommitDetail({ oid: "bbbb222bbbbb", short_oid: "bbbb222" });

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
			files: [makeFile("src/main.ts")],
			lineCounts: lineCountsOf([
				{ path: "src/main.ts", insertions: 48, deletions: 102 },
			]),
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
