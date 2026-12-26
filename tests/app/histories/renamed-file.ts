import type { RepoSpec } from "../harness/host-client.js";

export const ADDED = Array.from(
	{ length: 20 },
	(_, at) => `export const value${at + 1} = ${at + 1};`,
);

export const EDITED = "export const value7 = 7 + offset;";

export const MOVED = ADDED.map((line) =>
	line === "export const value7 = 7;" ? EDITED : line,
);

export const LAST = "export const value20 = 20 * scale;";

export const NEWEST = [...MOVED.slice(0, -1), LAST];

export const RENAMED_WITH_ONE_EDIT: RepoSpec = {
	steps: [
		{ step: "file", path: "src/util.ts", content: `${ADDED.join("\n")}\n` },
		{ step: "commit", message: "add util" },
		{ step: "removeFile", path: "src/util.ts" },
		{
			step: "file",
			path: "src/math-util.ts",
			content: `${MOVED.join("\n")}\n`,
		},
		{ step: "commit", message: "rename a file and edit one line" },
	],
};

export const MOVED_AND_EDITED: RepoSpec = {
	steps: [
		...RENAMED_WITH_ONE_EDIT.steps,
		{
			step: "file",
			path: "src/math-util.ts",
			content: `${NEWEST.join("\n")}\n`,
		},
		{ step: "commit", message: "scale the last value" },
	],
};

export const TESTED = [
	'import { value20 } from "./math-util";',
	"expect(value20).toBe(20 * scale);",
];

export const WITH_ITS_TEST: RepoSpec = {
	steps: [
		...MOVED_AND_EDITED.steps.slice(0, -1),
		{
			step: "file",
			path: "src/math-util.test.ts",
			content: `${TESTED.join("\n")}\n`,
		},
		{ step: "commit", message: "scale the last value" },
	],
};

export const RESCALED = [
	...NEWEST.slice(0, -2),
	"export const value19 = 19 * scale;",
	LAST,
];

export const RESCALED_LATER: RepoSpec = {
	steps: [
		...WITH_ITS_TEST.steps,
		{
			step: "file",
			path: "src/math-util.ts",
			content: `${RESCALED.join("\n")}\n`,
		},
		{ step: "commit", message: "scale one more value" },
	],
};

export const DRAFT = "export const value1 = 1 * draft;";

export const DRAFTED: RepoSpec = {
	steps: [
		...MOVED_AND_EDITED.steps,
		{
			step: "file",
			path: "src/math-util.ts",
			content: `${[DRAFT, ...NEWEST.slice(1)].join("\n")}\n`,
		},
	],
};
