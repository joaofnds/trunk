import type { WipStats } from "./wip-badges.js";

export interface WipRowView {
	/** Empty until one is written. */
	readonly summary: string;
	readonly summaryFocused: boolean;
	readonly stats: WipStats;
	show(): void;
	editSummary(): void;
}
