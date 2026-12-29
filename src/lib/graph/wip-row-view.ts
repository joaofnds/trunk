import type { WipStats } from "./wip-badges.js";

export interface WipRowView {
	readonly summary: string;
	readonly summaryFocused: boolean;
	readonly stats: WipStats;
	show(): void;
	editSummary(): void;
}
