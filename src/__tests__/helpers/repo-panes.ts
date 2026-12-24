import { fireEvent, render, screen } from "@testing-library/svelte";
import { type ComponentProps, tick } from "svelte";
import RepoView from "../../components/repo/RepoView.svelte";
import { clockContext } from "./clock-context.js";
import { repoViewProps } from "./repo-view-props.js";

export type Pane = "sidebar" | "detail pane";

type RepoViewProps = ComponentProps<typeof RepoView>;

/** A repository's view, resized through the dividers of its side panes. */
export class RepoPanes {
	/** Every width and collapse the view asked for, oldest first. */
	readonly changes: string[] = [];

	private constructor(shown: Partial<RepoViewProps>) {
		const view = render(RepoView, {
			props: repoViewProps({
				...shown,
				onleftpanewidthchange: (width) => {
					this.changes.push(`left width ${width}`);
					void view.rerender({ leftPaneWidth: width });
				},
				onrightpanewidthchange: (width) => {
					this.changes.push(`right width ${width}`);
					void view.rerender({ rightPaneWidth: width });
				},
				onleftpanecollapsedchange: (collapsed) => {
					this.changes.push(`left collapsed ${collapsed}`);
					void view.rerender({ leftPaneCollapsed: collapsed });
				},
				onrightpanecollapsedchange: (collapsed) => {
					this.changes.push(`right collapsed ${collapsed}`);
					void view.rerender({ rightPaneCollapsed: collapsed });
				},
			}),
			context: clockContext(),
		});
	}

	static async open(
		shown: Partial<RepoViewProps> = { leftPaneWidth: 200, rightPaneWidth: 300 },
	): Promise<RepoPanes> {
		const panes = new RepoPanes(shown);
		await tick();

		return panes;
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
