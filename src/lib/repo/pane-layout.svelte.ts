import { onMount } from "svelte";
import { LoadedPreference } from "../settings/loaded-preference.svelte.js";
import type { Preference } from "../settings/preferences.js";
import { showToast } from "../toast.svelte.js";
import {
	DEFAULT_DETAIL_PANE_WIDTH,
	DEFAULT_SIDEBAR_WIDTH,
	detailPaneCollapsedPreference,
	detailPaneWidthPreference,
	reviewSidebarCollapsedPreference,
	sidebarCollapsedPreference,
	sidebarWidthPreference,
} from "./pane-preferences.js";
import type { SidePane } from "./pane-sizing.js";
import type { WindowPanes } from "./side-panes.svelte.js";

interface PaneLayoutView {
	/** Whether the window shows a review, whose sidebar collapses on its own and which
	 *  has no detail pane. */
	reviewing(): boolean;
}

/** The side panes every tab of the window shares: how wide each is and whether
 *  it is folded away. Construct during component initialisation. */
export class PaneLayout implements WindowPanes {
	readonly sidebar: SidePane;
	readonly detailPane: SidePane;

	constructor(view: PaneLayoutView) {
		const sidebarWidth = new KeptSetting(
			DEFAULT_SIDEBAR_WIDTH,
			sidebarWidthPreference,
		);
		const sidebarCollapsed = new KeptSetting(false, sidebarCollapsedPreference);
		const reviewSidebarCollapsed = new KeptSetting(
			false,
			reviewSidebarCollapsedPreference,
		);
		const detailPaneWidth = new KeptSetting(
			DEFAULT_DETAIL_PANE_WIDTH,
			detailPaneWidthPreference,
		);
		const detailPaneCollapsed = new KeptSetting(
			false,
			detailPaneCollapsedPreference,
		);

		this.sidebar = new KeptPane({
			width: sidebarWidth,
			collapsed: () =>
				view.reviewing() ? reviewSidebarCollapsed : sidebarCollapsed,
			drawn: () => true,
		});
		this.detailPane = new KeptPane({
			width: detailPaneWidth,
			collapsed: () => detailPaneCollapsed,
			drawn: () => !view.reviewing(),
		});

		onMount(() => {
			sidebarWidth.load();
			detailPaneWidth.load();
			sidebarCollapsed.load();
			detailPaneCollapsed.load();
			reviewSidebarCollapsed.load();
		});
	}

	toggleSidebar(): void {
		this.sidebar.collapse(!this.sidebar.collapsed);
	}

	toggleDetailPane(): void {
		this.detailPane.collapse(!this.detailPane.collapsed);
	}
}

interface KeptPaneSettings {
	readonly width: KeptSetting<number>;
	collapsed(): KeptSetting<boolean>;
	/** Whether the window has the pane at all, since nothing may fold one the user
	 *  cannot see. */
	drawn(): boolean;
}

class KeptPane implements SidePane {
	constructor(private readonly settings: KeptPaneSettings) {}

	get width(): number {
		return this.settings.width.value;
	}

	get collapsed(): boolean {
		return this.settings.collapsed().value;
	}

	resize(width: number): void {
		this.settings.width.choose(width);
	}

	keepWidth(): void {
		this.settings.width.keep();
	}

	collapse(collapsed: boolean): void {
		if (!this.settings.drawn()) return;

		const setting = this.settings.collapsed();
		setting.choose(collapsed);
		setting.keep();
	}
}

/** One value of the layout, read as the window opens and kept for the next launch.
 *  Every one that fails says the same, so a store that fails them all shows one toast. */
class KeptSetting<T> {
	readonly #shown: LoadedPreference<T>;

	constructor(
		initial: T,
		private readonly saved: Preference<T>,
	) {
		this.#shown = new LoadedPreference(initial);
	}

	get value(): T {
		return this.#shown.value;
	}

	load(): void {
		this.#shown.load(this.saved.read, () =>
			showToast("Could not load the side pane layout", "error"),
		);
	}

	choose(value: T): void {
		this.#shown.choose(value);
	}

	keep(): void {
		void this.saved
			.save(this.value)
			.catch(() => showToast("Could not save the side pane layout", "error"));
	}
}
