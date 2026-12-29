import { describe, expect, it } from "vitest";
import { listedFile } from "../../__tests__/helpers/listed-file.js";
import { fileKey, pathKey } from "../files/file-status.js";
import { resolveDiffTarget } from "./diff-in-view.js";

describe(resolveDiffTarget, () => {
	it("keeps the remembered path when the new commit touches it", () => {
		const result = resolveDiffTarget(
			pathKey("b.ts"),
			[listedFile("a.ts"), listedFile("b.ts")],
			{ asTree: false },
		);

		expect(result).toEqual({ kind: "file", path: "b.ts" });
	});

	it("falls back to the first path in list order when the remembered path is absent", () => {
		const result = resolveDiffTarget(
			pathKey("missing.ts"),
			[listedFile("a.ts"), listedFile("b.ts")],
			{ asTree: false },
		);

		expect(result).toEqual({ kind: "file", path: "a.ts" });
	});

	it("falls back to the first path in tree order when tree view is enabled", () => {
		// Tree order sorts directories before files, so "src/a.ts" sorts ahead
		// of "b.ts" even though list order has "b.ts" first.
		const result = resolveDiffTarget(
			pathKey("missing.ts"),
			[listedFile("b.ts"), listedFile("src/a.ts")],
			{ asTree: true },
		);

		expect(result).toEqual({ kind: "file", path: "src/a.ts" });
	});

	it("sorts by the displayed directory when a filename contains invalid bytes", () => {
		const escaped = listedFile("d\\xc3\\xa9sert/\\xff", [
			...new TextEncoder().encode("désert/"),
			0xff,
		]);

		const result = resolveDiffTarget(
			null,
			[escaped, listedFile("dad/index.ts")],
			{ asTree: true },
		);

		expect(result).toEqual({ kind: "file", path: "dad/index.ts" });
	});

	it("keeps the byte identity of a remembered file with an escaped name", () => {
		const escaped = listedFile("\\xff", [0xff]);
		const literal = listedFile("\\xff");

		const result = resolveDiffTarget(fileKey(escaped), [literal, escaped], {
			asTree: true,
		});

		expect(result).toEqual({ kind: "file", path: fileKey(escaped) });
	});

	it("returns empty for a commit with no files", () => {
		const result = resolveDiffTarget(pathKey("b.ts"), [], { asTree: false });

		expect(result).toEqual({ kind: "empty" });
	});

	it("opens the first file when nothing is remembered yet", () => {
		const result = resolveDiffTarget(
			null,
			[listedFile("a.ts"), listedFile("b.ts")],
			{ asTree: false },
		);

		expect(result).toEqual({ kind: "file", path: "a.ts" });
	});
});
