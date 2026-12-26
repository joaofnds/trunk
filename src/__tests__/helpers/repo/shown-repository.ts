import { render } from "@testing-library/svelte";
import RepoView from "../../../components/repo/RepoView.svelte";
import type { ViewSettings } from "../../../lib/view-settings.svelte.js";
import { clockContext } from "../clock-context.js";
import { columnHeader } from "../graph-columns.js";
import { repoViewProps } from "../repo-view-props.js";
import type { RepositoryReadHost } from "../repository-read-host.js";

/** One tab's repository, shown the way its window's settings say. */
export class ShownRepository {
	readonly #view;

	constructor(
		private readonly host: RepositoryReadHost,
		{ treeView, columnVisibility }: ViewSettings,
		repoPath = "/repo",
	) {
		this.#view = render(RepoView, {
			props: repoViewProps({ repoPath, treeView, columnVisibility }),
			context: clockContext(),
		});
	}

	get container(): HTMLElement {
		return this.#view.container;
	}

	leave(): Promise<void> {
		return this.#view.rerender({ tabActive: false });
	}

	comeBack(): Promise<void> {
		return this.#view.rerender({ tabActive: true });
	}

	columns(): (string | null)[] {
		return Array.from(
			columnHeader(this.container).querySelectorAll("[data-column]"),
			(cell) => cell.getAttribute("data-column"),
		);
	}

	async chooseColumn(label: string): Promise<void> {
		await this.host.openMenuOn(columnHeader(this.container));
		this.host.contextMenu.choose(label);
	}
}
