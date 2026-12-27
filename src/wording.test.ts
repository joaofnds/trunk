import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { repositoryFiles } from "../scripts/repository-files.js";
import {
	sentenceCasedLabels,
	titleCasedTooltips,
} from "./__tests__/helpers/markup-guards/action-wording.js";
import {
	oddRustWordings,
	oddWordings,
} from "./__tests__/helpers/markup-guards/odd-wording.js";
import {
	components,
	sourceOf,
	sources,
} from "./__tests__/helpers/markup-guards/source-files.js";

const backend = repositoryFiles().filter((file) =>
	/^src-tauri\/(?:git\/|tui\/)?src\/(?!.*\btest).*\.rs$/.test(file),
);
const written = sources.filter((file) => !file.endsWith(".css"));

describe("wording", () => {
	it.each(written)(
		"%s sets every button, menu entry and dialog title in title case (docs/design-system.md, Wording)",
		(file) => {
			const source = sourceOf(file);

			expect(sentenceCasedLabels(file, { source })).toEqual([]);
		},
	);

	it.each(written)(
		"%s says Could not, Retry and … (docs/design-system.md, Wording)",
		(file) => {
			const source = sourceOf(file);

			expect(oddWordings(file, { source })).toEqual([]);
		},
	);

	it.each(components)(
		"%s words every tooltip as a sentence (docs/design-system.md, Wording)",
		(file) => {
			expect(titleCasedTooltips(sourceOf(file))).toEqual([]);
		},
	);

	it("is the same in what the backend says (docs/design-system.md, Wording)", () => {
		const odd = backend.flatMap((file) =>
			oddRustWordings(readFileSync(file, "utf8")).map(
				(wording) => `${file}: ${wording}`,
			),
		);

		expect(odd).toEqual([]);
	});
});
