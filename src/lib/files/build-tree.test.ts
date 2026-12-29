import { describe, expect, it } from "vitest";
import { makeFile } from "../../__tests__/helpers/factories.js";
import {
	matchedFile,
	namesOf,
	typesOf,
} from "../../__tests__/helpers/files/tree-nodes.js";
import type { DirectoryNode, FileNode } from "./build-tree.js";
import { buildTree, collectFilePaths, filesIn } from "./build-tree.js";
import { gitPathArgument } from "./file-status.js";
import { createPathFilter } from "./path-filter.js";

describe(buildTree, () => {
	describe("empty input", () => {
		it("returns empty array for empty input", () => {
			expect(buildTree([])).toEqual([]);
		});
	});

	describe("single file at root", () => {
		it("returns a single file node for root-level file", () => {
			const result = buildTree([makeFile("README.md")]);

			expect(result).toHaveLength(1);
			expect(result[0].type).toBe("file");
			expect(result[0].name).toBe("README.md");
			expect(result[0].path).toBe("README.md");
			expect((result[0] as FileNode).file.path).toBe("README.md");
		});
	});

	describe("single file in directory (no compression when single child is file)", () => {
		it("wraps file in directory node without compression", () => {
			const result = buildTree([makeFile("src/index.ts")]);

			expect(result).toHaveLength(1);
			expect(result[0].type).toBe("directory");
			expect(result[0].name).toBe("src");

			const dir = result[0] as DirectoryNode;
			expect(dir.children).toHaveLength(1);
			expect(dir.children[0].type).toBe("file");
			expect(dir.children[0].name).toBe("index.ts");
		});
	});

	it("keeps a directory reported by Git as a selectable leaf", () => {
		const file = makeFile("tools/vendor/");
		const [parent] = buildTree([file]);
		expect(parent).toMatchObject({
			type: "directory",
			path: "tools",
			children: [{ type: "file", name: "vendor/", path: file.path, file }],
		});
	});

	describe("path compression", () => {
		it("compresses single-child directory chains", () => {
			const result = buildTree([makeFile("src/lib/utils/helper.ts")]);

			expect(result).toHaveLength(1);
			expect(result[0].type).toBe("directory");
			expect(result[0].name).toBe("src/lib/utils");
			expect((result[0] as DirectoryNode).path).toBe("src/lib/utils");

			const dir = result[0] as DirectoryNode;
			expect(dir.children).toHaveLength(1);
			expect(dir.children[0].type).toBe("file");
			expect(dir.children[0].name).toBe("helper.ts");
		});

		it("compresses deeply nested chains", () => {
			const result = buildTree([makeFile("a/b/c/d/e/f.ts")]);
			expect(result).toHaveLength(1);
			expect(result[0].type).toBe("directory");
			expect(result[0].name).toBe("a/b/c/d/e");
		});

		it("stops compression when directory has multiple children", () => {
			const result = buildTree([
				makeFile("src/lib/a.ts"),
				makeFile("src/lib/b.ts"),
			]);

			expect(result).toHaveLength(1);
			expect(result[0].type).toBe("directory");
			expect(result[0].name).toBe("src/lib");

			const dir = result[0] as DirectoryNode;
			expect(dir.children).toHaveLength(2);
			expect(namesOf(dir.children)).toEqual(["a.ts", "b.ts"]);
		});

		it("stops compression at directory with mixed children", () => {
			const result = buildTree([
				makeFile("src/lib/utils/a.ts"),
				makeFile("src/lib/index.ts"),
			]);

			expect(result).toHaveLength(1);
			expect(result[0].name).toBe("src/lib");

			const dir = result[0] as DirectoryNode;
			expect(dir.children).toHaveLength(2);
			expect(typesOf(dir.children)).toEqual(["directory", "file"]);
			expect(dir.children[0].name).toBe("utils");
			expect(dir.children[1].name).toBe("index.ts");
		});
	});

	describe("sorting", () => {
		it("sorts directories before files", () => {
			const result = buildTree([makeFile("zebra.ts"), makeFile("src/app.ts")]);

			expect(result[0].type).toBe("directory");
			expect(result[0].name).toBe("src");
			expect(result[1].type).toBe("file");
			expect(result[1].name).toBe("zebra.ts");
		});

		it("sorts alphabetically case-insensitive within type", () => {
			const result = buildTree([
				makeFile("Banana.ts"),
				makeFile("apple.ts"),
				makeFile("cherry.ts"),
			]);
			expect(namesOf(result)).toEqual(["apple.ts", "Banana.ts", "cherry.ts"]);
		});

		it("sorts directories alphabetically case-insensitive", () => {
			const result = buildTree([makeFile("Zoo/a.ts"), makeFile("alpha/b.ts")]);
			expect(namesOf(result)).toEqual(["alpha", "Zoo"]);
		});

		it("sorts recursively at all levels", () => {
			const result = buildTree([
				makeFile("src/zebra.ts"),
				makeFile("src/utils/helper.ts"),
				makeFile("src/apple.ts"),
			]);
			const src = result[0] as DirectoryNode;

			expect(typesOf(src.children)).toEqual(["directory", "file", "file"]);
			expect(src.children[1].name).toBe("apple.ts");
			expect(src.children[2].name).toBe("zebra.ts");
		});
	});

	describe("directory path field", () => {
		it("directory nodes carry full relative path for compressed dirs", () => {
			const result = buildTree([makeFile("src/lib/file.ts")]);
			const dir = result[0] as DirectoryNode;
			expect(dir.name).toBe("src/lib");
			expect(dir.path).toBe("src/lib");
		});

		it("root-level directory has its name as path", () => {
			const result = buildTree([makeFile("docs/readme.md")]);
			const dir = result[0] as DirectoryNode;
			expect(dir.path).toBe("docs");
		});
	});

	describe("file node carries FileStatus", () => {
		it("file node carries original FileStatus", () => {
			const file = makeFile("test.txt", "New");
			const result = buildTree([file]);

			expect(result).toHaveLength(1);

			const node = result[0] as FileNode;
			expect(node.type).toBe("file");
			expect(node.file).toBe(file);
			expect(node.file.status).toBe("New");
		});
	});

	describe("multiple files same directory", () => {
		it("groups files under shared directory", () => {
			const result = buildTree([
				makeFile("src/c.ts"),
				makeFile("src/a.ts"),
				makeFile("src/b.ts"),
			]);

			expect(result).toHaveLength(1);
			expect(result[0].name).toBe("src");

			const dir = result[0] as DirectoryNode;
			expect(dir.children).toHaveLength(3);
			expect(namesOf(dir.children)).toEqual(["a.ts", "b.ts", "c.ts"]);
		});
	});

	describe("mixed depths", () => {
		it("handles files at root and nested simultaneously", () => {
			const result = buildTree([
				makeFile("README.md"),
				makeFile("src/lib/utils.ts"),
				makeFile("package.json"),
			]);

			expect(typesOf(result)).toEqual(["directory", "file", "file"]);
			expect(result[0].name).toBe("src/lib");
			expect(result[1].name).toBe("package.json");
			expect(result[2].name).toBe("README.md");
		});
	});

	describe("edge cases", () => {
		it("handles unicode filenames", () => {
			const result = buildTree([
				makeFile("docs/日本語.md"),
				makeFile("docs/résumé.txt"),
			]);

			expect(result).toHaveLength(1);

			const dir = result[0] as DirectoryNode;
			expect(dir.children).toHaveLength(2);

			const names = namesOf(dir.children);
			expect(names).toContain("日本語.md");
			expect(names).toContain("résumé.txt");
		});

		it("handles single-segment paths (root files only)", () => {
			const result = buildTree([makeFile("b.ts"), makeFile("a.ts")]);
			expect(result).toHaveLength(2);
			expect(typesOf(result)).toEqual(["file", "file"]);
			expect(namesOf(result)).toEqual(["a.ts", "b.ts"]);
		});

		it("preserves different file statuses", () => {
			const result = buildTree([
				makeFile("a.ts", "New"),
				makeFile("b.ts", "Modified"),
				makeFile("c.ts", "Deleted"),
			]);

			expect(result).toHaveLength(3);
			expect((result[0] as FileNode).file.status).toBe("New");
			expect((result[1] as FileNode).file.status).toBe("Modified");
			expect((result[2] as FileNode).file.status).toBe("Deleted");
		});
	});
});

describe("tree of ranked file matches", () => {
	it("groups siblings by their best descendant and combines hits on a compressed path", () => {
		const files = [
			matchedFile("scripts/drive/native.ts", [0, 7, 8, 14]),
			matchedFile("README.md", [0]),
			matchedFile("app/source.ts", [0]),
			matchedFile("scripts/drive/test.ts", [5, 9]),
		];
		const tree = buildTree(files);

		expect(namesOf(tree)).toEqual(["scripts/drive", "README.md", "app"]);
		expect(tree[0]).toMatchObject({ positions: [0, 5, 7, 8, 9] });
		expect(collectFilePaths(tree)).toEqual([
			files[0].path,
			files[3].path,
			files[1].path,
			files[2].path,
		]);
	});

	it("projects a former name's matches onto a shared directory label", () => {
		const renamed = {
			...matchedFile("docs/new.md", []),
			old_path: "docs/old.md",
			match: { path: [], oldPath: [1, 6] },
		};
		expect(buildTree([renamed])[0]).toMatchObject({
			name: "docs",
			positions: [1],
		});
	});

	it("shows a matching separator at the boundary between tree rows", () => {
		expect(buildTree([matchedFile("src/lib/a.ts", [7])])[0]).toMatchObject({
			name: "src/lib/",
			path: "src/lib",
			positions: [7],
		});
	});

	it("keeps byte-path identity and offsets highlights in a decoded directory", () => {
		const file = {
			...makeFile("caf\\xc3\\xa9s/\\xff"),
			path_bytes: [99, 97, 102, 195, 169, 115, 47, 255],
		};
		const filter = createPathFilter([file]);
		const tree = buildTree(filter("és"));
		expect(filter("xc3")).toEqual([]);
		expect(tree[0]).toMatchObject({ name: "cafés", positions: [3, 4] });
		expect(collectFilePaths(tree).map(gitPathArgument)).toEqual([
			file.path_bytes,
		]);

		const astral = {
			...makeFile("\\xf0\\x9f\\x9a\\x80/\\xff"),
			path_bytes: [240, 159, 154, 128, 47, 255],
		};
		expect(buildTree(createPathFilter([astral])("🚀"))[0]).toMatchObject({
			name: "🚀",
			positions: [0, 1],
		});
	});
});

describe(filesIn, () => {
	it("gives the files of every folder, however deep", () => {
		const tree = buildTree([
			makeFile("src/lib/utils/a.ts"),
			makeFile("src/lib/utils/b.ts"),
			makeFile("src/index.ts"),
			makeFile("README.md"),
		]);

		expect(filesIn(tree).map(({ path }) => path)).toEqual([
			"src/lib/utils/a.ts",
			"src/lib/utils/b.ts",
			"src/index.ts",
			"README.md",
		]);
	});
});

describe(collectFilePaths, () => {
	it("returns empty array for empty input", () => {
		expect(collectFilePaths([])).toEqual([]);
	});

	it("collects all file paths from tree with mixed dir/file at root", () => {
		const tree = buildTree([
			makeFile("src/a.ts"),
			makeFile("README.md"),
			makeFile("package.json"),
		]);
		const paths = collectFilePaths(tree);

		expect(paths).toHaveLength(3);
		expect(paths).toContain("src/a.ts");
		expect(paths).toContain("README.md");
		expect(paths).toContain("package.json");
	});
});
