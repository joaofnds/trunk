import { describe, expect, it } from "vitest";
import { currentDocuments, missingFilesNamedIn } from "./document-paths.js";

describe("a document kept current", () => {
	it.each(currentDocuments())("%s names only files that exist", (document) => {
		expect(missingFilesNamedIn(document)).toEqual([]);
	});
});
