import type { WipStats } from "./wip-badges.js";

/** What the WIP row shows, and what a press on it asks for. */
export interface WipRowView {
	/** The summary drafted for the next commit, empty until one is written. */
	readonly summary: string;
	readonly summaryFocused: boolean;
	readonly stats: WipStats;
	show(): void;
	editSummary(): void;
}
