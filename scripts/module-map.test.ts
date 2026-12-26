import { describe, expect, it } from "vitest";
import { foldersOf, listedUnder } from "./module-map.js";
import { repositoryFiles } from "./repository-files.js";

const FILES = repositoryFiles();

describe("the map of the code", () => {
	it("lists every crate", () => {
		const crates = FILES.filter((file) =>
			/^src-tauri\/(?:[\w-]+\/)?Cargo\.toml$/.test(file),
		).map((file) => file.replace(/\/Cargo\.toml$/, ""));

		expect(listedUnder("The crates")).toEqual(crates.toSorted());
	});

	it("lists every folder of the application that holds more than tests", () => {
		const code = FILES.filter((file) => !/\/tests(?:\.rs$|\/)/.test(file));

		expect(listedUnder("The application")).toEqual(
			foldersOf(code, "src-tauri/src/"),
		);
	});

	it("lists every feature of the window", () => {
		const code = FILES.filter((file) => !file.includes("/__tests__/"));
		const features = [
			...foldersOf(code, "src/components/"),
			...foldersOf(code, "src/lib/"),
		];

		expect(listedUnder("The window")).toEqual(
			Array.from(new Set(features)).toSorted(),
		);
	});
});
