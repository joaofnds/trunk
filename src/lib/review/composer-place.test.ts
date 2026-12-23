import { describe, expect, it } from "vitest";
import { PATH } from "../../__tests__/helpers/changed-file.js";
import {
	binaryFile,
	otherFile,
	twoHunks,
} from "../../__tests__/helpers/diff-row-fixture.js";
import { type ComposerPlace, diffHoldsComposer } from "./composer-place.js";

const NONE_COLLAPSED = new Set<string>();

const onLines: ComposerPlace = {
	path: PATH,
	side: "New",
	startLine: 1,
	endLine: 2,
	wholeFile: false,
};
const onTheFile: ComposerPlace = { ...onLines, wholeFile: true };

describe("diffHoldsComposer", () => {
	it.each([
		{ about: "a line it shows", place: onLines },
		{ about: "a file it shows", place: onTheFile },
	])("holds a composer about $about", ({ place }) => {
		expect(diffHoldsComposer([twoHunks], place, NONE_COLLAPSED)).toBe(true);
	});

	it("does not hold a composer about a line it leaves out", () => {
		const place = { ...onLines, startLine: 5, endLine: 5 };

		expect(diffHoldsComposer([twoHunks], place, NONE_COLLAPSED)).toBe(false);
	});

	it("does not hold a composer about another file", () => {
		expect(diffHoldsComposer([otherFile], onTheFile, NONE_COLLAPSED)).toBe(
			false,
		);
	});

	it("does not hold a composer about a binary file", () => {
		const binary = binaryFile();
		const place = { ...onTheFile, path: binary.path };

		expect(diffHoldsComposer([binary], place, NONE_COLLAPSED)).toBe(false);
	});

	it("does not hold a composer while its file is collapsed", () => {
		expect(diffHoldsComposer([twoHunks], onTheFile, new Set([PATH]))).toBe(
			false,
		);
	});
});
