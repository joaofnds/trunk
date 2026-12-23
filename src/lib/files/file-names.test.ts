import { describe, expect, it } from "vitest";
import { distinctFileNames } from "./file-names.js";

describe("distinctFileNames", () => {
	it("names each file by its base name", () => {
		expect(distinctFileNames(["src/retry.ts", "docs/retry.md"])).toEqual([
			{ name: "retry.ts", directory: "" },
			{ name: "retry.md", directory: "" },
		]);
	});

	it("tells files with one base name apart by their directory", () => {
		expect(distinctFileNames(["src/index.ts", "test/index.ts"])).toEqual([
			{ name: "index.ts", directory: "src" },
			{ name: "index.ts", directory: "test" },
		]);
	});

	it("reaches up as many directories as it takes", () => {
		expect(
			distinctFileNames(["app/ui/index.ts", "lib/ui/index.ts", "README.md"]),
		).toEqual([
			{ name: "index.ts", directory: "app/ui" },
			{ name: "index.ts", directory: "lib/ui" },
			{ name: "README.md", directory: "" },
		]);
	});

	it("leaves a file at the top level with no directory", () => {
		expect(distinctFileNames(["index.ts", "src/index.ts"])).toEqual([
			{ name: "index.ts", directory: "" },
			{ name: "index.ts", directory: "src" },
		]);
	});

	it("names a path whose bytes are escaped as the user reads it", () => {
		const key = `src/caf\\303\\251.ts\0${JSON.stringify([99, 97, 102])}`;

		expect(distinctFileNames([key])).toEqual([
			{ name: "caf\\303\\251.ts", directory: "" },
		]);
	});
});
