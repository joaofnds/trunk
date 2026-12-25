import { fireEvent, render, screen } from "@testing-library/svelte";
import { tick } from "svelte";
import RepoView from "../../components/repo/RepoView.svelte";
import { WindowReview } from "../../lib/review/window-review.svelte.js";
import { clockContext } from "./clock-context.js";
import { FakePanes, type PanesAsSet } from "./fake-panes.svelte.js";
import { repoViewProps } from "./repo-view-props.js";

export type Pane = "sidebar" | "detail pane";

interface ShownPanes extends PanesAsSet {
	readonly reviewActive?: boolean;
}

/** A repository's view, resized through the dividers of its side panes. */
export class RepoPanes {
	readonly #panes: FakePanes;

	private constructor({ reviewActive = false, ...panes }: ShownPanes) {
		this.#panes = new FakePanes(panes);
		const windowReview = new WindowReview();
		windowReview.open = reviewActive;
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

	/** Every width and collapse the view asked for, oldest first. */
	get changes(): readonly string[] {
		return this.#panes.changes;
	}

	/** The widths kept for the next launch, null for a pane that kept none. */
	get keptWidths(): Record<Pane, number | null> {
		return {
			sidebar: this.#panes.sidebar.keptWidth,
			"detail pane": this.#panes.detailPane.keptWidth,
		};
	}

	divider(pane: Pane): HTMLElement {
		return screen.getByRole("slider", { name: `Resize ${pane}` });
	}

	/** The widths the panes are drawn at. */
	get widths(): Record<Pane, number> {
		return {
			sidebar: Number(this.divider("sidebar").getAttribute("aria-valuenow")),
			"detail pane": Number(
				this.divider("detail pane").getAttribute("aria-valuenow"),
			),
		};
	}

	async press(pane: Pane, key: string): Promise<void> {
		await fireEvent.keyDown(this.divider(pane), { key });
	}

	/** Drags a divider through the places in `through`, across the window. */
	async drag(
		pane: Pane,
		from: number,
		...through: readonly number[]
	): Promise<void> {
		await fireEvent.mouseDown(this.divider(pane), { clientX: from });
		for (const clientX of through) {
			await fireEvent.mouseMove(window, { clientX });
		}
		await fireEvent.mouseUp(window);
	}
}
