import type {
	ComparedCommits,
	ComparePair,
} from "../../lib/graph/compare-select.js";

/** The comparison two picks make, the base first. */
export function comparePair({
	baseOid,
	targetOid,
}: ComparedCommits): ComparePair {
	return { baseOid, targetOid, picked: [baseOid, targetOid] };
}
