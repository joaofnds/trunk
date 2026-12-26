import type { AppDriver } from "../drivers/index.js";
import type { RepoSpec } from "../harness/host-client.js";
import { setup } from "../harness/index.js";

const EDITED_SINCE_ITS_COMMIT: RepoSpec = {
	steps: [
		{ step: "file", path: "a.txt", content: "a\n" },
		{
			step: "file",
			path: "doc.md",
			content: "# Title\n\ndoomed paragraph\n\n## Section\n\nbody\n",
		},
		{ step: "commit", message: "First" },
		{ step: "file", path: "a.txt", content: "b\n" },
		{
			step: "file",
			path: "doc.md",
			content: "# Title\n\n## Section\n\nbody\n\nfresh paragraph\n",
		},
	],
};

export async function showingItOnDelta(): Promise<AppDriver> {
	const app = await setup({
		repo: EDITED_SINCE_ITS_COMMIT,
		otherMachines: true,
	});
	await app.openOnDelta("First");

	return app;
}

export function nonEmpty(lines: string[]): string[] | null {
	return lines.length > 0 ? lines : null;
}
