import { waitFor } from "../harness/wait.js";

function stagingSection(kind: "staged" | "unstaged") {
	return document.querySelector(`[data-testid="staging-${kind}-section"]`);
}

export function visibleFiles(kind: "staged" | "unstaged") {
	return Array.from(
		stagingSection(kind)?.querySelectorAll('[role="treeitem"][data-path]') ??
			[],
		(row) => row.getAttribute("data-path"),
	);
}

export async function pressFolder(
	kind: "staged" | "unstaged",
	{ expanded }: { readonly expanded: boolean },
) {
	const folder = await waitFor(
		`the ${expanded ? "open" : "closed"} folder in ${kind}`,
		() =>
			stagingSection(kind)?.querySelector<HTMLElement>(
				`[role="treeitem"][aria-expanded="${expanded}"]`,
			),
	);
	folder.click();
}
