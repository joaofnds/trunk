import { fireEvent, render, screen, within } from "@testing-library/svelte";
import { tick } from "svelte";
import RepoView from "../../../components/repo/RepoView.svelte";
import { WindowReview } from "../../../lib/review/window-review.svelte.js";
import { clockContext } from "../clock-context.js";
import { FakePanes, type PanesAsSet } from "../fake-panes.svelte.js";
import { reportWidthOf } from "../fake-resize-observer.js";
import { type Pane, paneDivider, paneWidth } from "../pane-divider.js";
import { repoViewProps } from "../repo-view-props.js";

interface ShownPanes extends PanesAsSet {
	readonly reviewActive?: boolean;
}

export class RepoPanes {
	readonly #panes: FakePanes;

	private constructor({ reviewActive = false, ...panes }: ShownPanes) {
		this.#panes = new FakePanes(panes);
		const windowReview = new WindowReview();
		windowReview.setOpen(reviewActive);
		render(RepoView, {
			props: repoViewProps({ panes: this.#panes, windowReview }),
			context: clockContext(),
		});
	}

	static async open(shown: ShownPanes = {}): Promise<RepoPanes> {
		const panes = new RepoPanes(shown);
		await tick();

		return panes;
	}

	get changes(): readonly string[] {
		return this.#panes.changes;
	}

	get keptWidths(): Record<Pane, number | null> {
		return {
			sidebar: this.#panes.sidebar.keptWidth,
			"detail pane": this.#panes.detailPane.keptWidth,
		};
	}

	get widths(): Record<Pane, number> {
		return {
			sidebar: paneWidth("sidebar"),
			"detail pane": paneWidth("detail pane"),
		};
	}

	async press(pane: Pane, key: string): Promise<void> {
		await fireEvent.keyDown(paneDivider(pane), { key });
	}

	async drag(
		pane: Pane,
		from: number,
		...through: readonly number[]
	): Promise<void> {
		await fireEvent.mouseDown(paneDivider(pane), { clientX: from });
		for (const clientX of through) {
			await fireEvent.mouseMove(window, { clientX });
		}
		await fireEvent.mouseUp(window);
	}
}

export const commitDetailPane = () => screen.getByTestId("commit-detail");

export const closeDiffButton = () =>
	screen.queryByRole("button", { name: "Close diff" });

export function addedLineTotal(): string | undefined {
	return within(screen.getByTestId("commit-detail"))
		.queryByText(/^\+\d+$/)
		?.textContent?.trim();
}

export function windowAt(width: number) {
	return reportWidthOf((target) => target.tagName === "MAIN", width);
}
