const COMMENT = /<!--[\s\S]*?-->|\/\*[\s\S]*?\*\/|(?<!:)\/\/.*/g;
const NAME = /[A-Za-z_$][\w$]*/g;
const EXPORTED =
	/^\s*export (?:default )?(?:abstract |async )?(?:interface|type|const|let|enum|class|function\*?) ([A-Za-z_$][\w$]*)/gm;

/** What each of `sources`, keyed by path, exports although no other one names
 *  it. */
export function needlessExports(
	sources: ReadonlyMap<string, string>,
): string[] {
	const code = Array.from(sources).map(([path, source]) => ({
		path,
		code: source.replace(COMMENT, ""),
	}));
	const filesNaming = countFilesByName(code.map((file) => file.code));

	return code.flatMap((file) =>
		Array.from(file.code.matchAll(EXPORTED))
			.filter(([, name]) => filesNaming.get(name) === 1)
			.map(([, name]) => `${file.path} exports ${name}`),
	);
}

function countFilesByName(files: readonly string[]): Map<string, number> {
	const counts = new Map<string, number>();
	for (const file of files) {
		for (const name of new Set(file.match(NAME))) {
			counts.set(name, (counts.get(name) ?? 0) + 1);
		}
	}

	return counts;
}
