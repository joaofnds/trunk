import type { WipStats } from "../../lib/graph/wip-badges.js";
import type { WipRowView } from "../../lib/graph/wip-row-view.js";
import { NOTHING_CHANGED } from "./wip-stats.js";

interface ShownWip {
	readonly summary?: string;
	readonly summaryFocused?: boolean;
	readonly stats?: WipStats;
}

export class FakeWipRow implements WipRowView {
	summary = $state("");
	summaryFocused = $state(false);
	stats = $state.raw(NOTHING_CHANGED);
	readonly asked: string[] = [];

	constructor({
		summary = "",
		summaryFocused = false,
		stats = NOTHING_CHANGED,
	}: ShownWip = {}) {
		this.summary = summary;
		this.summaryFocused = summaryFocused;
		this.stats = stats;
	}

	show(): void {
		this.asked.push("show the changes");
	}

	editSummary(): void {
		this.asked.push("edit the draft");
	}
}
