import { render, screen } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import DirectoryRow from "../../../components/files/DirectoryRow.svelte";
import type { DirectoryNode, FileNode } from "../../../lib/files/build-tree.js";
import { pathKey } from "../../../lib/files/file-status.js";
import { makeFile } from "../factories.js";

export function directoryOf(count: number, name = "src"): DirectoryNode {
	return {
		type: "directory",
		name,
		path: pathKey(name),
		children: Array.from({ length: count }, (_, index) => ({
			type: "file",
			name: `file${index}.ts`,
			path: pathKey(`${name}/file${index}.ts`),
			file: makeFile(`${name}/file${index}.ts`),
		})),
		compressedParents: [],
		positions: [],
	};
}

/** The first is hidden in a file of its own and the second in one of its folder's. */
export function directoryHiding(own: number, nested: number): DirectoryNode {
	const folder = directoryOf(1, "src/lib");

	return {
		...directoryOf(1),
		children: [
			hiding(own, "src"),
			{ ...folder, children: [hiding(nested, "src/lib")] },
		],
	};
}

function hiding(changes: number, directory: string): FileNode {
	const path = `${directory}/spaced.ts`;

	return {
		type: "file",
		name: "spaced.ts",
		path: pathKey(path),
		file: { ...makeFile(path), hidden_whitespace_changes: changes },
	};
}

export function showDirectoryRow(
	props: Partial<ComponentProps<typeof DirectoryRow>> = {},
): readonly string[] {
	const asked: string[] = [];
	render(DirectoryRow, {
		props: {
			node: directoryOf(2),
			depth: 0,
			expanded: false,
			selected: false,
			filtering: false,
			staging: { action: "stage", run: () => asked.push("act") },
			isLoading: false,
			commentTallies: new Map(),
			lineCounts: new Map(),
			ontoggle: () => asked.push("fold"),
			oncontextmenu: () => asked.push("menu"),
			...props,
		},
	});

	return asked;
}

export const directoryRow = () => screen.getByRole("treeitem");

export const directoryAction = () =>
	screen.getByRole("button", { name: "Stage directory" });
