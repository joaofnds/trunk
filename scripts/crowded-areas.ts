import { commentsIn } from "./source-text.js";

/** The sections clippy asks of a function that can fail or panic, which end its
 *  doc comment. */
const REQUIRED_SECTIONS =
	/^\s*\/\/\/ # (?:Errors|Panics|Safety)\n(?:\s*\/\/\/.*\n)*/gm;

/** The areas that hold more lines of comment in a thousand lines than `limits`
 *  allows them. A folder inside another is an area of its own. */
export function crowdedAreas(
	sources: ReadonlyMap<string, string>,
	limits: Readonly<Record<string, number>>,
): string[] {
	const areas = Object.keys(limits).sort((a, b) => b.length - a.length);
	const lines = new Map<string, number>();
	const comments = new Map<string, number>();
	for (const [path, source] of sources) {
		const area = areas.find((folder) => path.startsWith(`${folder}/`));
		if (area === undefined) continue;

		add(lines, { area, count: source.split("\n").length });
		add(comments, { area, count: commentLinesOf(source) });
	}

	return Array.from(lines).flatMap(([area, total]) => {
		const share = ((comments.get(area) ?? 0) * 1000) / total;
		const limit = limits[area] ?? 0;

		return share > limit
			? [`${area} holds ${share.toFixed(1)} in a thousand, over its ${limit}`]
			: [];
	});
}

function add(
	totals: Map<string, number>,
	{ area, count }: { readonly area: string; readonly count: number },
): void {
	totals.set(area, (totals.get(area) ?? 0) + count);
}

function commentLinesOf(source: string): number {
	return commentsIn(source.replace(REQUIRED_SECTIONS, "\n"))
		.flatMap((comment) => comment.split("\n"))
		.filter((line) => /\w/.test(line)).length;
}
