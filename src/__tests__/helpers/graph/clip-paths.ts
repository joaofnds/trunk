import { openGraph } from "../open-graph.js";
import { repliesShown } from "../replies-shown.js";

export async function openGraphPair() {
	const background = openGraph({ repoPath: "/repo/a", tabActive: false });
	const shown = openGraph({ repoPath: "/repo/b" });
	await repliesShown();

	return { background, shown };
}

export function clipPathsDeclaredIn(container: HTMLElement): string[] {
	return Array.from(container.querySelectorAll("clipPath")).map(({ id }) => id);
}

export function clipPathsNamedIn(container: HTMLElement): string[] {
	return Array.from(container.querySelectorAll("[clip-path]")).map(
		(node) => node.getAttribute("clip-path")?.slice(5, -1) ?? "",
	);
}
