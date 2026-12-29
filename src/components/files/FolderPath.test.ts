import { screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import { showFolderPathWithRoom } from "../../__tests__/helpers/files/shown-folder-path.js";
import { droppedFolders } from "../../__tests__/helpers/files/shown-path-label.js";
import { textOf } from "../../__tests__/helpers/shown-text.js";
import { stubTextWidth } from "../../__tests__/helpers/text-canvas.js";
import FolderPath from "./FolderPath.svelte";

const PATH = "~/work/clients/atlas";

describe(FolderPath, () => {
	it("shows the whole path while it fits", () => {
		showFolderPathWithRoom(stubTextWidth(PATH), { path: PATH });

		expect(droppedFolders()).toEqual([]);
		expect(screen.getByText(PATH)).toBeInTheDocument();
	});

	it("leaves out whole folders from the start of one that does not fit", () => {
		showFolderPathWithRoom(stubTextWidth(PATH) - 1, { path: PATH });

		expect(droppedFolders()).toEqual(["~/work/"]);
		expect(screen.getByText("clients/atlas")).toBeInTheDocument();
	});

	it("keeps the last folder whatever the room", () => {
		showFolderPathWithRoom(1, { path: PATH });

		expect(droppedFolders()).toEqual(["~/work/clients/"]);
		expect(screen.getByText("atlas")).toBeInTheDocument();
	});

	it("keeps the letters a search matched in their place", () => {
		showFolderPathWithRoom(stubTextWidth("…/clients/atlas"), {
			path: PATH,
			matchedPositions: [2, 7, 15],
		});

		expect(screen.getAllByRole("mark").map(textOf)).toEqual(["c", "a"]);
	});
});
