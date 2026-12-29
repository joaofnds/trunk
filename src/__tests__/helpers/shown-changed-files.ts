import { fireEvent, render, screen } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import ChangedFileList from "../../components/files/ChangedFileList.svelte";
import type { FileStatus } from "../../lib/command-replies.js";
import { displayPath } from "../../lib/files/file-status.js";
import { makeFile } from "./factories.js";

type ListProps = ComponentProps<typeof ChangedFileList>;

export class ShownChangedFiles {
	readonly opened: string[] = [];
	readonly #view;

	constructor(files: readonly FileStatus[], props: Partial<ListProps> = {}) {
		this.#view = render(ChangedFileList, {
			props: {
				files,
				lineCounts: new Map(),
				selectedFile: null,
				treeViewEnabled: true,
				ontreeviewtoggle: () => {},
				onfilehistory: null,
				commentTallies: new Map(),
				repoPath: "/repo",
				onfileselect: (path) => this.opened.push(displayPath(path)),
				...props,
			},
		});
	}

	get tree(): HTMLElement {
		return screen.getByRole("tree", { name: "Changed files" });
	}

	get filter(): HTMLElement {
		return screen.getByRole("textbox", { name: "Filter files" });
	}

	get filterTrigger(): HTMLElement {
		return screen.getByRole("button", { name: "Filter files" });
	}

	get foldAll(): HTMLElement {
		return screen.getByRole("button", { name: / all directories$/ });
	}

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

export function filesListed(): string[] {
	return screen
		.getAllByRole("treeitem")
		.flatMap((row) => row.getAttribute("data-path") ?? []);
}

export function renamedFrom(oldPath: string, path: string): FileStatus {
	return { ...makeFile(path, "Renamed"), old_path: oldPath };
}

export function marksIn(element: Element): (string | null)[] {
	return Array.from(element.querySelectorAll("mark")).map(
		(mark) => mark.textContent,
	);
}
