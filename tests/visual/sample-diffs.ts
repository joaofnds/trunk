import type { RepoSpec } from "../app/harness/host-client.js";

export const FILE = "src/sample.ts";
export const BEFORE =
	"const start = 1;\nconst previous = 2;\n\nconst finish = 3;\n";
export const AFTER = BEFORE.replace("previous", "current");
export const EDITED: RepoSpec = {
	steps: [
		{ step: "file", path: FILE, content: BEFORE },
		{ step: "commit", message: "base" },
		{ step: "file", path: FILE, content: AFTER },
	],
};

/** The added lines but the first start with a space, whose background shows no
 *  ink. The first keeps an excerpt from taking the others' indent off. */
export const NESTED: RepoSpec = {
	steps: [
		{ step: "file", path: FILE, content: "start();\n" },
		{ step: "commit", message: "base" },
		{
			step: "file",
			path: FILE,
			content: "start();\nopen();\n    first();\n    second();\n    third();\n",
		},
	],
};

export const NUMBERED = "src/numbered.ts";
const numbered = (middle: string) =>
	[
		"const one = 1;",
		"const two = 2;",
		"const three = 3;",
		"const four = 4;",
		"const five = 5;",
		"describe(Sweep, () => {",
		"    let app: App;",
		middle,
		"    beforeEach(() => {",
		"        app = new App();",
		"    });",
		"});",
		"",
	].join("\n");

export const CROSSES_TEN: RepoSpec = {
	steps: [
		{ step: "file", path: NUMBERED, content: numbered("") },
		{ step: "commit", message: "base" },
		{ step: "file", path: NUMBERED, content: numbered("    let other: App;") },
	],
};
