import { onMount } from "svelte";
import { LoadedPreference } from "../settings/loaded-preference.svelte.js";
import {
	detailPaneCollapsedPreference,
	detailPaneWidthPreference,
	reviewSidebarCollapsedPreference,
	sidebarCollapsedPreference,
	sidebarWidthPreference,
} from "./pane-preferences.js";
import type { SidePane } from "./pane-sizing.js";
import type { WindowPanes } from "./side-panes.svelte.js";

/** What a message calls every one of them, so a store that fails them all shows
 *  one toast. */
const SETTING = "the side pane layout";

interface PaneLayoutView {
	reviewing(): boolean;
}

export class PaneLayout implements WindowPanes {
	readonly sidebar: SidePane;
	readonly detailPane: SidePane;

	constructor(view: PaneLayoutView) {
		const sidebarWidth = new LoadedPreference(sidebarWidthPreference, SETTING);
		const sidebarCollapsed = new LoadedPreference(
			sidebarCollapsedPreference,
			SETTING,
		);
		const reviewSidebarCollapsed = new LoadedPreference(
			reviewSidebarCollapsedPreference,
			SETTING,
		);
		const detailPaneWidth = new LoadedPreference(
			detailPaneWidthPreference,
			SETTING,
		);
		const detailPaneCollapsed = new LoadedPreference(
			detailPaneCollapsedPreference,
			SETTING,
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
			void sidebarWidth.load();
			void detailPaneWidth.load();
			void sidebarCollapsed.load();
			void detailPaneCollapsed.load();
			void reviewSidebarCollapsed.load();
		});
	}

	toggleSidebar(): void {
		this.sidebar.setCollapsed(!this.sidebar.collapsed);
	}

	toggleDetailPane(): void {
		this.detailPane.setCollapsed(!this.detailPane.collapsed);
	}
}

interface KeptPaneSettings {
	readonly width: LoadedPreference<number>;
	collapsed(): LoadedPreference<boolean>;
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
		this.settings.width.changeWithoutSaving(() => width);
	}

	keepWidth(): void {
		void this.settings.width.save();
	}

	setCollapsed(collapsed: boolean): void {
		if (!this.settings.drawn()) return;

		this.settings.collapsed().choose(collapsed);
	}
}
