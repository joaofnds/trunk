import type {
	ComparedCommits,
	ComparePair,
} from "../../../lib/graph/compare-select.js";

export function comparePair({
	baseOid,
	targetOid,
}: ComparedCommits): ComparePair {
	return { baseOid, targetOid, picked: [baseOid, targetOid] };
}
