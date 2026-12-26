import { basename, dirname } from "node:path/posix";
import type { FileImport } from "./folder-rings.js";

const HELPERS = "src/__tests__/helpers";
const FEATURE_FILE = /^src\/(?:lib|components|__tests__\/helpers)\/([^/]+)\//;
const APP_TEST = /^src\/[^/]+\.test\.ts$/;

/** Each test helper that lies beside the shared ones though one feature alone reads
 *  it, with that feature. */
export function helpersOfOneFeature(imports: readonly FileImport[]): string[] {
	const shared = imports.filter(
		({ imported }) => dirname(imported) === HELPERS,
	);

	return Array.from(Map.groupBy(shared, ({ imported }) => imported))
		.map(([file, reads]) => ({
			file: basename(file).replace(/\.js$/, ".ts"),
			features: new Set(reads.map(({ importer }) => featureReading(importer))),
		}))
		.filter(({ features }) => features.size === 1 && !features.has(null))
		.map(
			({ file, features }) =>
				`${file} belongs to ${Array.from(features).join()}`,
		)
		.toSorted();
}

function featureReading(importer: string): string | null {
	if (APP_TEST.test(importer)) return "app";

	return FEATURE_FILE.exec(importer)?.[1] ?? null;
}
