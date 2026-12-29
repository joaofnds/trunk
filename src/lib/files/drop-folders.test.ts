import { describe, expect, it } from "vitest";
import { sevenPerCharacter } from "../../__tests__/helpers/text-canvas.js";
import { dropFolders } from "./drop-folders.js";

describe(dropFolders, () => {
	it.each([
		{
			outcome: "keeps a path whole while it fits",
			path: "src/lib/ui",
			room: 70,
			shown: { dropped: "", kept: "src/lib/ui" },
		},
		{
			outcome: "drops the first folder of a path one letter too long",
			path: "src/lib/ui",
			room: 69,
			shown: { dropped: "src/", kept: "lib/ui" },
		},
		{
			outcome: "drops as many folders as it takes",
			path: "src/lib/ui",
			room: 55,
			shown: { dropped: "src/lib/", kept: "ui" },
		},
		{
			outcome: "keeps the last folder where even that has no room",
			path: "src/lib/ui",
			room: 7,
			shown: { dropped: "src/lib/", kept: "ui" },
		},
		{
			outcome: "keeps the last folder of a path that ends in a slash",
			path: "src/lib/",
			room: 7,
			shown: { dropped: "src/", kept: "lib/" },
		},
		{
			outcome: "keeps an empty path",
			path: "",
			room: 0,
			shown: { dropped: "", kept: "" },
		},
	])("$outcome", ({ path, room, shown }) => {
		const unmarked = { text: path, matchedPositions: [] };

		expect(dropFolders([unmarked], room, sevenPerCharacter)).toEqual([
			{ ...shown, matchedPositions: [] },
		]);
	});

	it("takes from the widest path first where two share the room", () => {
		const shown = dropFolders(
			[
				{ text: "src/components/files", matchedPositions: [4] },
				{ text: "src/lib", matchedPositions: [] },
			],
			7 * "…/components/filessrc/lib".length,
			sevenPerCharacter,
		);

		expect(shown).toEqual([
			{ dropped: "src/", kept: "components/files", matchedPositions: [4] },
			{ dropped: "", kept: "src/lib", matchedPositions: [] },
		]);
	});

	it("goes on with the narrower path once the widest is down to its last folder", () => {
		const shown = dropFolders(
			[
				{ text: "src/components", matchedPositions: [] },
				{ text: "a/b", matchedPositions: [] },
			],
			7,
			sevenPerCharacter,
		);

		expect(shown).toEqual([
			{ dropped: "src/", kept: "components", matchedPositions: [] },
			{ dropped: "a/", kept: "b", matchedPositions: [] },
		]);
	});
});
