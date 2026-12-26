import { itemAt } from "../item-at.js";

/** Parsed conventional-commit summary. `prefix` is null when the summary does
 *  not start with a `type(scope)?!?:` header, in which case `rest` is the whole
 *  summary unchanged. */
interface ParsedSummary {
	readonly prefix: string | null;
	readonly scope: string | null;
	readonly bang: string | null;
	readonly rest: string;
}

const CONVENTIONAL = /^(\w+)(\([^)]+\))?(!?):\s*(.*)$/;

export function parseSummary(summary: string): ParsedSummary {
	const m = summary.match(CONVENTIONAL);
	if (!m) return { prefix: null, scope: null, bang: null, rest: summary };

	const [, prefix = "", scope = "", bang = "", rest = ""] = m;
	return { prefix, scope, bang, rest };
}

// Lane hues kept clear of the semantic tokens (green/amber/red/blue) so a
// neutral prefix never reads as feat/fix/revert/docs.
const NEUTRAL_LANES = [
	"var(--lane-3)",
	"var(--lane-2)",
	"var(--lane-5)",
	"var(--lane-1)",
	"var(--lane-6)",
];

const PREFIX_TONE: ReadonlyMap<string, string> = new Map([
	["feat", "var(--color-success)"],
	["perf", "var(--color-success)"],
	["fix", "var(--color-warning)"],
	["revert", "var(--color-danger)"],
	["docs", "var(--color-info)"],
	["refactor", "var(--lane-3)"],
	["refine", "var(--lane-2)"],
	["test", "var(--lane-5)"],
	["style", "var(--lane-6)"],
	["chore", "var(--lane-1)"],
	["build", "var(--lane-1)"],
	["ci", "var(--lane-1)"],
]);

function neutralLaneFor(prefix: string): string {
	let hash = 0;
	for (let i = 0; i < prefix.length; i++) {
		hash = (hash * 31 + prefix.charCodeAt(i)) | 0;
	}
	return itemAt(NEUTRAL_LANES, Math.abs(hash) % NEUTRAL_LANES.length);
}

export function prefixToneVar(prefix: string): string {
	return PREFIX_TONE.get(prefix) ?? neutralLaneFor(prefix);
}
