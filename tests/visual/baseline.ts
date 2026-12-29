import {
	existsSync,
	mkdirSync,
	readFileSync,
	rmSync,
	writeFileSync,
} from "node:fs";
import { join } from "node:path";
import { isAccepted } from "./accepted-baselines.js";

const BASELINES = join(import.meta.dirname, "baselines");
const DIFFERENCES = join(import.meta.dirname, "differences");

/** Set only by `scripts/catalog-accept.sh` and `scripts/visual-accept.sh`. */
const accepting = process.env.TRUNK_ACCEPT_VISUAL_BASELINES;

const ACCEPT_HINT =
	'Accept the catalog\'s baseline with `just catalog-accept "<reason>"` when the user ' +
	"directed the change that moved it and the new picture, its .capture.png enlarged, is " +
	"drawn right. Accept any other only at the user's explicit " +
	'direction, with `just visual-accept "<reason>"`. Both record the reason in ' +
	"docs/visual-baseline-changelog.md. Never set TRUNK_ACCEPT_VISUAL_BASELINES by hand " +
	"(docs/visual-regression.md).";

export interface Difference {
	readonly pixels: number;
	readonly image: Buffer;
}

type Differ = (baseline: Buffer, capture: Buffer) => Promise<Difference>;

export async function mismatch(
	name: string,
	capture: Buffer,
	differ: Differ,
): Promise<string | null> {
	const path = join(BASELINES, `${name}.png`);

	if (!existsSync(path)) {
		if (isAccepted(name, { accepting })) return accept(path, capture);

		record(name, "capture", capture);
		return `${name} has no baseline. Look at ${join(DIFFERENCES, `${name}.capture.png`)}. ${ACCEPT_HINT}`;
	}

	const baseline = readFileSync(path);
	if (baseline.equals(capture)) return null;

	const difference = await differ(baseline, capture);
	// Rewriting a baseline that draws the same pixels would list it as changed.
	if (difference.pixels === 0) return null;

	if (isAccepted(name, { accepting })) return accept(path, capture);

	record(name, "capture", capture);
	record(name, "difference", difference.image);

	return `${name}: ${difference.pixels} pixels differ from the baseline. Look at ${join(DIFFERENCES, `${name}.difference.png`)}. A difference is a suspected defect. ${ACCEPT_HINT}`;
}

export function clearDifferences(): void {
	rmSync(DIFFERENCES, { recursive: true, force: true });
}

function accept(path: string, capture: Buffer): null {
	mkdirSync(BASELINES, { recursive: true });
	writeFileSync(path, capture);

	return null;
}

function record(name: string, kind: string, image: Buffer): void {
	mkdirSync(DIFFERENCES, { recursive: true });
	writeFileSync(join(DIFFERENCES, `${name}.${kind}.png`), image);
}
