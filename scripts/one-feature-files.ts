import { dirname } from "node:path/posix";
import type { FileImport } from "./folder-rings.js";
import { featureOf, NO_FEATURE } from "./frontend-sources.js";

/** Each file at the root of `lib` or `components` that one feature alone reads, with
 *  that feature. */
export function filesOfOneFeature(imports: readonly FileImport[]): string[] {
	const atARoot = imports.filter(({ imported }) =>
		["lib", "components"].includes(dirname(imported)),
	);

	return Array.from(Map.groupBy(atARoot, ({ imported }) => imported))
		.map(([file, reads]) => ({ file, features: featuresReading(reads) }))
		.filter(
			({ features }) => features.length === 1 && !features.includes(NO_FEATURE),
		)
		.map(
			({ file, features }) =>
				`${file.replace(/\.js$/, ".ts")} belongs to ${features.join()}`,
		)
		.toSorted();
}

function featuresReading(reads: readonly FileImport[]): string[] {
	return Array.from(new Set(reads.map(({ importer }) => featureOf(importer))));
}
