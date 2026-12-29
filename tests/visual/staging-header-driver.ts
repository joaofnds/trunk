import type { Locator } from "playwright";
import { git } from "../app/harness/git.js";
import type { SpecStep } from "../app/harness/host-client.js";
import type { Scene } from "./scene.js";

const FILES = Array.from({ length: 20 }, (_, i) => `src/part-${i}.ts`);

const written = (content: string): SpecStep[] =>
	FILES.map((path) => ({ step: "file", path, content }));

/** The staging panel at the width it first opens to, in tree view, which adds a
 *  control to its header. */
export function headerOnNoBranch(): Scene<Locator> {
	return async (app, signal) => {
		const path = await app.openRepository(
			{
				steps: [
					...written("base\n"),
					{ step: "commit", message: "base" },
					...written("change\n"),
				],
			},
			signal,
			{ prefs: { tree_view_enabled: true } },
		);
		const oid = git(path, ["rev-parse", "HEAD"]).trim();
		await app.invoke("checkout_commit", {
			path,
			oid,
			editsInTheWay: "refuse",
		});

		const branch = app.page
			.getByRole("button", { name: "no branch" })
			.getByText("no branch", { exact: true });
		await branch.waitFor({ signal });

		return branch;
	};
}
