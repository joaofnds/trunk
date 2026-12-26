import { fireEvent, render, screen } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import TreeFileList from "../../components/files/TreeFileList.svelte";
import { pathKey } from "../../lib/files/file-status.js";
import { makeFile } from "./factories.js";

type FileListProps = ComponentProps<typeof TreeFileList>;

interface GivenProps extends Partial<Omit<FileListProps, "selectedPath">> {
	readonly selectedPath?: string | null;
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
	props: GivenProps = {},
	target?: HTMLElement,
) {
	const asked: string[] = [];
	const view = render(TreeFileList, {
		...(target && { target }),
		props: {
			label: "Files",
			files: paths.map((path) => makeFile(path)),
			treeMode: false,
			staging: {
				action: "stage",
				onfile: (path) => asked.push(`stage ${path}`),
				onfolder: (path) => asked.push(`stage ${path}/`),
			},
			onfileclick: (path) => asked.push(`open ${path}`),
			onfilecontextmenu: (_, path) => asked.push(`menu ${path}`),
			selectedPath: null,
			commentTallies: new Map(),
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

/** Presses `key` on `element`, and says whether it went unhandled. */
export function pressKey(element: Element, key: string): Promise<boolean> {
	return fireEvent.keyDown(element, { key });
}
