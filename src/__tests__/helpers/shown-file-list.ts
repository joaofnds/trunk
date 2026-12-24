import { fireEvent, render, screen } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import TreeFileList from "../../components/files/TreeFileList.svelte";
import { makeFile } from "./factories.js";

type FileListProps = ComponentProps<typeof TreeFileList>;

/** A flat list of the files at `paths`, whose files can be staged, and what it
 *  asked for. */
export function showFileList(
	paths: readonly string[],
	props: Partial<FileListProps> = {},
	target?: HTMLElement,
) {
	const asked: string[] = [];
	const view = render(TreeFileList, {
		...(target && { target }),
		props: {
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
			...props,
		},
	});

	return {
		asked: asked as readonly string[],
		container: view.container,
		given: (next: Partial<FileListProps>) => view.rerender(next),
	};
}

export function flatList(): HTMLElement {
	return screen.getByRole("listbox");
}

export function fileTree(): HTMLElement {
	return screen.getByRole("tree");
}

/** The row the list's cursor is on. */
export function cursorRow(): HTMLElement {
	return (
		screen.queryByRole("option", { selected: true }) ??
		screen.getByRole("treeitem", { selected: true })
	);
}

/** The row of the directory `name`. */
export function directoryNamed(name: string): HTMLElement {
	return screen.getByRole("treeitem", { name: new RegExp(`^${name}`) });
}

/** Presses `key` on `element`, and says whether it went unhandled. */
export function pressKey(element: Element, key: string): Promise<boolean> {
	return fireEvent.keyDown(element, { key });
}
