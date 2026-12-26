import type { RepositoryReadHost } from "../repository-read-host.js";
import { OpenRebaseEditor } from "./rebase-editor.js";

export async function startHeldRebase(host: RepositoryReadHost) {
	const git = Promise.withResolvers<void>();
	const editor = new OpenRebaseEditor(host, { onstart: () => git.promise });
	await editor.start();

	return { editor, answer: git.resolve };
}
