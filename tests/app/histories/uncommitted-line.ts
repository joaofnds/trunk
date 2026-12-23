import type { AppDriver } from "../drivers/index.js";
import type { RepoSpec } from "../harness/host-client.js";
import { setup } from "../harness/index.js";

export const FILE = "src/commented.ts";

export const LINES = Array.from({ length: 12 }, (_, at) => `line ${at + 1}`);

export const REPOSITORY: RepoSpec = {
	steps: [
		{ step: "file", path: FILE, content: fileOf(LINES) },
		{ step: "commit", message: "Add file" },
		{
			step: "file",
			path: FILE,
			content: fileOf(LINES.with(5, "line 6 working tree change")),
		},
	],
};

interface Side {
	side: string;
	open: (app: AppDriver) => Promise<void>;
}

export const SIDES: Side[] = [
	{ side: "unstaged", open: (app) => app.staging.openFile(FILE) },
	{
		side: "staged",
		open: async (app) => {
			await app.staging.stageFile(FILE);
			await app.staging.openStagedFile(FILE);
		},
	},
];

export async function openRepository(): Promise<AppDriver> {
	const app = await setup({ repo: REPOSITORY });
	await app.repo.open();
	await app.staging.open();

	return app;
}

export function commentRowsShown(app: AppDriver): Promise<string[]> {
	return app.elapseUntil("the comment row in the diff", () => {
		const rows = app.diffPane.commentRows();
		return rows.length > 0 ? rows : null;
	});
}

function fileOf(lines: string[]): string {
	return `${lines.join("\n")}\n`;
}
