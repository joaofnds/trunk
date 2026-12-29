import { itemAt } from "./item-at.js";
import { partitionPoint } from "./partition-point.js";

export interface FoundMatches<Match> {
	readonly length: number;
	at(index: number): Match | undefined;
}

export interface MatchRange {
	readonly start: number;
	readonly end: number;
}

interface MatchCheckpoint<Location> {
	readonly location: Location;
	readonly content: string;
	readonly index: number;
	readonly offset: number;
}

// Bound backward seeks within a single line or message containing many hits.
const MATCHES_PER_CHECKPOINT = 256;

export function findLiteralMatches<Location extends object>(
	query: string,
	visit: (collect: (content: string, location: Location) => void) => void,
): FoundMatches<Location & MatchRange> {
	if (!query) return [];

	const pattern = new RegExp(
		query.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"),
		"giu",
	);
	const checkpoints: MatchCheckpoint<Location>[] = [];
	let length = 0;

	visit((content, location) => {
		for (let hit = pattern.exec(content); hit; hit = pattern.exec(content)) {
			checkpoints.push({ location, content, index: length, offset: hit.index });
			length++;
			for (let index = 1; index < MATCHES_PER_CHECKPOINT; index++) {
				if (!pattern.test(content)) return;

				length++;
			}
		}
	});

	return {
		length,
		at(index) {
			if (!Number.isInteger(index) || index < 0 || index >= length) {
				return undefined;
			}

			const passed = partitionPoint(
				checkpoints,
				(checkpoint) => checkpoint.index <= index,
			);
			const nearest = itemAt(checkpoints, passed - 1);
			const content = nearest.content;
			pattern.lastIndex = nearest.offset;
			for (let at = nearest.index; at < index; at++) pattern.test(content);

			const found = pattern.exec(content);

			return found
				? { ...nearest.location, start: found.index, end: pattern.lastIndex }
				: undefined;
		},
	};
}
