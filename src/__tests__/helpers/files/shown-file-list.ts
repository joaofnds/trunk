import { fireEvent, render, screen } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import TreeFileList from "../../../components/files/TreeFileList.svelte";
import { pathKey } from "../../../lib/files/file-status.js";
import { FileTreeExpansion } from "../../../lib/files/file-tree-expansion.svelte.js";
import { makeFile } from "../factories.js";

type FileListProps = ComponentProps<typeof TreeFileList>;

interface GivenProps
	extends Partial<Omit<FileListProps, "selectedPath" | "staging">> {
	readonly selectedPath?: string | null;
}

interface ListedFiles extends GivenProps {
	readonly busy?: readonly string[];
}

function fileListProps({ selectedPath, ...given }: GivenProps) {
	if (selectedPath === undefined) return given;

	return {
		...given,
		selectedPath: selectedPath === null ? null : pathKey(selectedPath),
	};
}

export function showFileList(
	paths: readonly string[],
	{ busy = [], ...props }: ListedFiles = {},
	target?: HTMLElement,
) {
	const asked: string[] = [];
	const treeMode = props.treeMode ?? false;
	const view = render(TreeFileList, {
		...(target && { target }),
		props: {
			label: "Files",
			files: paths.map((path) => makeFile(path)),
			treeMode,
			expansion: new FileTreeExpansion(
				() => treeMode,
				() => "",
			),
			staging: {
				action: "stage",
				busy: new Set(busy.map((path) => pathKey(path))),
				onfile: (path) => asked.push(`stage ${path}`),
				onfolder: (path) => asked.push(`stage ${path}/`),
				onfoldermenu: (_, path) => asked.push(`menu ${path}/`),
			},
			onfileclick: (path) => asked.push(`open ${path}`),
			onfilecontextmenu: (_, path) => asked.push(`menu ${path}`),
			selectedPath: null,
			commentTallies: new Map(),
			lineCounts: new Map(),
			...fileListProps(props),
		},
	});

	return {
		asked: asked as readonly string[],
		container: view.container,
		given: (next: GivenProps) => view.rerender(fileListProps(next)),
	};
}

export function flatList(): HTMLElement {
	return screen.getByRole("listbox");
}

export function fileTree(): HTMLElement {
	return screen.getByRole("tree");
}

export function cursorRow(): HTMLElement {
	return (
		screen.queryByRole("option", { selected: true }) ??
		screen.getByRole("treeitem", { selected: true })
	);
}

export function directoryNamed(name: string): HTMLElement {
	return screen.getByRole("treeitem", { name: new RegExp(`^${name}`) });
}

/** Answers whether the key went unhandled. */
export function pressKey(element: Element, key: string): Promise<boolean> {
	return fireEvent.keyDown(element, { key });
}
