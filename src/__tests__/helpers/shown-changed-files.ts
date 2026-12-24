import { fireEvent, render, screen } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import ChangedFileList from "../../components/files/ChangedFileList.svelte";
import type { FileDiff } from "../../lib/command-replies.js";
import { changedFile } from "./changed-file.js";

type ListProps = ComponentProps<typeof ChangedFileList>;

/** The files a comparison changed, listed as a tree. */
export class ShownChangedFiles {
	readonly opened: string[] = [];
	readonly #view;

	constructor(files: readonly FileDiff[], props: Partial<ListProps> = {}) {
		this.#view = render(ChangedFileList, {
			props: {
				fileDiffs: Array.from(files),
				stat: null,
				selectedFile: null,
				treeViewEnabled: true,
				ontreeviewtoggle: () => {},
				onfilehistory: undefined,
				repoPath: "/repo",
				onfileselect: (path) => this.opened.push(path),
				...props,
			},
		});
	}

	get tree(): HTMLElement {
		return screen.getByRole("tree");
	}

	/** The field that filters the files, once it is open. */
	get filter(): HTMLElement {
		return screen.getByRole("textbox", { name: "Filter files" });
	}

	/** The button that opens the filter while it is closed. */
	get filterTrigger(): HTMLElement {
		return screen.getByRole("button", { name: "Filter files" });
	}

	/** The button that folds every directory, or shows them again. */
	get foldAll(): HTMLElement {
		return screen.getByRole("button", { name: / all directories$/ });
	}

	/** Opens the filter and writes `text` in it. */
	async filterBy(text: string): Promise<void> {
		if (!screen.queryByRole("textbox", { name: "Filter files" })) {
			await fireEvent.click(this.filterTrigger);
		}
		await fireEvent.input(this.filter, { target: { value: text } });
	}

	given(props: Partial<ListProps>): Promise<void> {
		return this.#view.rerender(props);
	}
}

/** The path of each file listed, or how a renamed one is titled. */
export function filesListed(): string[] {
	return screen
		.getAllByRole("treeitem")
		.flatMap((row) => row.getAttribute("data-path") ?? []);
}

export function modified(path: string): FileDiff {
	return changedFile([], path);
}

export function renamedFrom(oldPath: string, path: string): FileDiff {
	return { ...modified(path), old_path: oldPath, status: "Renamed" };
}

/** The stretches of `element` that a filter marks. */
export function marksIn(element: Element): (string | null)[] {
	return Array.from(element.querySelectorAll("mark")).map(
		(mark) => mark.textContent,
	);
}
